//! GridCalm — tầng Bevy (Phase 5: polish & đóng gói Windows).
//!
//! Luật chơi nằm trọn trong `gridcalm-core`; app này chỉ chuyển ý định người
//! chơi thành lời gọi core và vẽ lại theo `GameSession` / `MoveOutcome`
//! (DESIGN §3.1, §3.5). Mọi spawn ban đầu (bàn, tray, ghost, VFX, HUD) diễn ra
//! trong một hệ thống Startup duy nhất [`setup`] để thứ tự khởi tạo tất định:
//! font được nạp + đăng ký trước, rồi các plugin mới spawn hình của chúng.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod auth;
mod block_art;
mod board;
mod core_bridge;
mod ghost;
mod i18n;
mod input;
mod media;
mod menu_art;
mod menu_decor;
mod persistence;
mod theme;
mod transition;
mod tray;
mod ui;
mod vfx;

use audio::AudioPlugin;
use bevy::audio::AudioSource;
use bevy::camera::{Projection, ScalingMode};
use bevy::prelude::*;
use bevy::render::{
    RenderPlugin,
    settings::{Backends, RenderCreation, WgpuSettings},
};
use bevy::text::Font;
use bevy::window::{Window, WindowPlugin, WindowResizeConstraints};
use board::BoardPlugin;
use core_bridge::CorePlugin;
use ghost::GhostPlugin;
use i18n::Localization;
use input::DragDropPlugin;
use persistence::{PersistencePlugin, ScoresRes, SettingsRes};
use tray::TrayPlugin;
use ui::UiPlugin;
use vfx::VfxPlugin;

/// Trạng thái cấp cao của app (DESIGN §3.5).
#[derive(Debug, Clone, Copy, Default, Eq, PartialEq, Hash, States)]
pub enum AppState {
    #[default]
    Menu,
    Playing,
    Paused,
    GameOver,
}

fn main() {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--export-images")) {
        media::export_images();
        return;
    }
    let localization = Localization::new();
    let title = localization.t("game.title");

    // Nạp settings/scores trước khi tạo cửa sổ để áp dụng fullscreen +
    // kích thước đã lưu (DESIGN §3.11). File hỏng → mặc định (xem persistence).
    let dir = persistence::data_dir();
    let settings = persistence::load_settings(&dir);
    let scores = persistence::load_scores(&dir);
    let window_mode = if settings.fullscreen {
        bevy::window::WindowMode::BorderlessFullscreen(bevy::window::MonitorSelection::Current)
    } else {
        bevy::window::WindowMode::Windowed
    };
    // Không khóa tỉ lệ khung hình (không ép 16:9/9:16): cửa sổ resize tự do
    // theo màn hình PC — `AutoMin` lo canvas ở mọi tỉ lệ 16:10/16:9/21:9/4:3.
    let resolution: (u32, u32) = (
        settings.window_width.max(800.0) as u32,
        settings.window_height.max(450.0) as u32,
    );

    App::new()
        .insert_resource(ClearColor(theme::BG))
        .insert_resource(localization)
        .insert_resource(SettingsRes(settings))
        .insert_resource(ScoresRes {
            previous_best: scores.classic_best,
            scores,
        })
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title,
                        mode: window_mode,
                        resolution: resolution.into(),
                        resize_constraints: WindowResizeConstraints {
                            min_width: 800.0,
                            min_height: 450.0,
                            max_width: f32::INFINITY,
                            max_height: f32::INFINITY,
                        },
                        ..default()
                    }),
                    ..default()
                })
                // Trên Windows mặc định DX12 để tránh crash `igvk64.dll` trên
                // driver Intel HD/UHD đời cũ khi wgpu chọn Vulkan; vẫn tôn
                // trọng biến môi trường `WGPU_BACKEND` nếu người dùng tự đặt.
                .set(RenderPlugin {
                    render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
                        backends: Some(Backends::from_env().unwrap_or(
                            if cfg!(target_os = "windows") {
                                Backends::DX12
                            } else {
                                Backends::all()
                            },
                        )),
                        ..default()
                    })),
                    ..default()
                }),
        )
        .init_state::<AppState>()
        .add_plugins((
            CorePlugin,
            PersistencePlugin,
            BoardPlugin,
            TrayPlugin,
            DragDropPlugin,
            GhostPlugin,
            VfxPlugin,
            AudioPlugin,
            auth::AuthPlugin,
            UiPlugin,
        ))
        .add_systems(Startup, setup)
        .run();
}

