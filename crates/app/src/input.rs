//! `DragDropPlugin` — chuột + bàn phím → ý định đặt mảnh (DESIGN §3.7).
//!
//! Trạng thái cầm: `Idle → Held → (đặt | về Idle)`. Hai kiểu thao tác của §3.7
//! cùng tồn tại: kéo-thả (thả ở chỗ hợp lệ thì đặt, thả sai thì trả mảnh) và
//! click-to-pick (click không kéo → mảnh dính con trỏ tới click kế tiếp).
//! Plugin này không bao giờ ghi trực tiếp vào `GameSession` — chỉ phát
//! `PlaceIntent` khi [`crate::ghost::drop_candidate`] nói vị trí đặt được.

use crate::AppState;
use crate::audio::Cue;
use crate::core_bridge::{PlaceIntent, SessionRes};
use crate::ghost::drop_candidate;
use crate::persistence::SettingsRes;
use crate::theme;
use bevy::input::{ButtonState, mouse::MouseButtonInput};
use bevy::prelude::*;
use bevy::window::{WindowFocused, WindowMode};

/// Đang cầm mảnh nào, neo theo đơn vị ô (`anchor` = điểm cầm trong bbox mảnh).
#[derive(Clone, Debug)]
pub struct Held {
    pub touch: Option<u64>,
    pub slot: usize,
    pub anchor: (f32, f32),
    /// Vị trí con trỏ (thế giới) lúc nhấn — để phân biệt click thuần với kéo.
    pub press_pos: Vec2,
    pub moved: bool,
    /// Click-to-pick đã khoá (hoặc nhặt bằng phím 1/2/3): click kế tiếp đặt mảnh.
    pub click_locked: bool,
}

/// Mảnh đang cầm (`None` = `Idle`). Đọc bởi ghost/board/tray để đồng bộ hình.
#[derive(Resource, Clone, Debug, Default)]
pub struct HeldPiece(pub Option<Held>);

/// Vị trí con trỏ gần nhất theo toạ độ thế giới — nguồn chung cho ghost/input.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct CursorWorld(pub Option<Vec2>);

/// Ngưỡng kéo (world units ≈ pixel logic ở canvas tối thiểu) để tính là "đã kéo" (§3.7).
const DRAG_THRESHOLD: f32 = 6.0;

pub struct DragDropPlugin;

impl Plugin for DragDropPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HeldPiece>()
            .init_resource::<CursorWorld>()
            .add_systems(
                Update,
                (handle_input, handle_focus_lost)
                    .chain()
                    .in_set(crate::core_bridge::Turn::Input),
            )
            .add_systems(
                Update,
                handle_global_keys.in_set(crate::core_bridge::Turn::Input),
            );
    }
}

/// Cập nhật `CursorWorld` từ cửa sổ + camera (`viewport_to_world_2d` trả `Result` ở Bevy 0.20).
/// Dùng chung bởi `UiPlugin` cho hit-test nút Chơi ở Menu.
pub fn cursor_world(
    camera: Option<Single<(&Camera, &GlobalTransform)>>,
    window: Single<&Window>,
) -> Option<Vec2> {
    let (camera, transform) = *camera?;
    let pos = window.cursor_position()?;
    camera.viewport_to_world_2d(transform, pos).ok()
}

