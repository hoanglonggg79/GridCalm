//! `BoardPlugin` — 64 sprite ô cố định, đồng bộ từ `GameSession` mỗi frame (§3.5).
//!
//! Không spawn/despawn khi xoá dòng: sprite chỉ đổi màu. Hàng/cột sắp xoá
//! (theo `preview` của ghost) được làm sáng ngay trên ô tương ứng (§3.8).

use crate::AppState;
use crate::block_art::BlockArt;
use crate::core_bridge::SessionRes;
use crate::ghost::drop_candidate;
use crate::input::{CursorWorld, HeldPiece};
use crate::theme;
use bevy::prelude::*;
use gridcalm_core::piece::ColorId;

/// Viền chàm 18 đơn vị quanh lưới.
pub const BOARD_PANEL_SIZE: f32 = theme::TILE * 8.0 + 36.0;

#[derive(Component, Clone, Copy, Debug)]
pub struct BoardCell {
    pub x: u8,
    pub y: u8,
}

/// Đánh dấu nền bàn để ẩn cùng các ô khi ở Menu (không dựa vào overlay phủ lên).
#[derive(Component)]
pub struct BoardPanel;

#[derive(Component)]
struct PreviewRim(u64);

pub struct BoardPlugin;

impl Plugin for BoardPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, sync_board.in_set(crate::core_bridge::Turn::Display));
    }
}

/// Spawn nền bàn + 64 ô một lần ở Startup (gọi từ `main::setup` để thứ tự
/// khởi tạo tất định — xem ghi chú ở đó).
pub fn spawn_board(commands: &mut Commands, art: &BlockArt) {
    commands.spawn((
        BoardPanel,
        Sprite {
            image: art.board.clone(),
            custom_size: Some(Vec2::new(BOARD_PANEL_SIZE, BOARD_PANEL_SIZE)),
            ..default()
        },
        Transform::from_translation(theme::BOARD_CENTER.extend(-1.0)),
        Visibility::Hidden,
    ));
    for y in 0..8u8 {
        for x in 0..8u8 {
            commands.spawn((
                PreviewRim(1u64 << (y * 8 + x)),
                Sprite {
                    image: art.rim.clone(),
                    custom_size: Some(Vec2::splat(theme::TILE)),
                    ..default()
                },
                Transform::from_translation(theme::tile_center(x, y).extend(3.1)),
                Visibility::Hidden,
            ));
            commands.spawn((
                BoardCell { x, y },
                Sprite {
                    image: art.empty.clone(),
                    custom_size: Some(Vec2::splat(theme::BLOCK)),
                    ..default()
                },
                Transform::from_translation(theme::tile_center(x, y).extend(0.0)),
                Visibility::Hidden,
            ));
        }
    }
}

fn sync_board(
    state: Res<State<AppState>>,
    session: Res<SessionRes>,
    art: Res<BlockArt>,
    held: Res<HeldPiece>,
    cursor: Res<CursorWorld>,
    mut cells: Query<(&BoardCell, &mut Sprite, &mut Visibility, &mut Transform)>,
    mut panels: Query<&mut Visibility, (With<BoardPanel>, Without<BoardCell>)>,
    mut rims: Query<
        (&PreviewRim, &mut Sprite, &mut Visibility),
        (Without<BoardPanel>, Without<BoardCell>),
    >,
) {
    // Bàn cờ chỉ thuộc ván đấu: ẩn hẳn ở Menu thay vì trông chờ overlay phủ kín
    // (overlay mất texture là lộ bàn ngay).
    let target = if *state.get() == AppState::Menu {
        Visibility::Hidden
    } else {
        Visibility::Visible
    };
    for mut vis in &mut panels {
        *vis = target;
    }
    let grid = session.0.grid();

    // Hàng/cột sẽ xoá nếu đặt mảnh đang cầm tại ứng viên hiện tại (§3.8).
    let highlight_mask: u64 = match (&held.0, cursor.0) {
        (Some(h), Some(pos)) => drop_candidate(&session.0, h, pos)
            .and_then(|(x, y)| session.0.preview(h.slot, x, y))
            .map(|p| p.cells_mask)
            .unwrap_or(0),
        _ => 0,
    };

    let preview_color = held
        .0
        .as_ref()
        .and_then(|h| session.0.tray().get(h.slot))
        .map(|p| p.color());
    for (rim, mut sprite, mut vis) in &mut rims {
        *vis = Visibility::Hidden;
        if rim.0 & highlight_mask != 0
            && let Some(id) = preview_color
        {
            *vis = target;
            sprite.color = theme::brighten(theme::block_color(id), 0.66);
        }
    }
    for (cell, mut sprite, mut vis, mut transform) in &mut cells {
        *vis = target;
        let bit = 1u64 << (cell.y * 8 + cell.x);
        let filled = ColorId::from_u8(grid.color_at(cell.x, cell.y));
        let highlighted = bit & highlight_mask != 0;
        let target_image = match filled {
            Some(id) => art.block(if highlighted {
                preview_color.unwrap_or(id)
            } else {
                id
            }),
            None => art.empty.clone(),
        };
        if sprite.image != target_image {
            sprite.image = target_image;
        }
        sprite.color = if highlighted {
            Color::srgb(1.10, 1.10, 1.10)
        } else {
            Color::WHITE
        };
        transform.translation.z = if highlighted { 1.5 } else { 0.0 };
    }
}
