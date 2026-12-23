//! `AudioPlugin` — SFX đặt / xoá / combo / game over (DESIGN §3.5, §3.13, D-020).
//!
//! Giai đoạn đầu dùng SFX placeholder tổng hợp bằng code thành WAV PCM 16-bit
//! mono trong RAM (feature `wav` của Bevy đã bật sẵn, không cần file ngoài).
//! Khi có asset CC0/tự làm đặt trong `assets/sounds/`, chỉ cần đổi nguồn nạp
//! trong [`load_sfx`]; logic nghe message không đổi.

use crate::core_bridge::{GameOverEv, LinesCleared, PiecePlaced};
use crate::persistence::SettingsRes;
use bevy::audio::{AudioPlayer, AudioSource, PlaybackSettings, Volume};
use bevy::prelude::*;

/// Message phát âm click UI (bấm nút Chơi, tạm dừng / chơi tiếp).
#[derive(Message, Clone, Copy, Debug)]
pub struct UiClick;

/// Handle các SFX đã tổng hợp một lần lúc khởi động.
#[derive(Resource, Clone)]
pub struct SfxAssets {
    pub place: Handle<AudioSource>,
    pub clear: Handle<AudioSource>,
    pub combo: Handle<AudioSource>,
    pub gameover: Handle<AudioSource>,
    pub click: Handle<AudioSource>,
}

pub struct AudioPlugin;

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<UiClick>().add_systems(
            Update,
            (
                sfx_on_place,
                sfx_on_clear,
                sfx_on_game_over,
                sfx_on_ui_click,
            ),
        );
    }
}

/// Tổng hợp toàn bộ SFX placeholder vào `Assets<AudioSource>` (gọi từ `main::setup`).
pub fn load_sfx(commands: &mut Commands, assets: &mut Assets<AudioSource>) {
    const SR: u32 = 44_100;
    const DT: f32 = 1.0 / SR as f32;

    let mut place_phase = 0.0f32;
    let place = assets.add(AudioSource {
        bytes: synthesize_wav(SR, 0.065, |t, dur| {
            let p = t / dur;
            let freq = 230.0 - 95.0 * p;
            place_phase += std::f32::consts::TAU * freq * DT;
            let env = (1.0 - p).powi(2) * (t / 0.004).min(1.0);
            place_phase.sin() * env * 0.42
        })
        .into(),
    });

    let clear = assets.add(AudioSource {
        bytes: synthesize_wav(SR, 0.19, |t, dur| {
            let p = t / dur;
            let env = (1.0 - p).powi(2) * (t / 0.006).min(1.0);
            let a = (std::f32::consts::TAU * 523.25 * t).sin();
            let b = (std::f32::consts::TAU * 659.25 * t).sin() * 0.5;
            (a + b) * env * 0.28
        })
        .into(),
    });

    let combo = assets.add(AudioSource {
        bytes: synthesize_wav(SR, 0.24, |t, dur| {
            let p = t / dur;
            let env = (1.0 - p).powi(2) * (t / 0.005).min(1.0);
            let base = (std::f32::consts::TAU * 659.25 * t).sin();
            let over = (std::f32::consts::TAU * 987.77 * t).sin() * 0.45;
            (base + over) * env * 0.30
        })
        .into(),
    });

    let mut gameover_phase = 0.0f32;
    let gameover = assets.add(AudioSource {
        bytes: synthesize_wav(SR, 0.42, |t, dur| {
            let p = t / dur;
            let env = (1.0 - p).powi(2) * (t / 0.01).min(1.0);
            let freq = if p < 0.45 { 330.0 } else { 246.94 };
            gameover_phase += std::f32::consts::TAU * freq * DT;
            gameover_phase.sin() * env * 0.32
        })
        .into(),
    });

    let click = assets.add(AudioSource {
        bytes: synthesize_wav(SR, 0.035, |t, dur| {
            let p = t / dur;
            let env = (1.0 - p).powi(2) * (t / 0.002).min(1.0);
            (std::f32::consts::TAU * 780.0 * t).sin() * env * 0.24
        })
        .into(),
    });

    commands.insert_resource(SfxAssets {
        place,
        clear,
        combo,
        gameover,
        click,
    });
}

/// Tạo tốc độ phát (pitch) tăng dần theo combo (DESIGN §3.13).
pub fn combo_pitch(combo: u32) -> f32 {
    let step = combo.saturating_sub(1).min(8) as f32;
    1.0 + step * 0.075
}

