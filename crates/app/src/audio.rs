//! `AudioPlugin` — nhạc menu và SFX gameplay (DESIGN §3.5, §3.13).

use crate::AppState;
use crate::core_bridge::{GameOverEv, LinesCleared, PiecePlaced};
use crate::persistence::SettingsRes;
use bevy::audio::{AudioPlayer, AudioSink, AudioSource, PlaybackSettings, Volume};
use bevy::prelude::*;

/// Message phát âm click UI (bấm nút Chơi, tạm dừng / chơi tiếp).
#[derive(Message, Clone, Copy, Debug)]
pub struct UiClick;

/// Handle các SFX đã tổng hợp một lần lúc khởi động.
#[derive(Resource, Clone)]
pub struct SfxAssets {
    pub place: Handle<AudioSource>,
    pub clear: Handle<AudioSource>,
    pub gameover: Handle<AudioSource>,
    pub click: Handle<AudioSource>,
    pub game_start: Handle<AudioSource>,
    pub menu_theme: Handle<AudioSource>,
}

#[derive(Component)]
struct MenuMusic;

pub struct AudioPlugin;

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<UiClick>()
            .add_systems(
                Update,
                (
                    sfx_on_place,
                    sfx_on_clear,
                    sfx_on_game_over,
                    sfx_on_ui_click,
                )
                    .in_set(crate::core_bridge::Turn::Display),
            )
            .add_systems(OnEnter(AppState::Playing), sfx_on_game_start)
            .add_systems(Update, sync_menu_music);
    }
}

/// Nạp các WAV nhúng vào executable (gọi từ `main::setup`).
pub fn load_sfx(commands: &mut Commands, assets: &mut Assets<AudioSource>) {
    let mut load = |bytes: &'static [u8]| {
        assets.add(AudioSource {
            bytes: bytes.to_vec().into(),
        })
    };

    commands.insert_resource(SfxAssets {
        place: load(include_bytes!("../assets/sounds/block_place.wav")),
        clear: load(include_bytes!("../assets/sounds/line_clear.wav")),
        gameover: load(include_bytes!("../assets/sounds/game_over.wav")),
        click: load(include_bytes!("../assets/sounds/ui_click.wav")),
        game_start: load(include_bytes!("../assets/sounds/game_start.wav")),
        menu_theme: load(include_bytes!("../assets/sounds/menu_theme.wav")),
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

fn sfx_on_game_start(mut commands: Commands, sfx: Res<SfxAssets>, settings: Res<SettingsRes>) {
    spawn_sfx(
        &mut commands,
        sfx.game_start.clone(),
        settings.0.volume,
        1.0,
    );
}

fn sync_menu_music(
    mut commands: Commands,
    state: Res<State<AppState>>,
    settings: Res<SettingsRes>,
    sfx: Option<Res<SfxAssets>>,
    music: Query<Entity, With<MenuMusic>>,
    mut sinks: Query<&mut AudioSink, With<MenuMusic>>,
) {
    let in_menu = *state.get() == AppState::Menu;
    if in_menu {
        let volume = settings.0.volume.clamp(0.0, 1.0);
        for mut sink in &mut sinks {
            sink.set_volume(Volume::Linear(volume));
        }
        if music.is_empty()
            && let Some(sfx) = sfx
        {
            commands.spawn((
                MenuMusic,
                AudioPlayer::new(sfx.menu_theme.clone()),
                PlaybackSettings::LOOP.with_volume(Volume::Linear(volume)),
            ));
        }
    } else {
        for entity in &music {
            commands.entity(entity).despawn();
        }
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
        spawn_sfx(&mut commands, sfx.clear.clone(), settings.0.volume, pitch);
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
    fn combo_pitch_scales_and_caps() {
        assert!((combo_pitch(0) - 1.0).abs() < 1e-6);
        assert!((combo_pitch(1) - 1.0).abs() < 1e-6);
        assert!(combo_pitch(3) > combo_pitch(2));
        assert!((combo_pitch(9) - combo_pitch(20)).abs() < 1e-6);
    }
}
