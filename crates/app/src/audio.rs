//! `AudioPlugin` — nhạc nền và SFX gameplay (DESIGN §3.5, §3.13).

use crate::AppState;
use crate::core_bridge::{GameOverEv, LinesCleared, PiecePlaced, RestartIntent, TrayRefilled};
use crate::persistence::SettingsRes;
use bevy::audio::{AudioPlayer, AudioSink, AudioSource, PlaybackSettings, Volume};
use bevy::prelude::*;

/// Phản hồi nút giao diện.
#[derive(Message, Clone, Copy, Debug)]
pub struct UiClick;

#[derive(Message, Debug, PartialEq)]
pub enum Cue {
    Pick,
    Return,
    Resume,
    NewBest,
}

type Sound = Option<Handle<AudioSource>>;

/// Thiếu một WAV chỉ tắt âm tương ứng.
#[derive(Resource, Clone)]
pub struct SfxAssets {
    place: Sound,
    clear: Sound,
    gameover: Sound,
    click: Sound,
    pub game_start: Sound,
    menu_theme: Sound,
    pub game_theme: Sound,
    pick: Sound,
    back: Sound,
    refill: Sound,
    multi: Sound,
    pause: Sound,
    resume: Sound,
    record: Sound,
}

#[derive(Component)]
struct BackgroundMusic;

pub struct AudioPlugin;

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<UiClick>()
            .add_message::<Cue>()
            .add_systems(
                Update,
                (
                    sfx_on_place,
                    sfx_on_clear,
                    sfx_on_game_over,
                    sfx_on_ui_click,
                    play_cues,
                )
                    .in_set(crate::core_bridge::Turn::Display),
            )
            .add_systems(OnEnter(AppState::Paused), play_pause)
            .add_systems(Update, sync_music);
    }
}

fn read_sound(path: &std::path::Path) -> Option<AudioSource> {
    let source = AudioSource {
        bytes: std::fs::read(path).ok()?.into(),
    };
    // Bevy unwrap khi mở decoder: kiểm tra trước khi tạo AudioPlayer.
    rodio::Decoder::builder()
        .with_byte_len(source.bytes.len() as u64)
        .with_data(std::io::Cursor::new(source.clone()))
        .build()
        .ok()?;
    Some(source)
}

pub fn load_sfx(commands: &mut Commands, assets: &mut Assets<AudioSource>, dir: &std::path::Path) {
    let mut load = |name: &str| {
        let sound = read_sound(&dir.join(name));
        if sound.is_none() {
            warn!("Không đọc được âm thanh: {name}");
        }
        sound.map(|source| assets.add(source))
    };

    commands.insert_resource(SfxAssets {
        place: load("block_place.wav"),
        clear: load("line_clear.wav"),
        gameover: load("game_over.wav"),
        click: load("ui_click.wav"),
        game_start: load("game_start.wav"),
        menu_theme: load("menu_theme.wav"),
        game_theme: if dir.join("game_theme.wav").exists() {
            load("game_theme.wav")
        } else {
            None
        },
        pick: load("block_pick.wav"),
        back: load("block_return.wav"),
        refill: load("tray_refill.wav"),
        multi: load("multi_clear.wav"),
        pause: load("pause.wav"),
        resume: load("resume.wav"),
        record: load("new_best.wav"),
    });
}

/// Tạo tốc độ phát (pitch) tăng dần theo combo (DESIGN §3.13).
pub fn combo_pitch(combo: u32) -> f32 {
    let step = combo.saturating_sub(1).min(8) as f32;
    1.0 + step * 0.075
}

fn spawn_sfx(commands: &mut Commands, handle: Sound, volume: f32, speed: f32) {
    let Some(handle) = handle else { return };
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

fn play_pause(mut commands: Commands, sfx: Res<SfxAssets>, settings: Res<SettingsRes>) {
    spawn_sfx(&mut commands, sfx.pause.clone(), settings.0.volume, 1.0);
}

fn play_cues(
    mut commands: Commands,
    sfx: Res<SfxAssets>,
    settings: Res<SettingsRes>,
    mut starts: MessageReader<RestartIntent>,
    mut refills: MessageReader<TrayRefilled>,
    mut cues: MessageReader<Cue>,
) {
    let mut play = |handle: &Sound| {
        spawn_sfx(&mut commands, handle.clone(), settings.0.volume, 1.0);
    };
    for _ in starts.read() {
        play(&sfx.game_start);
    }
    for _ in refills.read() {
        play(&sfx.refill);
    }
    for cue in cues.read() {
        play(match cue {
            Cue::Pick => &sfx.pick,
            Cue::Return => &sfx.back,
            Cue::Resume => &sfx.resume,
            Cue::NewBest => &sfx.record,
        });
    }
}

fn sync_music(
    mut commands: Commands,
    state: Res<State<AppState>>,
    settings: Res<SettingsRes>,
    sfx: Res<SfxAssets>,
    mut music: Query<
        (
            Entity,
            &AudioPlayer,
            &mut PlaybackSettings,
            Option<&mut AudioSink>,
        ),
        With<BackgroundMusic>,
    >,
) {
    let theme = match state.get() {
        AppState::Menu => sfx.menu_theme.as_ref(),
        AppState::Playing | AppState::Paused => sfx.game_theme.as_ref(),
        AppState::GameOver => None,
    };
    let paused = *state.get() == AppState::Paused;
    let volume = Volume::Linear(settings.0.volume.clamp(0., 1.));
    for (entity, player, mut playback, sink) in &mut music {
        if theme != Some(&player.0) {
            commands.entity(entity).despawn();
            continue;
        }
        // Giữ nguyên vị trí phát, kể cả khi mixer chưa tạo sink.
        if let Some(mut sink) = sink {
            if sink.is_paused() != paused {
                if paused {
                    sink.pause();
                } else {
                    sink.play();
                }
            }
            if settings.is_changed() {
                sink.set_volume(volume);
            }
        } else {
            playback.paused = paused;
            playback.volume = volume;
        }
        return;
    }
    if let Some(theme) = theme
        && !paused
    {
        commands.spawn((
            BackgroundMusic,
            AudioPlayer::new(theme.clone()),
            PlaybackSettings::LOOP.with_volume(volume),
        ));
    }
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
        let sound = if msg.0.lines.line_count() > 1 {
            &sfx.multi
        } else {
            &sfx.clear
        };
        spawn_sfx(&mut commands, sound.clone(), settings.0.volume, pitch);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_wavs_decode_and_missing_sound_is_optional() {
        let dir = crate::media::asset_root().join("sounds");
        let mut count = 0;
        for file in std::fs::read_dir(&dir).unwrap() {
            let path = file.unwrap().path();
            if path.extension().is_some_and(|ext| ext == "wav") {
                assert!(read_sound(&path).is_some(), "{}", path.display());
                if path != dir.join("game_theme.wav") {
                    count += 1;
                }
            }
        }
        assert_eq!(count, 13);
        assert!(read_sound(&dir.join("missing.wav")).is_none());
    }

    #[test]
    fn combo_pitch_scales_and_caps() {
        assert!((combo_pitch(0) - 1.0).abs() < 1e-6);
        assert!((combo_pitch(1) - 1.0).abs() < 1e-6);
        assert!(combo_pitch(3) > combo_pitch(2));
        assert!((combo_pitch(9) - combo_pitch(20)).abs() < 1e-6);
    }
}
