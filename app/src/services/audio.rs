use std::sync::OnceLock;
use windows::core::PCWSTR;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

static CHIME_WAV: OnceLock<Vec<u8>> = OnceLock::new();

fn build_gentle_chime_wav() -> Vec<u8> {
    let sample_rate: u32 = 22050;
    let duration_sec = 0.55_f32;
    let num_samples = (sample_rate as f32 * duration_sec) as usize;
    let data_len = (num_samples * 2) as u32;
    let mut wav = Vec::with_capacity(44 + data_len as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());

    let pi2 = std::f32::consts::TAU;
    for i in 0..num_samples {
        let t = i as f32 / sample_rate as f32;
        let n1 = (pi2 * 1046.5 * t).sin() * (-t * 6.5).exp();
        let t2 = (t - 0.14).max(0.0);
        let n2 = if t >= 0.14 {
            (pi2 * 1318.5 * t2).sin() * (-t2 * 5.8).exp()
        } else {
            0.0
        };
        let env = (t / 0.012).min(1.0);
        let sample = ((n1 * 0.24 + n2 * 0.22) * env).clamp(-0.95, 0.95);
        let s16 = (sample * 32767.0) as i16;
        wav.extend_from_slice(&s16.to_le_bytes());
    }
    wav
}

/// Plays a gentle synthesized two-note chime via Win32 PlaySoundW.
pub fn play_reminder_chime(enabled: bool) {
    if !enabled {
        return;
    }
    let wav = CHIME_WAV.get_or_init(build_gentle_chime_wav);
    unsafe {
        let _ = PlaySoundW(
            PCWSTR(wav.as_ptr() as *const u16),
            None,
            SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
        );
    }
}
