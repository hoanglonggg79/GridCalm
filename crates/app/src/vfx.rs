//! `VfxPlugin` — game juice Phase 4 (DESIGN §3.5, §3.13, §4):
//! - Tween nảy khối khi đặt (`BoardPopTimers` + `Transform::scale` của `BoardCell`)
//! - Flash dòng xoá (pool cố định 64 sprite phủ bàn)
//! - Particle pool mảnh vỡ (128 sprite cố định, tái sử dụng vòng tròn)
//! - Floating text `+điểm` / `COMBO ×n` (pool 8 `Text2d` cố định)
//! - Screen shake nhẹ trên `Camera2d` khi xoá dòng
//!
//! Không spawn/despawn hàng loạt khi xoá dòng; toàn bộ animation dùng
//! `time.delta_secs()` (không dùng `FixedUpdate`) để mượt như nhau trên
//! 60/144/240 Hz.

use crate::AppState;
use crate::board::BoardCell;
use crate::core_bridge::{LinesCleared, PiecePlaced, RestartIntent};
use crate::i18n::Localization;
use crate::persistence::SettingsRes;
use crate::theme;
use bevy::prelude::*;
use bevy::text::Font;

const POP_DURATION: f32 = 0.18;
const FLASH_DURATION: f32 = 0.16;
const PARTICLE_POOL: usize = 128;
const FLOAT_TEXT_POOL: usize = 8;

/// Bộ đếm nảy cho 64 ô bàn (`y * 8 + x`).
#[derive(Resource)]
pub struct BoardPopTimers(pub [f32; 64]);

impl Default for BoardPopTimers {
    fn default() -> Self {
        Self([0.0; 64])
    }
}

/// Trạng thái rung camera nhẹ khi xoá dòng.
#[derive(Resource, Default)]
pub struct CameraShake {
    pub intensity: f32,
    pub timer: f32,
    pub duration: f32,
}

#[derive(Resource, Default)]
struct VfxCursors {
    particle: usize,
    float_text: usize,
    rng: u32,
}

impl VfxCursors {
    fn next_f32(&mut self) -> f32 {
        // xorshift32 nhẹ chỉ phục vụ góc/tốc độ hạt thẩm mỹ (không đụng core RNG).
        let mut x = if self.rng == 0 { 0xA3C5_9AC3 } else { self.rng };
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x & 0xFFFF) as f32 / 65_535.0
    }
}

#[derive(Component)]
pub struct FlashCell {
    pub index: usize,
    pub timer: f32,
}

#[derive(Component)]
pub struct Particle {
    pub index: usize,
    pub vel: Vec2,
    pub timer: f32,
    pub duration: f32,
    pub base_size: f32,
    pub base_color: Color,
}

#[derive(Component)]
pub struct FloatText {
    pub index: usize,
    pub timer: f32,
    pub duration: f32,
    pub base_color: Color,
}

pub struct VfxPlugin;

impl Plugin for VfxPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<BoardPopTimers>()
            .init_resource::<CameraShake>()
            .init_resource::<VfxCursors>()
            .add_systems(Update, handle_vfx_messages)
            .add_systems(
                Update,
                (
                    update_board_pop,
                    update_flash_cells,
                    update_particles,
                    update_float_texts,
                    update_camera_shake,
                )
                    .after(handle_vfx_messages)
                    .run_if(not(in_state(AppState::Paused))),
            )
            .add_systems(OnEnter(AppState::Paused), reset_camera_offset);
    }
}

/// Spawn các pool VFX cố định một lần ở Startup (gọi từ `main::setup`).
pub fn spawn_vfx_pools(commands: &mut Commands, bold_font: Handle<Font>) {
    for y in 0..8u8 {
        for x in 0..8u8 {
            let index = (y as usize) * 8 + x as usize;
            commands.spawn((
                FlashCell { index, timer: 0.0 },
                Sprite::from_color(
                    Color::WHITE.with_alpha(0.0),
                    Vec2::splat(theme::BLOCK + 4.0),
                ),
                Transform::from_translation(theme::tile_center(x, y).extend(2.5)),
                Visibility::Hidden,
            ));
        }
    }

    for index in 0..PARTICLE_POOL {
        commands.spawn((
            Particle {
                index,
                vel: Vec2::ZERO,
                timer: 0.0,
                duration: 0.45,
                base_size: 14.0,
                base_color: theme::ACCENT,
            },
            Sprite::from_color(theme::ACCENT, Vec2::splat(14.0)),
            Transform::from_translation(Vec3::new(0.0, 0.0, 3.5)),
            Visibility::Hidden,
        ));
    }

    for index in 0..FLOAT_TEXT_POOL {
        commands.spawn((
            FloatText {
                index,
                timer: 0.0,
                duration: 0.75,
                base_color: theme::ACCENT,
            },
            Text2d::new(String::new()),
            TextFont {
                font: bold_font.clone().into(),
                font_size: FontSize::Px(36.0),
                ..default()
            },
            TextLayout::justify(Justify::Center),
            TextColor(theme::ACCENT),
            Transform::from_translation(Vec3::new(0.0, 0.0, 6.0)),
            Visibility::Hidden,
        ));
    }
}

