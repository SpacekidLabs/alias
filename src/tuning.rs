//! Exclusive ownership of the official ODDSound client. All queries run on the
//! processing thread; construction/destruction (and dynamic loading) do not.
use std::{
    ffi::{c_char, c_void},
    ptr::NonNull,
};
unsafe extern "C" {
    fn MTS_RegisterClient() -> *mut c_void;
    fn MTS_DeregisterClient(client: *mut c_void);
    fn MTS_HasMaster(client: *mut c_void) -> bool;
    fn MTS_ShouldFilterNote(client: *mut c_void, note: c_char, channel: i8) -> bool;
    fn MTS_NoteToFrequency(client: *mut c_void, note: c_char, channel: i8) -> f64;
}
pub struct MtsClient(Option<NonNull<c_void>>);
// SAFETY: The client has no thread affinity and has exactly one owner. Queries
// require &mut self, preventing concurrent use. The editor only reads atomics.
unsafe impl Send for MtsClient {}
impl MtsClient {
    pub fn new() -> Self {
        // SAFETY: Official API returns an owned opaque client; Drop releases it.
        Self(NonNull::new(unsafe { MTS_RegisterClient() }))
    }
    pub fn connected(&mut self) -> bool {
        self.0.is_some_and(|c| unsafe { MTS_HasMaster(c.as_ptr()) })
    }
    pub fn frequency(&mut self, note: u8, channel: u8, enabled: bool) -> Option<f32> {
        if note > 127 || channel > 15 {
            return None;
        }
        if enabled {
            if let Some(c) = self.0 {
                // SAFETY: Live, exclusively borrowed client and validated MIDI indices.
                unsafe {
                    if MTS_ShouldFilterNote(c.as_ptr(), note as c_char, channel as i8) {
                        return None;
                    }
                    let hz = MTS_NoteToFrequency(c.as_ptr(), note as c_char, channel as i8);
                    return (hz.is_finite() && (0.001..=1_000_000.).contains(&hz))
                        .then_some(hz as f32);
                }
            }
        }
        Some(equal_tempered(note))
    }
}
impl Drop for MtsClient {
    fn drop(&mut self) {
        if let Some(c) = self.0 {
            unsafe {
                MTS_DeregisterClient(c.as_ptr());
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn note_of_undoes_equal_temperament() {
        for note in 0..128u8 {
            assert!((note_of(equal_tempered(note)) - note as f32).abs() < 1e-3);
        }
        assert!((note_of(432.) - (69. - 0.3176)).abs() < 1e-3);
    }

    #[test]
    fn bypass_is_equal_tempered_and_midi_indices_are_checked() {
        let mut mts = MtsClient::new();
        for channel in 0..16 {
            for note in 0..128 {
                assert_eq!(
                    mts.frequency(note, channel, false),
                    Some(equal_tempered(note))
                );
            }
        }
        assert_eq!(mts.frequency(128, 0, true), None);
        assert_eq!(mts.frequency(60, 16, true), None);
        // Read-only smoke test against the installed runtime, whether or not a
        // user's master is present. Never register a master or change its tuning.
        let _ = mts.connected();
        if let Some(hz) = mts.frequency(69, 0, true) {
            assert!(hz.is_finite() && hz > 0.);
        }
    }
}

/// 12-tone equal temperament, A4 = 440 Hz.
pub fn equal_tempered(note: u8) -> f32 {
    440. * 2f32.powf((note as f32 - 69.) / 12.)
}

/// A frequency as a fractional MIDI note, so glide, Pitch and bend work the same tuned.
pub fn note_of(hz: f32) -> f32 {
    69. + 12. * (hz / 440.).log2()
}
