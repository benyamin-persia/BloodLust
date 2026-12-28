//! Pieces of streams that are encrypted: AES-128 in CBC mode with PKCS#7 padding.

use aes::Aes128;
use aes::cipher::{BlockDecrypt, KeyInit};
use bloodlust_link::protocol::{Cipher, TroubleKind};

use crate::trouble::{Result, trouble};

const BLOCK: usize = 16;
/// By so much a push may give more than it took, and the end after it.
pub(crate) const MARGIN: usize = 2 * BLOCK;

pub(crate) struct Decipher {
    aes: Aes128,
    last: [u8; BLOCK],
    /// Bytes that wait for the rest of their block, and always the last whole block, because only
    /// the end of the piece says whether it holds padding.
    held: Vec<u8>,
}

impl Decipher {
    pub(crate) fn new(cipher: &Cipher) -> Result<Self> {
        let wrong = || {
            trouble(
                TroubleKind::Unable,
                "the key of the stream is no AES-128 key",
            )
        };
        let key = hex(&cipher.key).ok_or_else(wrong)?;
        Ok(Self {
            aes: Aes128::new(&key.into()),
            last: hex(&cipher.iv).ok_or_else(wrong)?,
            held: Vec::new(),
        })
    }

    /// Takes the next bytes and puts the clear ones into `out`, which has room for as many and
    /// [`MARGIN`] more. Gives back how many those are.
    pub(crate) fn push(&mut self, bytes: &[u8], out: &mut [u8]) -> usize {
        self.held.extend_from_slice(bytes);
        let whole = self.held.len().saturating_sub(1) / BLOCK * BLOCK;
        self.open(whole, out);
        whole
    }

    /// The last block, without its padding.
    pub(crate) fn finish(&mut self, out: &mut [u8]) -> Result<usize> {
        let damaged = || trouble(TroubleKind::Cut, "the piece does not fit its key");
        if self.held.len() != BLOCK {
            return Err(damaged());
        }
        self.open(BLOCK, out);
        let block = out.get(..BLOCK).unwrap_or_default();
        let padding = block.last().copied().map_or(0, usize::from);
        let clear = BLOCK.checked_sub(padding).filter(|clear| *clear < BLOCK);
        let clear = clear.ok_or_else(damaged)?;
        let rest = block.get(clear..).unwrap_or_default();
        if rest.iter().all(|byte| usize::from(*byte) == padding) {
            Ok(clear)
        } else {
            Err(damaged())
        }
    }

    fn open(&mut self, length: usize, out: &mut [u8]) {
        let closed = self.held.as_chunks::<BLOCK>().0.iter().take(length / BLOCK);
        for (block, out) in closed.zip(out.as_chunks_mut::<BLOCK>().0) {
            out.copy_from_slice(block);
            self.aes.decrypt_block(out.into());
            for (clear, last) in out.iter_mut().zip(self.last) {
                *clear ^= last;
            }
            self.last.copy_from_slice(block);
        }
        self.held.drain(..length);
    }
}

/// 32 digits, with `0x` before them or without.
fn hex(text: &str) -> Option<[u8; BLOCK]> {
    let digits = text.trim_start_matches("0x").trim_start_matches("0X");
    let fine = digits.len() == 2 * BLOCK && digits.bytes().all(|digit| digit.is_ascii_hexdigit());
    fine.then(|| u128::from_str_radix(digits, 16).ok())?
        .map(u128::to_be_bytes)
}

#[cfg(test)]
mod tests {
    use aes::cipher::BlockEncrypt;

    use super::*;

    fn close(key: &str, iv: &str, clear: &[u8]) -> Vec<u8> {
        let aes = Aes128::new(&hex(key).unwrap().into());
        let padding = BLOCK - clear.len() % BLOCK;
        let mut padded = clear.to_vec();
        padded.resize(clear.len() + padding, u8::try_from(padding).unwrap());
        let mut last = hex(iv).unwrap();
        let mut out = Vec::new();
        for block in padded.as_chunks::<BLOCK>().0 {
            for (last, byte) in last.iter_mut().zip(block) {
                *last ^= byte;
            }
            aes.encrypt_block((&mut last).into());
            out.extend_from_slice(&last);
        }
        out
    }

    fn open(cipher: &Cipher, closed: &[u8], step: usize) -> Result<Vec<u8>> {
        let mut decipher = Decipher::new(cipher)?;
        let mut out = vec![0; closed.len() + MARGIN];
        let mut length = 0;
        for part in closed.chunks(step) {
            length += decipher.push(part, &mut out[length..]);
        }
        length += decipher.finish(&mut out[length..])?;
        out.truncate(length);
        Ok(out)
    }

    /// The first vectors of NIST SP 800-38A for CBC with AES-128.
    #[test]
    fn it_is_the_cipher_that_others_use() {
        let key = "2b7e151628aed2a6abf7158809cf4f3c";
        let iv = "000102030405060708090a0b0c0d0e0f";
        let clear = hex("6bc1bee22e409f96e93d7e117393172a").unwrap();
        let closed = close(key, iv, &clear);
        assert_eq!(
            closed[..BLOCK],
            hex("7649abac8119b246cee98e9b12e9197d").unwrap()
        );
    }

    #[test]
    fn a_piece_opens_in_whatever_parts_it_comes() {
        let cipher = Cipher {
            key: "0123456789abcdef0123456789ABCDEF".into(),
            iv: "0x0000000000000000000000000000002a".into(),
        };
        for length in 0..70_u8 {
            let clear: Vec<u8> = (0..length).collect();
            let closed = close(&cipher.key, &cipher.iv, &clear);
            for step in [1, 7, 16, 33, 1000] {
                assert_eq!(
                    open(&cipher, &closed, step).unwrap(),
                    clear,
                    "{length} {step}"
                );
            }
            open(&cipher, &closed[1..], 8).unwrap_err();
        }
        open(&cipher, &[], 1).unwrap_err();
        for odd in [
            "",
            "0123",
            "0123456789abcdef0123456789abcdeg",
            "+123456789abcdef0123456789abcdef",
        ] {
            assert_eq!(hex(odd), None, "{odd}");
        }
    }
}
