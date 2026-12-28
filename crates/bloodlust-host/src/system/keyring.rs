//! Passwords, in the keyring of the system. It may ask the person first, so a call can take as long
//! as the person is away.
//!
//! An installed BloodLust and a portable one of the same person count their sites from 1 both, so
//! each data folder has a name of its own in there. Else one would send the passwords of the other.

use std::path::Path;

use bloodlust_link::protocol::{Trouble, TroubleKind};
use rune::credentials::{CredentialError, Credentials};

use super::folders::{self, Folders};
#[cfg(target_os = "macos")]
use super::one_entry::OneEntry;
#[cfg(not(target_os = "macos"))]
use crate::trouble::Result;
use crate::trouble::trouble;

/// The name under which passwords are kept, as people see it in their keyring. The uninstaller for
/// Windows looks for this one, and so leaves those of other folders alone.
const NAME: &str = "BloodLust";

/// What the keyring has for one data folder.
#[derive(Clone)]
pub(crate) struct Shelf {
    pub(super) keyring: Credentials,
    pub(super) name: String,
}

impl Shelf {
    pub(super) fn of(data: &Path, keyring: Credentials) -> Self {
        let folder = folders::real(data);
        let usual = Folders::usual().map(|usual| folders::real(&usual));
        let name = if usual.as_ref() == Some(&folder) {
            NAME.to_owned()
        } else {
            format!("{NAME}-{:016x}", hash(&folder.to_string_lossy()))
        };
        Self { keyring, name }
    }
}

/// FNV-1a. The one of the standard library may change, and the passwords would be lost.
fn hash(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

pub(super) fn refused(error: CredentialError) -> Trouble {
    trouble(TroubleKind::Unable, error)
}

#[cfg(target_os = "macos")]
pub(crate) type Keyring = OneEntry<Shelf>;

/// Each password has an entry of its own.
#[cfg(not(target_os = "macos"))]
pub(crate) struct Keyring(Shelf);

#[cfg(not(target_os = "macos"))]
impl Keyring {
    pub(crate) fn open(data: &Path) -> Self {
        Self(Shelf::of(data, Credentials::system()))
    }

    /// Without a secret the password is forgotten.
    pub(crate) fn keep(&mut self, name: &str, secret: &str) -> Result<()> {
        let Shelf {
            keyring,
            name: shelf,
        } = &self.0;
        if secret.is_empty() {
            keyring.delete_account(shelf, name).map(drop)
        } else {
            keyring.write_account(shelf, name, secret.as_bytes())
        }
        .map_err(refused)
    }

    /// Empty when there is none.
    pub(crate) fn recall(&mut self, name: &str) -> Result<String> {
        let Shelf {
            keyring,
            name: shelf,
        } = &self.0;
        let found = keyring.read_account(shelf, name).map_err(refused)?;
        let secret = found.map(|found| String::from_utf8_lossy(found.secret()).into_owned());
        Ok(secret.unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn folders_do_not_share_their_passwords() {
        let keyring = Credentials::memory();
        let open = |data: &str| Keyring(Shelf::of(Path::new(data), keyring.clone()));
        let (mut one, mut two) = (open("/one"), open("/two"));
        one.keep("site/1", "a").unwrap();
        assert_eq!(two.recall("site/1").unwrap(), "");
        two.keep("site/1", "b").unwrap();
        assert_eq!(open("/one").recall("site/1").unwrap(), "a");
        two.keep("site/1", "").unwrap();
        assert_eq!(one.recall("site/1").unwrap(), "a");
    }

    #[test]
    fn only_the_usual_folder_has_the_plain_name() {
        let name = |data: &Path| Shelf::of(data, Credentials::memory()).name;
        let usual = Folders::usual().unwrap();
        assert_eq!(name(&usual), "BloodLust");
        // The same at every start and with every version.
        let gone = PathBuf::from("/no such folder/data");
        assert_eq!(name(&gone), "BloodLust-e858aeaca9cdf541");
        let temp = std::env::temp_dir();
        assert_eq!(name(&temp), name(&temp.join(".")));
        assert_ne!(name(&temp), name(&gone));
    }
}