fn setup(
    mut commands: Commands,
    mut fonts: ResMut<Assets<Font>>,
    mut audio_assets: ResMut<Assets<AudioSource>>,
    mut images: ResMut<Assets<Image>>,
    loc: Res<Localization>,
) {
    // Camera 2D với canvas ảo AutoMin 1080×1350 (DESIGN §3.6): Bevy tự scale
    // theo cửa sổ/logical pixel nên resize và DPI 125–200% không méo, không cắt.
    commands.spawn((
        Camera2d,
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::AutoMin {
                min_width: theme::CANVAS_MIN_WIDTH,
                min_height: theme::CANVAS_MIN_HEIGHT,
            },
            ..OrthographicProjection::default_2d()
        }),
    ));

    let regular = fonts.add(Font::from_bytes(
        include_bytes!("../assets/fonts/BeVietnamPro-Regular.ttf").to_vec(),
    ));
    let bold = fonts.add(Font::from_bytes(
        include_bytes!("../assets/fonts/BeVietnamPro-Bold.ttf").to_vec(),
    ));
    // Mặt italic thật dùng trực tiếp cho nhãn nghiêng (nút menu, phụ đề, modal):
    // handle font trong Bevy 0.20 là family alias 1 mặt chữ nên `FontStyle::Italic`
    // trên handle Bold không chuyển mặt được — xem `spawn_menu_main_button`.
    let bold_italic = fonts.add(Font::from_bytes(
        include_bytes!("../assets/fonts/BeVietnamPro-BoldItalic.ttf").to_vec(),
    ));
    let root = media::asset_root();
    let mut textures = media::Textures::new(&mut images, root.join("images"));
    let (menu_grad, menu_art) = menu_art::load_menu_assets(&mut textures);
    let block_art = block_art::load(&mut textures);
    transition::spawn(&mut commands, &block_art);
    board::spawn_board(&mut commands, &block_art);
    tray::spawn_tray(&mut commands, &block_art);
    ghost::spawn_ghost_pools(&mut commands, &block_art);
    audio::load_sfx(&mut commands, &mut audio_assets, &root.join("sounds"));
    vfx::spawn_vfx_pools(&mut commands, bold_italic.clone(), &block_art);
    let classic_theme = ui::ClassicTheme {
        regular: regular.clone(),
        bold: bold.clone(),
        bold_italic: bold_italic.clone(),
        block_art: block_art.clone(),
    };
    ui::spawn_hud(&mut commands, &loc, classic_theme, &menu_grad, &menu_art);
    commands.insert_resource(menu_grad);
    commands.insert_resource(menu_art);
    commands.insert_resource(block_art);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_bridge::{PlaceIntent, SessionRes};
    use bevy::state::app::StatesPlugin;

    #[test]
    fn resume_keeps_board_and_does_not_replay_start_music() {
        // Không mở cửa sổ thật, không có mixer: AudioPlayer tồn tại để đếm âm đã yêu cầu.
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .insert_resource(Localization::new())
            .insert_resource(SettingsRes(default()))
            .init_resource::<ScoresRes>()
            .init_resource::<auth::Auth>()
            .init_resource::<Assets<Font>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<AudioSource>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<Touches>()
            .add_message::<bevy::input::mouse::MouseButtonInput>()
            .add_message::<bevy::window::WindowFocused>()
            .add_plugins((
                CorePlugin,
                PersistencePlugin,
                DragDropPlugin,
                tray::TrayPlugin,
                AudioPlugin,
                UiPlugin,
            ))
            .add_systems(Startup, setup);
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_secs_f64(1. / 60.),
        ));
        app.world_mut().spawn(Window::default());
        app.update();
        let press = |app: &mut App, key| {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(key);
            app.update();
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .reset_all();
            app.update();
            // Run the curtain to completion with a deterministic clock.
            for _ in 0..100 {
                if !app.world().resource::<transition::Transition>().active() {
                    break;
                }
                app.update();
            }
            app.update();
        };
        // Dùng một handle riêng để kiểm tra nhạc nền ngay cả khi chưa có game_theme.wav.
        let theme = app
            .world_mut()
            .resource_mut::<Assets<AudioSource>>()
            .reserve_handle();
        app.world_mut()
            .resource_mut::<audio::SfxAssets>()
            .game_theme = Some(theme.clone());
        let game_music = |app: &mut App| {
            app.world_mut()
                .query::<(Entity, &AudioPlayer, &bevy::audio::PlaybackSettings)>()
                .iter(app.world())
                .filter(|(_, player, _)| player.0 == theme)
                .map(|(entity, _, settings)| (entity, settings.paused))
                .collect::<Vec<_>>()
        };
        assert!(game_music(&mut app).is_empty());
        // Account modal consumes menu shortcuts; Escape closes it before playing.
        app.world_mut().resource_mut::<auth::Auth>().open = true;
        press(&mut app, KeyCode::Enter);
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Menu
        );
        assert!(game_music(&mut app).is_empty());
        press(&mut app, KeyCode::Escape);
        assert!(!app.world().resource::<auth::Auth>().open);
        press(&mut app, KeyCode::Enter);
        let playing = game_music(&mut app);
        assert_eq!(playing.len(), 1);
        let track = playing[0].0;
        assert!(!playing[0].1);
        let start = app
            .world()
            .resource::<audio::SfxAssets>()
            .game_start
            .clone()
            .expect("game_start.wav");
        app.world_mut().write_message(PlaceIntent {
            slot: 0,
            x: 0,
            y: 0,
        });
        app.update();
        let points = app.world().resource::<SessionRes>().0.score();
        assert!(points > 0);
        press(&mut app, KeyCode::KeyP);
        assert_eq!(game_music(&mut app), [(track, true)]);
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Paused
        );
        press(&mut app, KeyCode::Escape);
        assert_eq!(game_music(&mut app), [(track, false)]);
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Playing
        );
        assert_eq!(app.world().resource::<SessionRes>().0.score(), points);
        assert_eq!(
            app.world_mut()
                .query::<&AudioPlayer>()
                .iter(app.world())
                .filter(|p| p.0 == start)
                .count(),
            1
        );
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Menu);
        app.update();
        assert!(game_music(&mut app).is_empty());
        press(&mut app, KeyCode::Space);
        assert_eq!(game_music(&mut app).len(), 1);
        assert_eq!(app.world().resource::<SessionRes>().0.score(), 0);
        assert_eq!(app.world().resource::<ScoresRes>().previous_best, points);
    }
}
