//! `TrayPlugin` — 3 slot cố định, mảnh hiển thị theo `GameSession` (§3.5).
//!
//! Pool cố định 3 slot × 9 ô spawn một lần; slot đang bị cầm (held) hoặc trống
//! thì ẩn các ô của slot đó. Plugin không tự quyết định slot trống — chỉ phản
//! ánh trạng thái core (slot đã đặt trống tới lần refill, §2.1).

use crate::AppState;
use crate::block_art::BlockArt;
use crate::core_bridge::SessionRes;
use crate::input::{CursorWorld, HeldPiece};
use crate::theme;
use bevy::prelude::*;

/// Đánh dấu nền slot tray để ẩn cùng các ô mảnh khi ở Menu.
#[derive(Component)]
pub struct TrayPanel(usize);

#[derive(Component, Clone, Copy, Debug)]
pub struct TrayCell {
    pub slot: usize,
    /// Chỉ số ô trong mảnh (0..9), khớp thứ tự `PieceShape::cells()`.
    pub index: usize,
}

pub struct TrayPlugin;

impl Plugin for TrayPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, sync_tray.in_set(crate::core_bridge::Turn::Display));
    }
}

/// Spawn nền 3 slot + pool 27 sprite ô (ẩn) một lần (gọi từ `main::setup`).
pub fn spawn_tray(commands: &mut Commands, art: &BlockArt) {
    for (slot, &x) in theme::TRAY_SLOT_X.iter().enumerate() {
        commands.spawn((
            TrayPanel(slot),
            Sprite {
                image: art.tray.clone(),
                custom_size: Some(Vec2::new(260.0, 272.0)),
                ..default()
            },
            Transform::from_translation(Vec2::new(x, theme::TRAY_Y).extend(-1.0)),
            Visibility::Hidden,
        ));
    }
    for slot in 0..3 {
        for index in 0..9 {
            commands.spawn((
                TrayCell { slot, index },
                Sprite {
                    image: art.empty.clone(),
                    custom_size: Some(Vec2::splat(theme::TRAY_TILE - 8.0)),
                    ..default()
                },
                Transform::from_translation(Vec3::ZERO),
                Visibility::Hidden,
            ));
        }
    }
}

fn sync_tray(
    state: Res<State<AppState>>,
    session: Res<SessionRes>,
    art: Res<BlockArt>,
    held: Res<HeldPiece>,
    cursor: Res<CursorWorld>,
    mut cells: Query<(&TrayCell, &mut Sprite, &mut Transform, &mut Visibility)>,
    mut panels: Query<(&TrayPanel, &mut Sprite, &mut Visibility), Without<TrayCell>>,
) {
    // Tray thuộc ván đấu: ẩn hẳn ở Menu (nền slot lẫn ô mảnh) — không trông
    // chờ overlay phủ kín như trước.
    if *state.get() == AppState::Menu {
        for (_, _, mut vis) in &mut panels {
            *vis = Visibility::Hidden;
        }
        for (_, _, _, mut vis) in &mut cells {
            *vis = Visibility::Hidden;
        }
        return;
    }
    let held_slot = held.0.as_ref().map(|h| h.slot);
    let focused = held_slot.or_else(|| {
        cursor
            .0
            .and_then(|pos| theme::tray_hit(pos, session.0.tray().slots()))
            .map(|hit| hit.0)
    });
    for (panel, mut sprite, mut vis) in &mut panels {
        *vis = Visibility::Visible;
        sprite.color = if session.0.tray().get(panel.0).is_none() {
            Color::srgba(0.65, 0.7, 0.85, 0.5)
        } else if focused == Some(panel.0) {
            Color::srgb(1.1, 1.55, 1.45)
        } else {
            Color::WHITE
        };
    }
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
        let size = theme::tray_tile_size(shape.w, shape.h) * theme::BLOCK / theme::TILE;
        sprite.custom_size = Some(Vec2::splat(size));
        let target_image = art.block(piece.color());
        if sprite.image != target_image {
            sprite.image = target_image;
        }
        sprite.color = Color::WHITE;
        *visibility = Visibility::Visible;
    }
}
