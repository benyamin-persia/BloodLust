//! The pointer: a slim blade with a red stone.

use rune::{Cursor, CursorImage};

/// Its point, in points from its upper left corner.
const TIP: [f32; 2] = [1.5, 1.5];

macro_rules! pointer {
    ($name:literal) => {
        Cursor::Image(CursorImage::png(
            include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../assets/forged/",
                $name,
                ".png"
            )),
            TIP,
        ))
    };
}

/// For everywhere where the pointer of the system would be an arrow.
pub const POINTER: Cursor = pointer!("pointer");
/// For what can be pressed: its stone is lit.
pub const POINTER_LIT: Cursor = pointer!("pointer-lit");
