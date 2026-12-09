//! The title's film grain, as an option (`larp_game::settings` `film_grain`).
//!
//! The title's final composite pass (effect `97148495`, the full-screen
//! triangle over the output) comes in twelve pixel programs, all created
//! while it loads. Four of them, its `Noise` variants, add film grain: a
//! noise texture at table B +0x260 sampled at the screen position scaled
//! and offset by constant row 0x60, added to the colour by that row's z;
//! and, where dword 0x90 is not 0, a procedural grain (rows 0x70-0x9f, a
//! sine hash of the position and the time at several offsets). Each has a
//! twin without the grain: the same pass with the same textures and rows
//! but those (the listings' reads differ by exactly the texture at +0x260
//! and the rows 0x60, 0x70 and 0x90).
//!
//! With the grain off, a draw with one of the four programs runs with its
//! twin in its place (`pipeline::host_pipeline`): the title's own pipeline
//! for the twin, made from the same graphics state, which the title created
//! too, so nothing new is compiled. The switch is read at every draw.

use std::sync::atomic::{AtomicBool, Ordering};

/// Whether the grain is off (the option at "off").
static OFF: AtomicBool = AtomicBool::new(false);

/// The composite's pixel programs with film grain, each with its twin
/// without it: (with, without), by program hash.
pub(crate) const VARIANTS: [(&str, &str); 4] = [
    // PS_CompositeNoise, PS_Composite
    ("21da915f3071c7a5", "7c649c422f6208e4"),
    // PS_CompositeNMBNoise, PS_CompositeNMB
    ("5970ee6dbc47ec61", "6318f669e4f17d65"),
    // PS_CompositeNoiseDM, PS_CompositeDM
    ("0d516ef9c316e80e", "bfd618d6a92d6fbd"),
    // PS_CompositeNMBNoiseDM, PS_CompositeNMBDM
    ("edc1d860ca8cdb6f", "04162eaed327d750"),
];

/// Sets the option: `on` draws the title's grain, as the title does.
pub fn ask(on: bool) {
    OFF.store(!on, Ordering::Relaxed);
}

/// Whether the grain is off now.
pub(crate) fn off() -> bool {
    OFF.load(Ordering::Relaxed)
}

/// The twin without grain of a pixel program with it; `None` for any other.
pub(crate) fn without(hash: &str) -> Option<&'static str> {
    VARIANTS.iter().find(|(with, _)| *with == hash).map(|&(_, without)| without)
}

/// Whether `hash` is the twin without grain of one of the four.
pub(crate) fn is_twin(hash: &str) -> bool {
    VARIANTS.iter().any(|(_, without)| *without == hash)
}

#[cfg(test)]
mod tests {
    use super::{VARIANTS, ask, is_twin, off, without};

    #[test]
    fn each_grain_program_has_its_twin_and_no_other_program_has_one() {
        for (with, twin) in VARIANTS {
            assert_eq!(without(with), Some(twin));
            assert!(is_twin(twin));
            assert!(!is_twin(with));
            assert_eq!(without(twin), None, "a twin is no grain program");
        }
        assert_eq!(without("7affbd5bbaa830f3"), None);
    }

    #[test]
    fn the_grain_is_on_until_asked_off() {
        assert!(!off());
        ask(false);
        assert!(off());
        ask(true);
        assert!(!off());
    }
}