/// Đường cong nảy mượt (overshoot nhẹ): `0.78 -> 1.10 -> 1.0`.
pub fn pop_scale(progress: f32) -> f32 {
    let t = progress.clamp(0.0, 1.0);
    if t < 0.45 {
        let u = t / 0.45;
        0.78 + (1.10 - 0.78) * (1.0 - (1.0 - u) * (1.0 - u))
    } else {
        let u = (t - 0.45) / 0.55;
        1.10 + (1.0 - 1.10) * (1.0 - (1.0 - u) * (1.0 - u))
    }
}

fn next_ring_index(cursor: &mut usize, len: usize) -> usize {
    let i = *cursor % len;
    *cursor = (*cursor + 1) % len;
    i
}

fn handle_vfx_messages(
    loc: Res<Localization>,
    settings: Res<SettingsRes>,
    mut placed_msgs: MessageReader<PiecePlaced>,
    mut cleared_msgs: MessageReader<LinesCleared>,
    mut restart_msgs: MessageReader<RestartIntent>,
    mut pop_timers: ResMut<BoardPopTimers>,
    mut shake: ResMut<CameraShake>,
    mut cursors: ResMut<VfxCursors>,
    mut flashes: Query<
        (&mut FlashCell, &mut Sprite, &mut Visibility),
        (Without<Particle>, Without<FloatText>),
    >,
    mut particles: Query<
        (&mut Particle, &mut Sprite, &mut Transform, &mut Visibility),
        (Without<FlashCell>, Without<FloatText>),
    >,
    mut floats: Query<
        (
            &mut FloatText,
            &mut Text2d,
            &mut TextColor,
            &mut Transform,
            &mut Visibility,
        ),
        (Without<FlashCell>, Without<Particle>),
    >,
) {
    if restart_msgs.read().count() > 0 {
        pop_timers.0 = [0.0; 64];
        *shake = CameraShake::default();
        for (mut f, _, mut vis) in &mut flashes {
            f.timer = 0.0;
            *vis = Visibility::Hidden;
        }
        for (mut p, _, _, mut vis) in &mut particles {
            p.timer = 0.0;
            *vis = Visibility::Hidden;
        }
        for (mut ft, _, _, _, mut vis) in &mut floats {
            ft.timer = 0.0;
            *vis = Visibility::Hidden;
        }
    }

    for msg in placed_msgs.read() {
        let count = msg.0.placed_count as usize;
        for &(x, y) in &msg.0.placed[..count.min(9)] {
            let idx = (y as usize) * 8 + x as usize;
            // Không cho ô vừa bị xoá ngay trên cùng nước đi bị nảy nền trống.
            if idx < 64 && msg.0.cells_cleared & (1u64 << idx) == 0 {
                pop_timers.0[idx] = POP_DURATION;
            }
        }
    }

    let cleared_events: Vec<_> = cleared_msgs.read().cloned().collect();
    if cleared_events.is_empty() {
        return;
    }

    for ev in &cleared_events {
        let outcome = &ev.0;
        let line_count = outcome.lines.line_count();
        let mask = outcome.cells_cleared;
        let accent = theme::brighten(theme::block_color(outcome.placed_color), 0.35);

        // 1) Flash sáng các ô bị xoá.
        for (mut flash, mut sprite, mut vis) in &mut flashes {
            if mask & (1u64 << flash.index) != 0 {
                flash.timer = FLASH_DURATION;
                sprite.color = Color::WHITE.with_alpha(0.9);
                *vis = Visibility::Visible;
            }
        }

        // 2) Rung camera nhẹ tỷ lệ theo số dòng xoá (tôn trọng cài đặt tắt rung).
        if settings.0.screen_shake {
            let new_intensity = (3.5 + line_count as f32 * 2.5).min(13.0);
            if new_intensity >= shake.intensity || shake.timer <= 0.0 {
                shake.intensity = new_intensity;
                shake.duration = (0.14 + line_count as f32 * 0.02).min(0.22);
                shake.timer = shake.duration;
            }
        }

        // 3) Phát hạt mảnh vỡ từ các ô vừa xoá (tái sử dụng pool cố định, lookup O(1)).
        let cleared_count = mask.count_ones().max(1);
        let per_cell = if cleared_count <= 16 { 5 } else { 3 };
        let mut origins: [Option<Vec2>; PARTICLE_POOL] = [None; PARTICLE_POOL];
        let mut sum_pos = Vec2::ZERO;
        let mut pos_count = 0.0f32;
        for y in 0..8u8 {
            for x in 0..8u8 {
                if mask & (1u64 << (y * 8 + x)) != 0 {
                    let center = theme::tile_center(x, y);
                    sum_pos += center;
                    pos_count += 1.0;
                    for _ in 0..per_cell {
                        let slot = next_ring_index(&mut cursors.particle, PARTICLE_POOL);
                        origins[slot] = Some(center);
                    }
                }
            }
        }

        for (mut p, mut sprite, mut tf, mut vis) in &mut particles {
            if let Some(origin) = origins[p.index] {
                let angle = cursors.next_f32() * std::f32::consts::TAU;
                let speed = 130.0 + cursors.next_f32() * 230.0;
                p.vel = Vec2::new(angle.cos() * speed, angle.sin() * speed + 70.0);
                p.duration = 0.36 + cursors.next_f32() * 0.18;
                p.timer = p.duration;
                p.base_size = 10.0 + cursors.next_f32() * 10.0;
                p.base_color = accent;
                sprite.color = accent;
                sprite.custom_size = Some(Vec2::splat(p.base_size));
                tf.translation = origin.extend(3.5);
                *vis = Visibility::Visible;
            }
        }

        // 4) Floating text `+điểm` (và `COMBO ×n` nếu combo ≥ 2).
        let center = if pos_count > 0.0 {
            sum_pos / pos_count
        } else {
            theme::BOARD_CENTER
        };
        let pts_slot = next_ring_index(&mut cursors.float_text, FLOAT_TEXT_POOL);
        let pts_text = loc.t_fmt(
            "vfx.points",
            &[("points", &outcome.points_cleared.to_string())],
        );
        let combo_slot = if outcome.combo >= 2 {
            Some((
                next_ring_index(&mut cursors.float_text, FLOAT_TEXT_POOL),
                loc.t_fmt("hud.combo", &[("combo", &outcome.combo.to_string())]),
            ))
        } else {
            None
        };

        for (mut ft, mut text, mut color, mut tf, mut vis) in &mut floats {
            if ft.index == pts_slot {
                ft.duration = 0.72;
                ft.timer = ft.duration;
                ft.base_color = theme::TEXT_MAIN;
                text.0 = pts_text.clone();
                color.0 = ft.base_color;
                tf.translation = center.extend(6.0);
                tf.scale = Vec3::ONE;
                *vis = Visibility::Visible;
            } else if let Some((slot, ref label)) = combo_slot {
                if ft.index == slot {
                    ft.duration = 0.90;
                    ft.timer = ft.duration;
                    ft.base_color = theme::ACCENT;
                    text.0 = label.clone();
                    color.0 = ft.base_color;
                    tf.translation = (center + Vec2::new(0.0, 48.0)).extend(6.2);
                    tf.scale = Vec3::splat(1.12);
                    *vis = Visibility::Visible;
                }
            }
        }
    }
}

