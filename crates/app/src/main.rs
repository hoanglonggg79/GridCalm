//! GridCalm — tầng Bevy (vertical slice, Phase 2).
//!
//! Luật chơi nằm trọn trong `gridcalm-core`; app này chỉ chuyển ý định người
//! chơi thành lời gọi core và vẽ lại theo `GameSession` / `MoveOutcome`
//! (DESIGN §3.1, §3.5). Mọi spawn ban đầu (bàn, tray, ghost, HUD) diễn ra
//! trong một hệ thống Startup duy nhất [`setup`] để thứ tự khởi tạo tất định:
//! font được nạp + đăng ký trước, rồi các plugin mới spawn hình của chúng.

mod board;
mod core_bridge;
mod ghost;
mod i18n;
mod input;
mod theme;
mod tray;
mod ui;

use bevy::camera::{Projection, ScalingMode};
use bevy::prelude::*;
use bevy::text::Font;
use bevy::window::{Window, WindowPlugin, WindowResizeConstraints};
use board::BoardPlugin;
use core_bridge::CorePlugin;
use ghost::GhostPlugin;
use i18n::Localization;
use input::DragDropPlugin;
use tray::TrayPlugin;
use ui::UiPlugin;

/// Trạng thái cấp cao của app (DESIGN §3.5 — `Menu`/`Loading` làm đầy đủ ở Phase 3).
#[derive(Debug, Clone, Copy, Default, Eq, PartialEq, Hash, States)]
pub enum AppState {
    #[default]
    Playing,
    Paused,
    GameOver,
}

fn main() {
    let localization = Localization::new();
    let title = localization.t("game.title");

    App::new()
        .insert_resource(ClearColor(theme::BG))
        .insert_resource(localization)
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title,
                resolution: (900, 1000).into(),
                resize_constraints: WindowResizeConstraints {
                    min_width: 640.0,
                    min_height: 720.0,
                    max_width: f32::INFINITY,
                    max_height: f32::INFINITY,
                },
                ..default()
            }),
            ..default()
        }))
        .init_state::<AppState>()
        .add_plugins((
            CorePlugin,
            BoardPlugin,
            TrayPlugin,
            DragDropPlugin,
            GhostPlugin,
            UiPlugin,
        ))
        .add_systems(Startup, setup)
        .run();
}

fn setup(mut commands: Commands, mut fonts: ResMut<Assets<Font>>, loc: Res<Localization>) {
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
    board::spawn_board(&mut commands);
    tray::spawn_tray(&mut commands);
    ghost::spawn_ghost_pools(&mut commands);
    ui::spawn_hud(&mut commands, &loc, regular, bold);
}
