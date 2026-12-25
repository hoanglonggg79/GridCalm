//! `GhostPlugin` — ghost mờ tại ô đích + mảnh đang cầm bay theo con trỏ (§3.8).
//!
//! Cả ghost lẫn lúc thả đều dùng cùng một hàm [`drop_candidate`]:
//! `core::geom::resolve_drop_origin` để tìm ô ứng viên, rồi
//! `GameSession::preview` để xác nhận đặt được — thứ người chơi thấy chính là
//! thứ được đặt (§3.7). Pool cố định 9 + 9 sprite, không cấp phát mỗi frame.

use crate::block_art::BlockArt;
use crate::core_bridge::SessionRes;
use crate::input::{CursorWorld, Held, HeldPiece};
use crate::theme;
use bevy::prelude::*;
use gridcalm_core::geom::resolve_drop_origin;
use gridcalm_core::session::GameSession;

#[derive(Component, Clone, Copy, Debug)]
pub struct GhostCell {
    pub index: usize,
}

#[derive(Component, Clone, Copy, Debug)]
pub struct HeldCell {
    pub index: usize,
}

pub struct GhostPlugin;

impl Plugin for GhostPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (sync_ghost, sync_held_piece).in_set(crate::core_bridge::Turn::Display),
        );
    }
}

/// Ô gốc đặt được của mảnh đang cầm (`None` nếu ngoài bàn/va chạm/không có preview).
pub fn drop_candidate(
    session: &GameSession,
    held: &Held,
    cursor_world: Vec2,
) -> Option<(u32, u32)> {
    let piece = session.tray().get(held.slot)?;
    let shape = piece.shape();
    let (x, y) = resolve_drop_origin(
        theme::world_to_tile(cursor_world),
        held.anchor,
        shape.w,
        shape.h,
    )?;
    session.preview(held.slot, x, y)?;
    Some((x, y))
}

/// Spawn pool ghost (mờ) + pool mảnh đang cầm, đều ẩn lúc đầu (gọi từ `main::setup`).
pub fn spawn_ghost_pools(commands: &mut Commands, art: &BlockArt) {
    for index in 0..9 {
        commands.spawn((
            GhostCell { index },
            Sprite {
                image: art.empty.clone(),
                custom_size: Some(Vec2::splat(theme::BLOCK)),
                color: Color::WHITE.with_alpha(0.35),
                ..default()
            },
            Transform::from_translation(Vec3::ZERO),
            Visibility::Hidden,
        ));
    }
    for index in 0..9 {
        commands.spawn((
            HeldCell { index },
            Sprite {
                image: art.empty.clone(),
                custom_size: Some(Vec2::splat(theme::BLOCK)),
                ..default()
            },
            Transform::from_translation(Vec3::ZERO),
            Visibility::Hidden,
        ));
    }
}

fn sync_ghost(
    session: Res<SessionRes>,
    art: Res<BlockArt>,
    held: Res<HeldPiece>,
    cursor: Res<CursorWorld>,
    mut ghosts: Query<
        (&GhostCell, &mut Sprite, &mut Transform, &mut Visibility),
        Without<HeldCell>,
    >,
) {
    let candidate = match (&held.0, cursor.0) {
        (Some(h), Some(pos)) => drop_candidate(&session.0, h, pos),
        _ => None,
    };
    let Some((ox, oy)) = candidate else {
        for (_, _, _, mut vis) in &mut ghosts {
            *vis = Visibility::Hidden;
        }
        return;
    };
    let h = held.0.as_ref().expect("candidate chỉ có khi đang cầm mảnh");
    // Phòng thủ: nếu slot không còn mảnh (vd ván mới giữa frame), ẩn ghost
    // thay vì panic — `candidate` ở trên đã kiểm tra, nhưng trạng thái có thể
    // đã đổi khi hệ thống khác chạy trước trong cùng frame.
    let Some(piece) = session.0.tray().get(h.slot) else {
        for (_, _, _, mut vis) in &mut ghosts {
            *vis = Visibility::Hidden;
        }
        return;
    };
    let shape = piece.shape();
    let target = art.block(piece.color());
    for (cell, mut sprite, mut transform, mut vis) in &mut ghosts {
        match shape.cells().get(cell.index) {
            Some(&(cx, cy)) => {
                let center = theme::tile_center(ox as u8 + cx, oy as u8 + cy);
                transform.translation = center.extend(2.0);
                if sprite.image != target {
                    sprite.image = target.clone();
                }
                sprite.color = Color::WHITE.with_alpha(0.45);
                *vis = Visibility::Visible;
            }
            None => *vis = Visibility::Hidden,
        }
    }
}