fn update_board_pop(
    time: Res<Time>,
    mut timers: ResMut<BoardPopTimers>,
    mut cells: Query<(&BoardCell, &mut Transform)>,
) {
    let dt = time.delta_secs();
    for timer in &mut timers.0 {
        if *timer > 0.0 {
            *timer = (*timer - dt).max(0.0);
        }
    }
    for (cell, mut tf) in &mut cells {
        let idx = (cell.y as usize) * 8 + cell.x as usize;
        let t = timers.0[idx];
        let s = if t > 0.0 {
            pop_scale(1.0 - t / POP_DURATION)
        } else {
            1.0
        };
        tf.scale = Vec3::splat(s);
    }
}

fn update_flash_cells(
    time: Res<Time>,
    mut flashes: Query<(&mut FlashCell, &mut Sprite, &mut Visibility)>,
) {
    let dt = time.delta_secs();
    for (mut flash, mut sprite, mut vis) in &mut flashes {
        if flash.timer <= 0.0 {
            continue;
        }
        flash.timer = (flash.timer - dt).max(0.0);
        if flash.timer <= 0.0 {
            *vis = Visibility::Hidden;
        } else {
            let alpha = (flash.timer / FLASH_DURATION) * 0.9;
            sprite.color = Color::WHITE.with_alpha(alpha);
        }
    }
}

