//! `BoardPlugin` — 64 sprite ô cố định, đồng bộ từ `GameSession` mỗi frame (§3.5).
//!
//! Không spawn/despawn khi xoá dòng: sprite chỉ đổi màu. Hàng/cột sắp xoá
//! (theo `preview` của ghost) được làm sáng ngay trên ô tương ứng (§3.8).

use crate::core_bridge::SessionRes;
use crate::ghost::drop_candidate;
use crate::input::{CursorWorld, HeldPiece};
use crate::theme;
use bevy::prelude::*;
use gridcalm_core::piece::ColorId;

#[derive(Component, Clone, Copy, Debug)]
pub struct BoardCell {
    pub x: u8,
    pub y: u8,
}

pub struct BoardPlugin;

impl Plugin for BoardPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, sync_board);
    }
}

/// Spawn nền bàn + 64 ô một lần ở Startup (gọi từ `main::setup` để thứ tự
/// khởi tạo tất định — xem ghi chú ở đó).
pub fn spawn_board(commands: &mut Commands) {
    commands.spawn((
        Sprite::from_color(theme::PANEL, Vec2::splat(theme::TILE * 8.0 + 24.0)),
        Transform::from_translation(theme::BOARD_CENTER.extend(-1.0)),
    ));
    for y in 0..8u8 {
        for x in 0..8u8 {
            commands.spawn((
                BoardCell { x, y },
                Sprite::from_color(theme::CELL_EMPTY, Vec2::splat(theme::BLOCK)),
                Transform::from_translation(theme::tile_center(x, y).extend(0.0)),
            ));
        }
    }
}

fn sync_board(
    session: Res<SessionRes>,
    held: Res<HeldPiece>,
    cursor: Res<CursorWorld>,
    mut cells: Query<(&BoardCell, &mut Sprite)>,
) {
    let grid = session.0.grid();

    // Hàng/cột sẽ xoá nếu đặt mảnh đang cầm tại ứng viên hiện tại (§3.8).
    let highlight_mask: u64 = match (&held.0, cursor.0) {
        (Some(h), Some(pos)) => drop_candidate(&session.0, h, pos)
            .and_then(|(x, y)| session.0.preview(h.slot, x, y))
            .map(|p| p.cells_mask)
            .unwrap_or(0),
        _ => 0,
    };

    for (cell, mut sprite) in &mut cells {
        let bit = 1u64 << (cell.y * 8 + cell.x);
        let base = match ColorId::from_u8(grid.color_at(cell.x, cell.y)) {
            Some(id) => theme::block_color(id),
            None => theme::CELL_EMPTY,
        };
        sprite.color = if bit & highlight_mask != 0 {
            theme::brighten(base, 0.45)
        } else {
            base
        };
    }
}