fn sync_held_piece(
    session: Res<SessionRes>,
    art: Res<BlockArt>,
    held: Res<HeldPiece>,
    cursor: Res<CursorWorld>,
    mut cells: Query<(&HeldCell, &mut Sprite, &mut Transform, &mut Visibility), Without<GhostCell>>,
) {
    let (Some(h), Some(pos)) = (&held.0, cursor.0) else {
        for (_, _, _, mut vis) in &mut cells {
            *vis = Visibility::Hidden;
        }
        return;
    };
    let Some(piece) = session.0.tray().get(h.slot) else {
        for (_, _, _, mut vis) in &mut cells {
            *vis = Visibility::Hidden;
        }
        return;
    };
    let shape = piece.shape();
    let target = art.block(piece.color());

    // Mảnh theo con trỏ, ghost bám ô đích; chỉ snap mảnh đỏ khi va chạm.
    // Ứng viên resolve được nhưng va chạm vẫn bám lưới — nhưng mảnh được nhuộm
    // đỏ để báo "không đặt được ở đây" thay vì trông như đặt hợp lệ (§3.8).
    let snapped_origin = resolve_drop_origin(theme::world_to_tile(pos), h.anchor, shape.w, shape.h)
        .map(|(x, y)| (x as u8, y as u8));
    let invalid_snap = snapped_origin.is_some() && drop_candidate(&session.0, h, pos).is_none();

    for (cell, mut sprite, mut transform, mut vis) in &mut cells {
        let Some(&(cx, cy)) = shape.cells().get(cell.index) else {
            *vis = Visibility::Hidden;
            continue;
        };
        let center = match snapped_origin.filter(|_| invalid_snap) {
            Some((ox, oy)) => theme::tile_center(ox + cx, oy + cy),
            None => {
                // Góc trên-trái bbox tự do = con trỏ − anchor (theo đơn vị ô).
                let origin = pos - Vec2::new(h.anchor.0 * theme::TILE, -h.anchor.1 * theme::TILE);
                origin
                    + Vec2::new(
                        cx as f32 * theme::TILE + theme::TILE * 0.5,
                        -(cy as f32 * theme::TILE + theme::TILE * 0.5),
                    )
            }
        };
        transform.translation = center.extend(3.0);
        if sprite.image != target {
            sprite.image = target.clone();
        }
        sprite.color = if invalid_snap {
            theme::invalid_tint(Color::WHITE)
        } else if snapped_origin.is_some() {
            Color::WHITE.with_alpha(0.60)
        } else {
            Color::WHITE
        };
        *vis = Visibility::Visible;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_grab_keeps_each_cell_under_pointer_at_both_board_edges() {
        for seed in 0..32 {
            let game = GameSession::new(seed);
            for slot in 0..3 {
                let piece = game.tray().get(slot).unwrap();
                let shape = piece.shape();
                for &(dx, dy) in shape.cells() {
                    let press_pos = theme::tray_cell_center(slot, (dx, dy), shape.w, shape.h);
                    let (grabbed, anchor) =
                        theme::tray_hit(press_pos, game.tray().slots()).unwrap();
                    assert_eq!(grabbed, slot);
                    let held = Held {
                        slot,
                        anchor,
                        press_pos,
                        touch: None,
                        moved: true,
                        click_locked: false,
                    };
                    for (x, y) in [(0, 0), (8 - shape.w, 8 - shape.h)] {
                        let pointer = theme::tile_center(x + dx, y + dy);
                        let (ox, oy) = drop_candidate(&game, &held, pointer).unwrap();
                        let outcome = game.clone().place(slot, ox, oy).unwrap();
                        assert!(
                            outcome.placed[..outcome.placed_count as usize]
                                .contains(&(x + dx, y + dy))
                        );
                        assert_eq!((ox, oy), (x as u32, y as u32));
                    }
                }
            }
        }
    }
}