fn update_particles(
    time: Res<Time>,
    mut particles: Query<(&mut Particle, &mut Sprite, &mut Transform, &mut Visibility)>,
) {
    let dt = time.delta_secs();
    for (mut p, mut sprite, mut tf, mut vis) in &mut particles {
        if p.timer <= 0.0 {
            continue;
        }
        p.timer = (p.timer - dt).max(0.0);
        if p.timer <= 0.0 {
            *vis = Visibility::Hidden;
            continue;
        }
        p.vel.y -= 520.0 * dt;
        tf.translation.x += p.vel.x * dt;
        tf.translation.y += p.vel.y * dt;
        let k = p.timer / p.duration;
        sprite.custom_size = Some(Vec2::splat(p.base_size * (0.35 + 0.65 * k)));
        sprite.color = p.base_color.with_alpha(k);
    }
}

fn update_float_texts(
    time: Res<Time>,
    mut floats: Query<(
        &mut FloatText,
        &mut TextColor,
        &mut Transform,
        &mut Visibility,
    )>,
) {
    let dt = time.delta_secs();
    for (mut ft, mut color, mut tf, mut vis) in &mut floats {
        if ft.timer <= 0.0 {
            continue;
        }
        ft.timer = (ft.timer - dt).max(0.0);
        if ft.timer <= 0.0 {
            *vis = Visibility::Hidden;
            continue;
        }
        tf.translation.y += 95.0 * dt;
        let k = (ft.timer / ft.duration).clamp(0.0, 1.0);
        color.0 = ft.base_color.with_alpha(k);
    }
}

fn update_camera_shake(
    time: Res<Time>,
    mut shake: ResMut<CameraShake>,
    mut camera: Query<&mut Transform, With<Camera2d>>,
) {
    if shake.timer <= 0.0 {
        for mut tf in &mut camera {
            if tf.translation.x != 0.0 || tf.translation.y != 0.0 {
                tf.translation.x = 0.0;
                tf.translation.y = 0.0;
            }
        }
        return;
    }
    let dt = time.delta_secs();
    shake.timer = (shake.timer - dt).max(0.0);
    let k = if shake.duration > 0.0 {
        shake.timer / shake.duration
    } else {
        0.0
    };
    let amp = shake.intensity * k;
    let phase = (shake.duration - shake.timer) * 65.0;
    let ox = phase.sin() * amp;
    let oy = (phase * 1.37).cos() * amp;
    for mut tf in &mut camera {
        tf.translation.x = ox;
        tf.translation.y = oy;
    }
}

/// Đưa camera về tâm khi tạm dừng để không bị kẹt lệch nếu pause giữa lúc rung.
fn reset_camera_offset(mut camera: Query<&mut Transform, With<Camera2d>>) {
    for mut tf in &mut camera {
        tf.translation.x = 0.0;
        tf.translation.y = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pop_scale_starts_small_overshoots_and_settles() {
        assert!((pop_scale(0.0) - 0.78).abs() < 1e-4);
        assert!(pop_scale(0.45) > 1.05, "phải nảy quá 1.0 ở giữa tween");
        assert!((pop_scale(1.0) - 1.0).abs() < 1e-4);
    }

    #[test]
    fn ring_index_wraps_within_pool() {
        let mut cursor = 0usize;
        assert_eq!(next_ring_index(&mut cursor, 3), 0);
        assert_eq!(next_ring_index(&mut cursor, 3), 1);
        assert_eq!(next_ring_index(&mut cursor, 3), 2);
        assert_eq!(next_ring_index(&mut cursor, 3), 0);
    }
}
