//! `TrayPlugin` — 3 slot cố định, mảnh hiển thị theo `GameSession` (§3.5).
//!
//! Pool cố định 3 slot × 9 ô spawn một lần; slot đang bị cầm (held) hoặc trống
//! thì ẩn các ô của slot đó. Plugin không tự quyết định slot trống — chỉ phản
//! ánh trạng thái core (slot đã đặt trống tới lần refill, §2.1).

use crate::core_bridge::SessionRes;
use crate::input::HeldPiece;
use crate::theme;
use bevy::prelude::*;

#[derive(Component, Clone, Copy, Debug)]
pub struct TrayCell {
    pub slot: usize,
    /// Chỉ số ô trong mảnh (0..9), khớp thứ tự `PieceShape::cells()`.
    pub index: usize,
}

pub struct TrayPlugin;

impl Plugin for TrayPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, sync_tray);
    }
}

/// Spawn nền 3 slot + pool 54 sprite ô (ẩn) một lần (gọi từ `main::setup`).
pub fn spawn_tray(commands: &mut Commands) {
    for &x in &theme::TRAY_SLOT_X {
        commands.spawn((
            Sprite::from_color(theme::PANEL, Vec2::new(300.0, 200.0)),
            Transform::from_translation(Vec2::new(x, theme::TRAY_Y).extend(-1.0)),
        ));
    }
    for slot in 0..3 {
        for index in 0..9 {
            commands.spawn((
                TrayCell { slot, index },
                Sprite::from_color(Color::WHITE, Vec2::splat(theme::TRAY_TILE - 8.0)),
                Transform::from_translation(Vec3::ZERO),
                Visibility::Hidden,
            ));
        }
    }
}

fn sync_tray(
    session: Res<SessionRes>,
    held: Res<HeldPiece>,
    mut cells: Query<(&TrayCell, &mut Sprite, &mut Transform, &mut Visibility)>,
) {
    let held_slot = held.0.as_ref().map(|h| h.slot);
    for (cell, mut sprite, mut transform, mut visibility) in &mut cells {
        let piece = if held_slot == Some(cell.slot) {
            None // mảnh đang bay theo con trỏ, tray slot để trống (§3.7)
        } else {
            session.0.tray().get(cell.slot)
        };
        let Some(piece) = piece else {
            *visibility = Visibility::Hidden;
            continue;
        };
        let shape = piece.shape();
        let Some(&(cx, cy)) = shape.cells().get(cell.index) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        let center = theme::tray_cell_center(cell.slot, (cx, cy), shape.w, shape.h);
        transform.translation = center.extend(1.0);
        // Ô tray thu nhỏ theo mảnh dài (vd I5) — xem `theme::tray_tile_size`.
        sprite.custom_size = Some(Vec2::splat(theme::tray_tile_size(shape.w, shape.h) - 8.0));
        sprite.color = theme::block_color(piece.color());
        *visibility = Visibility::Visible;
    }
}