fn handle_input(
    transition: Res<crate::transition::Transition>,
    touches: Res<Touches>,
    keys: Res<ButtonInput<KeyCode>>,
    mut mouse: MessageReader<MouseButtonInput>,
    mut place_w: MessageWriter<PlaceIntent>,
    mut sound: MessageWriter<Cue>,
    state: Res<State<AppState>>,
    session: Res<SessionRes>,
    mut held: ResMut<HeldPiece>,
    mut cursor: ResMut<CursorWorld>,
    camera: Option<Single<(&Camera, &GlobalTransform)>>,
    window: Single<&Window>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    // Không để lần bấm nút ở menu/overlay lọt sang lượt chơi kế tiếp.
    if transition.active() || *state.get() != AppState::Playing {
        held.0 = None;
        cursor.0 = None;
        mouse.clear();
        return;
    }
    // Cảm ứng: theo đúng một ngón. Dùng cùng điểm đã nâng cho preview và thả.
    if let Some((cam, tf)) = camera.as_deref().copied() {
        let world_at = |pos| cam.viewport_to_world_2d(tf, pos).ok();
        if held.0.is_none() {
            for t in touches.iter_just_pressed() {
                let Some(pos) = world_at(t.start_position()) else {
                    continue;
                };
                if pause_hit(pos) {
                    next_state.set(AppState::Paused);
                    mouse.clear();
                    return;
                }
                if let Some((slot, anchor)) = theme::tray_hit(pos, session.0.tray().slots()) {
                    sound.write(Cue::Pick);
                    held.0 = Some(Held {
                        touch: Some(t.id()),
                        slot,
                        anchor,
                        press_pos: pos,
                        moved: true,
                        click_locked: false,
                    });
                    break;
                }
            }
        }
        if let Some(h) = &held.0
            && let Some(id) = h.touch
        {
            mouse.clear();
            let active = touches.get_pressed(id);
            cursor.0 = active
                .or_else(|| touches.get_released(id))
                .and_then(|t| world_at(t.position()))
                .map(|p| p + Vec2::Y * theme::TILE);
            if active.is_none() || keys.just_pressed(KeyCode::Escape) {
                if touches.just_released(id)
                    && !keys.just_pressed(KeyCode::Escape)
                    && let Some((x, y)) = cursor.0.and_then(|p| drop_candidate(&session.0, h, p))
                {
                    place_w.write(PlaceIntent { slot: h.slot, x, y });
                } else {
                    sound.write(Cue::Return);
                }
                held.0 = None;
            }
            return;
        }
    }
    cursor.0 = cursor_world(camera, window);
    let world = cursor.0;
    // Đọc hết message chuột vào buffer cục bộ: `read()` tiêu thụ message, nên
    // phải thu thập trước rồi dùng chung cho cả phần huỷ lẫn phần kéo-thả.
    let mouse_events: Vec<MouseButtonInput> = mouse.read().cloned().collect();

    // Đang kéo thì chuột đã di chuyển qua ngưỡng chưa? (§3.7 click-thuần vs kéo)
    if let (Some(h), Some(pos)) = (held.0.as_mut(), world) {
        if !h.click_locked && pos.distance(h.press_pos) > DRAG_THRESHOLD {
            h.moved = true;
        }
    }

    // Huỷ bằng Esc/chuột phải ưu tiên trước pause (§3.7 xung đột phím).
    let cancel = keys.just_pressed(KeyCode::Escape)
        || mouse_events
            .iter()
            .any(|m| m.button == MouseButton::Right && m.state == ButtonState::Pressed);
    if cancel {
        if held.0.is_some() {
            sound.write(Cue::Return);
            held.0 = None;
            return;
        }
        if keys.just_pressed(KeyCode::Escape) {
            next_state.set(AppState::Paused);
            return;
        }
    }

    // Pause bằng P khi đang Idle.
    if held.0.is_none() && keys.just_pressed(KeyCode::KeyP) {
        next_state.set(AppState::Paused);
        return;
    }

    // Nhặt mảnh bằng phím 1/2/3: anchor = tâm bbox (§3.7), coi như click-locked.
    if held.0.is_none() {
        if let Some(pos) = world {
            for (i, code) in [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3]
                .into_iter()
                .enumerate()
            {
                if keys.just_pressed(code) {
                    if let Some(piece) = session.0.tray().get(i) {
                        let s = piece.shape();
                        sound.write(Cue::Pick);
                        held.0 = Some(Held {
                            touch: None,
                            slot: i,
                            anchor: (s.w as f32 * 0.5, s.h as f32 * 0.5),
                            press_pos: pos,
                            moved: false,
                            click_locked: true,
                        });
                        break;
                    }
                }
            }
        }
    }

    for event in &mouse_events {
        let Some(pos) = world else {
            if event.button == MouseButton::Left
                && event.state == ButtonState::Released
                && held.0.take().is_some()
            {
                sound.write(Cue::Return);
            }
            continue;
        };
        match (event.button, event.state) {
            (MouseButton::Left, ButtonState::Pressed) => {
                if pause_hit(pos) {
                    if held.0.take().is_some() {
                        sound.write(Cue::Return);
                    }
                    next_state.set(AppState::Paused);
                    return;
                }
                if held.0.is_none() {
                    // Nhấn lên mảnh trong tray → cầm với anchor theo ô đã bấm.
                    if let Some((slot, anchor)) = theme::tray_hit(pos, session.0.tray().slots()) {
                        sound.write(Cue::Pick);
                        held.0 = Some(Held {
                            touch: None,
                            slot,
                            anchor,
                            press_pos: pos,
                            moved: false,
                            click_locked: false,
                        });
                    }
                }
            }
            (MouseButton::Left, ButtonState::Released) => {
                let Some(h) = held.0.clone() else { continue };
                let candidate = drop_candidate(&session.0, &h, pos);
                if h.click_locked {
                    // Click-to-pick: hợp lệ → đặt; không hợp lệ → vẫn cầm.
                    if let Some((x, y)) = candidate {
                        place_w.write(PlaceIntent { slot: h.slot, x, y });
                        held.0 = None;
                    }
                } else if !h.moved {
                    // Click thuần chưa kéo → khoá click-to-pick, mảnh dính con trỏ.
                    if let Some(h) = held.0.as_mut() {
                        h.click_locked = true;
                    }
                } else {
                    // Đang kéo: thả đúng chỗ đặt thì đặt, sai thì trả mảnh về tray.
                    if let Some((x, y)) = candidate {
                        place_w.write(PlaceIntent { slot: h.slot, x, y });
                    } else {
                        sound.write(Cue::Return);
                    }
                    held.0 = None;
                }
            }
            _ => {}
        }
    }
}

