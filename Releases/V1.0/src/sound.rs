//! The chimes for the timer and the fanfare for reaching the target. They are
//! made in code, so there are no sound files to ship or lose.

use std::f32::consts::TAU;
use std::sync::OnceLock;

#[derive(Clone, Copy)]
pub enum Cue {
    /// Two rising notes.
    Start,
    /// Two falling notes.
    Stop,
    /// A short fanfare: the daily target is reached.
    Goal,
}

const RATE: u32 = 22_050;
const LOW: f32 = 659.25; // E5
const HIGH: f32 = 987.77; // B5

/// A mono 16-bit WAV file of the notes, one after another, as (pitch, seconds).
fn wav(notes: &[(f32, f32)]) -> Vec<u8> {
    let mut samples: Vec<i16> = Vec::new();
    for &(pitch, seconds) in notes {
        let length = (seconds * RATE as f32) as usize;
        for i in 0..length {
            let t = i as f32 / RATE as f32;
            // A quick rise, a bell-like fade, and no click at the end.
            let attack = (t / 0.005).min(1.0);
            let release = ((seconds - t) / 0.02).clamp(0.0, 1.0);
            let envelope = attack * release * (-t * 9.0).exp();
            let tone = (TAU * pitch * t).sin() + 0.25 * (TAU * 2.0 * pitch * t).sin();
            samples.push((tone * envelope * 0.45 * f32::from(i16::MAX)) as i16);
        }
    }

    file_of(&samples)
}

/// Wraps samples in the header a WAV file starts with.
fn file_of(samples: &[i16]) -> Vec<u8> {
    let data = samples.len() as u32 * 2;
    let mut file = Vec::with_capacity(44 + data as usize);
    file.extend_from_slice(b"RIFF");
    file.extend_from_slice(&(36 + data).to_le_bytes());
    file.extend_from_slice(b"WAVEfmt ");
    file.extend_from_slice(&16u32.to_le_bytes());
    file.extend_from_slice(&1u16.to_le_bytes()); // uncompressed
    file.extend_from_slice(&1u16.to_le_bytes()); // mono
    file.extend_from_slice(&RATE.to_le_bytes());
    file.extend_from_slice(&(RATE * 2).to_le_bytes());
    file.extend_from_slice(&2u16.to_le_bytes());
    file.extend_from_slice(&16u16.to_le_bytes());
    file.extend_from_slice(b"data");
    file.extend_from_slice(&data.to_le_bytes());
    for sample in samples {
        file.extend_from_slice(&sample.to_le_bytes());
    }
    file
}

/// Three quick notes up, then a ringing chord.
fn fanfare() -> Vec<u8> {
    // (when it starts, pitch, seconds, how fast it fades, loudness)
    const C: f32 = 523.25;
    const E: f32 = 659.25;
    const G: f32 = 783.99;
    let voices = [
        (0.00, C, 0.16, 7.0, 0.8),
        (0.11, E, 0.16, 7.0, 0.8),
        (0.22, G, 0.16, 7.0, 0.8),
        (0.34, 2.0 * C, 0.80, 3.5, 1.0),
        (0.34, G, 0.80, 3.5, 0.5),
        (0.34, E, 0.80, 3.5, 0.5),
    ];
    let end = voices.iter().map(|v| v.0 + v.2).fold(0.0f32, f32::max);
    let mut mix = vec![0.0f32; (end * RATE as f32) as usize];
    for (at, pitch, seconds, fade, loudness) in voices {
        let first = (at * RATE as f32) as usize;
        for (i, out) in mix.iter_mut().skip(first).enumerate() {
            let t = i as f32 / RATE as f32;
            if t >= seconds {
                break;
            }
            let attack = (t / 0.008).min(1.0);
            let release = ((seconds - t) / 0.05).min(1.0);
            let tone = (TAU * pitch * t).sin() + 0.2 * (TAU * 2.0 * pitch * t).sin();
            *out += tone * attack * release * (-t * fade).exp() * loudness;
        }
    }
    let peak = mix.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    let samples: Vec<i16> = mix
        .iter()
        .map(|s| (s / peak * 0.5 * f32::from(i16::MAX)) as i16)
        .collect();
    file_of(&samples)
}

fn chime(cue: Cue) -> &'static [u8] {
    static START: OnceLock<Vec<u8>> = OnceLock::new();
    static STOP: OnceLock<Vec<u8>> = OnceLock::new();
    static GOAL: OnceLock<Vec<u8>> = OnceLock::new();
    match cue {
        Cue::Goal => GOAL.get_or_init(fanfare),
        Cue::Start => START.get_or_init(|| wav(&[(LOW, 0.10), (HIGH, 0.28)])),
        Cue::Stop => STOP.get_or_init(|| wav(&[(HIGH, 0.10), (LOW, 0.28)])),
    }
}

/// Plays without waiting. A PC with no sound device just stays quiet.
#[cfg(windows)]
pub fn play(cue: Cue) {
    #[link(name = "winmm")]
    unsafe extern "system" {
        fn PlaySoundW(sound: *const u16, module: *mut core::ffi::c_void, flags: u32) -> i32;
    }
    const ASYNC: u32 = 0x1;
    const NO_DEFAULT: u32 = 0x2;
    const FROM_MEMORY: u32 = 0x4;
    let file = chime(cue);
    // SAFETY: with SND_MEMORY the pointer is read as a whole WAV file, not as
    // text, and `file` lives as long as the program, so it outlasts the sound.
    unsafe {
        PlaySoundW(
            file.as_ptr().cast(),
            std::ptr::null_mut(),
            FROM_MEMORY | ASYNC | NO_DEFAULT,
        )
    };
}

/// Linux is only used for development, so it stays silent.
#[cfg(not(windows))]
pub fn play(cue: Cue) {
    let _ = chime(cue);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chimes_are_short_well_formed_wav_files() {
        for cue in [Cue::Start, Cue::Stop] {
            let file = chime(cue);
            assert_eq!(&file[..4], b"RIFF");
            assert_eq!(&file[8..16], b"WAVEfmt ");
            let riff = u32::from_le_bytes(file[4..8].try_into().unwrap());
            let data = u32::from_le_bytes(file[40..44].try_into().unwrap());
            assert_eq!(riff as usize, file.len() - 8);
            assert_eq!(data as usize, file.len() - 44);
            assert!(data < RATE, "under half a second");
            let loudest = file[44..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|s| i16::from_le_bytes(*s).unsigned_abs())
                .max()
                .unwrap();
            assert!((8_000..20_000).contains(&loudest), "{loudest}");
        }
        assert_ne!(chime(Cue::Start), chime(Cue::Stop));
    }

    #[test]
    fn the_fanfare_is_about_a_second() {
        let file = chime(Cue::Goal);
        assert_eq!(&file[..4], b"RIFF");
        let data = u32::from_le_bytes(file[40..44].try_into().unwrap());
        assert_eq!(data as usize, file.len() - 44);
        let seconds = data as f32 / (RATE * 2) as f32;
        assert!((0.8..1.5).contains(&seconds), "{seconds}");
    }
}
