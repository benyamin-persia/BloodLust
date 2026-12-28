//! Two small sounds, worked out here and not recorded anywhere: a chapel bell far away when
//! something is finished, and a knock on a coffin lid when something failed.

use std::f64::consts::TAU;
use std::sync::OnceLock;

/// Samples a second.
const RATE: u32 = 44_100;
/// Loud enough to be heard, and quieter than music.
const PEAK: f64 = 0.35;

/// One tone of a sound: its pitch, how loud it is beside the others, and the seconds in which it
/// falls to a third.
type Tone = (f64, f64, f64);

/// The hum, the strike note, the minor third that makes a bell a bell, the fifth and the octaves.
const BELL: [Tone; 7] = [
    (196.0, 0.5, 0.9),
    (392.0, 1.0, 0.7),
    (466.2, 0.7, 0.55),
    (587.3, 0.4, 0.4),
    (784.0, 0.5, 0.35),
    (1181.0, 0.25, 0.2),
    (1568.0, 0.15, 0.12),
];
const KNOCK: [Tone; 4] = [
    (92.0, 1.0, 0.07),
    (147.0, 0.7, 0.05),
    (233.0, 0.35, 0.03),
    (610.0, 0.2, 0.008),
];
/// When somebody knocks, in seconds.
const KNOCKS: [f64; 2] = [0.0, 0.17];

pub(crate) fn bell() -> &'static [u8] {
    static WAV: OnceLock<Vec<u8>> = OnceLock::new();
    WAV.get_or_init(|| wav(&struck(&BELL, &[0.0], 2.4)))
}

pub(crate) fn knock() -> &'static [u8] {
    static WAV: OnceLock<Vec<u8>> = OnceLock::new();
    WAV.get_or_init(|| wav(&struck(&KNOCK, &KNOCKS, 0.6)))
}

/// The tones, struck at each of `times`, for this many seconds.
fn struck(tones: &[Tone], times: &[f64], seconds: f64) -> Vec<i16> {
    let at = |time: f64| -> f64 {
        let strike = |start: f64| {
            let since = time - start;
            if since < 0.0 {
                return 0.0;
            }
            // Two milliseconds to rise, or it clicks.
            let rise = (since / 0.002).min(1.0);
            let tones = tones.iter().map(|(pitch, loud, fall)| {
                loud * (-since / fall).exp() * (TAU * pitch * since).sin()
            });
            rise * tones.sum::<f64>()
        };
        // It is silent at the very end, whatever still rings.
        let end = ((seconds - time) / 0.2).clamp(0.0, 1.0);
        times.iter().map(|start| strike(*start)).sum::<f64>() * end
    };
    let count = (0_u32..).map(|sample| f64::from(sample) / f64::from(RATE));
    let all: Vec<f64> = count.take_while(|time| *time < seconds).map(at).collect();
    let most = all.iter().fold(0.0, |most: f64, now| most.max(now.abs()));
    #[expect(clippy::cast_possible_truncation, reason = "within -1 and 1 before")]
    let small = |loud: f64| (loud / most * PEAK * f64::from(i16::MAX)) as i16;
    all.into_iter().map(small).collect()
}

/// One channel of 16 bits, as every player knows it.
fn wav(samples: &[i16]) -> Vec<u8> {
    let bytes = u32::try_from(samples.len() * 2).unwrap_or(0);
    let mut out = Vec::with_capacity(samples.len() * 2 + 44);
    out.extend(b"RIFF");
    out.extend((bytes + 36).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16_u32.to_le_bytes());
    out.extend(1_u16.to_le_bytes());
    out.extend(1_u16.to_le_bytes());
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * 2).to_le_bytes());
    out.extend(2_u16.to_le_bytes());
    out.extend(16_u16.to_le_bytes());
    out.extend(b"data");
    out.extend(bytes.to_le_bytes());
    out.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sounds_begin_and_end_in_silence_and_are_never_too_loud() {
        for own in [struck(&BELL, &[0.0], 2.4), struck(&KNOCK, &KNOCKS, 0.6)] {
            assert_eq!(own.first(), Some(&0));
            assert!(own.last().is_some_and(|last| last.abs() < 40));
            let most = own.iter().map(|sample| sample.unsigned_abs()).max();
            let wanted = f64::from(i16::MAX) * PEAK;
            assert!(most.is_some_and(|most| (f64::from(most) - wanted).abs() < 2.0));
        }
    }

    #[test]
    fn the_head_says_how_long_it_is() {
        let wav = bell();
        let word = |at: usize| u32::from_le_bytes([wav[at], wav[at + 1], wav[at + 2], wav[at + 3]]);
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(word(4) as usize, wav.len() - 8);
        assert_eq!(word(40) as usize, wav.len() - 44);
    }
}