fn spawn_sfx(commands: &mut Commands, handle: Handle<AudioSource>, volume: f32, speed: f32) {
    let vol = volume.clamp(0.0, 1.0);
    if vol <= 0.0 {
        return;
    }
    commands.spawn((
        AudioPlayer::new(handle),
        PlaybackSettings::DESPAWN
            .with_volume(Volume::Linear(vol))
            .with_speed(speed),
    ));
}

fn sfx_on_place(
    mut commands: Commands,
    sfx: Option<Res<SfxAssets>>,
    settings: Res<SettingsRes>,
    mut msgs: MessageReader<PiecePlaced>,
) {
    let Some(sfx) = sfx else { return };
    for msg in msgs.read() {
        // Nếu nước đi có xoá dòng thì để âm xoá/combo chiếm ưu tiên.
        if msg.0.lines.line_count() == 0 {
            spawn_sfx(&mut commands, sfx.place.clone(), settings.0.volume, 1.0);
        }
    }
}

fn sfx_on_clear(
    mut commands: Commands,
    sfx: Option<Res<SfxAssets>>,
    settings: Res<SettingsRes>,
    mut msgs: MessageReader<LinesCleared>,
) {
    let Some(sfx) = sfx else { return };
    for msg in msgs.read() {
        let pitch = combo_pitch(msg.0.combo);
        let handle = if msg.0.combo >= 2 {
            sfx.combo.clone()
        } else {
            sfx.clear.clone()
        };
        spawn_sfx(&mut commands, handle, settings.0.volume, pitch);
    }
}

fn sfx_on_game_over(
    mut commands: Commands,
    sfx: Option<Res<SfxAssets>>,
    settings: Res<SettingsRes>,
    mut msgs: MessageReader<GameOverEv>,
) {
    let Some(sfx) = sfx else { return };
    if msgs.read().count() > 0 {
        spawn_sfx(
            &mut commands,
            sfx.gameover.clone(),
            settings.0.volume * 0.9,
            1.0,
        );
    }
}

fn sfx_on_ui_click(
    mut commands: Commands,
    sfx: Option<Res<SfxAssets>>,
    settings: Res<SettingsRes>,
    mut msgs: MessageReader<UiClick>,
) {
    let Some(sfx) = sfx else { return };
    if msgs.read().count() > 0 {
        spawn_sfx(&mut commands, sfx.click.clone(), settings.0.volume, 1.0);
    }
}

/// Sinh dữ liệu file WAV chuẩn PCM 16-bit mono từ hàm mẫu `sample(t, duration)`.
pub fn synthesize_wav<F>(sample_rate: u32, duration_secs: f32, mut sample: F) -> Vec<u8>
where
    F: FnMut(f32, f32) -> f32,
{
    let num_samples = ((sample_rate as f32 * duration_secs).round().max(1.0)) as u32;
    let data_bytes = num_samples * 2;
    let file_size_minus_8 = 36 + data_bytes;

    let mut out = Vec::with_capacity((44 + data_bytes) as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&file_size_minus_8.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // audio format = PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // channels = 1 (mono)
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 2).to_le_bytes()); // byte rate
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());

    let inv_sr = 1.0 / sample_rate as f32;
    for i in 0..num_samples {
        let t = i as f32 * inv_sr;
        let v = sample(t, duration_secs).clamp(-1.0, 1.0);
        let s = (v * i16::MAX as f32) as i16;
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthesize_wav_has_valid_pcm_header_and_length() {
        let wav = synthesize_wav(16_000, 0.1, |t, _| {
            (std::f32::consts::TAU * 440.0 * t).sin()
        });
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[12..16], b"fmt ");
        assert_eq!(&wav[36..40], b"data");
        let expected_samples = 1_600u32;
        let expected_data_bytes = expected_samples * 2;
        assert_eq!(
            u32::from_le_bytes([wav[40], wav[41], wav[42], wav[43]]),
            expected_data_bytes
        );
        assert_eq!(wav.len(), (44 + expected_data_bytes) as usize);
    }

    #[test]
    fn combo_pitch_scales_and_caps() {
        assert!((combo_pitch(0) - 1.0).abs() < 1e-6);
        assert!((combo_pitch(1) - 1.0).abs() < 1e-6);
        assert!(combo_pitch(3) > combo_pitch(2));
        assert!((combo_pitch(9) - combo_pitch(20)).abs() < 1e-6);
    }
}