/// Mất focus cửa sổ (alt-tab) khi đang chơi → tự tạm dừng (DESIGN §3.13).
fn handle_focus_lost(
    transition: Res<crate::transition::Transition>,
    window: Single<&Window>,
    state: Res<State<AppState>>,
    mut sound: MessageWriter<Cue>,
    mut focus_msgs: MessageReader<WindowFocused>,
    mut held: ResMut<HeldPiece>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    if transition.active() {
        focus_msgs.clear();
        held.0 = None;
        return;
    }
    if !window.focused && *state.get() == AppState::Playing {
        next_state.set(AppState::Paused);
    }
    for msg in focus_msgs.read() {
        if !msg.focused && *state.get() == AppState::Playing {
            if held.0.take().is_some() {
                sound.write(Cue::Return);
            }
            next_state.set(AppState::Paused);
        }
    }
}

pub(crate) fn pause_hit(pos: Vec2) -> bool {
    (pos - theme::PAUSE_POS).abs().max_element() <= 44.
}

/// Phím toàn cục: `F11` fullscreen (§3.6).
fn handle_global_keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut window: Single<&mut Window>,
    mut settings: ResMut<SettingsRes>,
) {
    if keys.just_pressed(KeyCode::F11) {
        let was_windowed = window.mode == WindowMode::Windowed;
        // Lưu kích thước cửa sổ *trước* khi chuyển sang fullscreen; khi thoát
        // fullscreen về windowed, `window.width()`/`height()` cùng frame vẫn
        // đang là độ phân giải màn hình fullscreen nên không được ghi đè.
        if was_windowed && window.width() > 0.0 && window.height() > 0.0 {
            settings.0.window_width = window.width();
            settings.0.window_height = window.height();
        }
        window.mode = if was_windowed {
            WindowMode::BorderlessFullscreen(bevy::window::MonitorSelection::Current)
        } else {
            WindowMode::Windowed
        };
        // Lưu trạng thái fullscreen ngay (sự kiện hiếm, không cần debounce).
        settings.0.fullscreen = window.mode != WindowMode::Windowed;
        let _ = crate::persistence::save_settings(&crate::persistence::data_dir(), &settings.0);
    }
}
