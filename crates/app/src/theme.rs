//! Layout canvas ảo + palette + quy đổi toạ độ (DESIGN §3.6).
//!
//! Mọi kích thước ở đây là đơn vị thế giới (world units) trên canvas logic
//! `1080×1350`: camera `AutoMin` tự scale theo cửa sổ/DPI nên tầng app không
//! bao giờ tính lại theo pixel vật lý. Gốc toạ độ thế giới ở tâm canvas, `y`
//! tăng lên trên (chuẩn Bevy); bàn cờ trong core thì `y = 0` là hàng trên cùng.

use bevy::prelude::*;
use gridcalm_core::piece::{ColorId, Piece};

/// Canvas logic tối thiểu của `ScalingMode::AutoMin` (DESIGN §3.6).
pub const CANVAS_MIN_WIDTH: f32 = 1080.0;
pub const CANVAS_MIN_HEIGHT: f32 = 1350.0;

/// Kích thước một ô trên bàn (world units).
pub const TILE: f32 = 96.0;
/// Kích thước khối vẽ (nhỏ hơn TILE để lộ rãnh lưới).
pub const BLOCK: f32 = 88.0;
/// Tâm bàn cờ.
pub const BOARD_CENTER: Vec2 = Vec2::new(0.0, 110.0);
/// Góc trên-trái của bàn cờ trong toạ độ thế giới.
pub const BOARD_ORIGIN: Vec2 = Vec2::new(-384.0, 494.0);

/// Kích thước một ô mảnh trong tray (nhỏ hơn ô bàn).
pub const TRAY_TILE: f32 = 64.0;
/// Tâm 3 slot tray.
pub const TRAY_Y: f32 = -440.0;
pub const TRAY_SLOT_X: [f32; 3] = [-270.0, 0.0, 270.0];

pub const BG: Color = Color::srgb(0.086, 0.106, 0.153);
pub const PANEL: Color = Color::srgb(0.125, 0.153, 0.216);
pub const CELL_EMPTY: Color = Color::srgb(0.165, 0.196, 0.271);
pub const TEXT_MAIN: Color = Color::srgb(0.925, 0.937, 0.965);
pub const TEXT_DIM: Color = Color::srgb(0.62, 0.67, 0.78);
pub const ACCENT: Color = Color::srgb(0.98, 0.72, 0.25);
pub const OVERLAY: Color = Color::srgba(0.04, 0.055, 0.09, 0.72);

/// Màu khối theo `ColorId` — một palette mặc định duy nhất ở v1 (D-021).
pub fn block_color(id: ColorId) -> Color {
    match id {
        ColorId::Red => Color::srgb(0.93, 0.35, 0.38),
        ColorId::Orange => Color::srgb(0.95, 0.58, 0.22),
        ColorId::Yellow => Color::srgb(0.96, 0.80, 0.28),
        ColorId::Green => Color::srgb(0.32, 0.78, 0.45),
        ColorId::Cyan => Color::srgb(0.25, 0.78, 0.84),
        ColorId::Blue => Color::srgb(0.32, 0.52, 0.94),
        ColorId::Purple => Color::srgb(0.64, 0.42, 0.92),
    }
}

/// Làm sáng màu (dùng cho highlight hàng/cột sắp xoá ở ghost — DESIGN §3.8).
pub fn brighten(color: Color, amount: f32) -> Color {
    let s = color.to_srgba();
    Color::srgb(
        s.red + (1.0 - s.red) * amount,
        s.green + (1.0 - s.green) * amount,
        s.blue + (1.0 - s.blue) * amount,
    )
}

/// Pha màu về đỏ — tín hiệu "vị trí này không đặt được" cho mảnh đang cầm
/// khi ứng viên snap vào bàn nhưng va chạm khối đã có (§3.8).
pub fn invalid_tint(color: Color) -> Color {
    let s = color.to_srgba();
    let r = Color::srgb(0.95, 0.20, 0.20).to_srgba();
    let m = 0.55;
    Color::srgb(
        s.red + (r.red - s.red) * m,
        s.green + (r.green - s.green) * m,
        s.blue + (r.blue - s.blue) * m,
    )
}

/// Tâm thế giới của ô bàn `(x, y)` (core: `y = 0` ở hàng trên).
pub fn tile_center(x: u8, y: u8) -> Vec2 {
    BOARD_ORIGIN
        + Vec2::new(
            x as f32 * TILE + TILE * 0.5,
            -(y as f32 * TILE + TILE * 0.5),
        )
}

/// Toạ độ ô (float, có thể ngoài `[0, 8]`) của một điểm thế giới.
pub fn world_to_tile(world: Vec2) -> (f32, f32) {
    (
        (world.x - BOARD_ORIGIN.x) / TILE,
        (BOARD_ORIGIN.y - world.y) / TILE,
    )
}

/// Kích thước ô trong tray cho một mảnh `w × h`, thu nhỏ khi cần để mảnh
/// luôn vừa panel slot (300×200) và không tràn sang slot bên cạnh (cách
/// nhau 270): mảnh 5 ô (`I5H`/`I5V`) dùng ô nhỏ hơn 64 mặc định.
pub fn tray_tile_size(w: u8, h: u8) -> f32 {
    const TRAY_MAX_W: f32 = 256.0;
    const TRAY_MAX_H: f32 = 176.0;
    let w = w.max(1) as f32;
    let h = h.max(1) as f32;
    TRAY_TILE.min(TRAY_MAX_W / w).min(TRAY_MAX_H / h)
}

/// Tâm thế giới của một ô thuộc mảnh đang vẽ trong tray slot `slot`:
/// mảnh được căn giữa bbox tại tâm slot.
pub fn tray_cell_center(slot: usize, cell: (u8, u8), w: u8, h: u8) -> Vec2 {
    let cell_size = tray_tile_size(w, h);
    let center = Vec2::new(TRAY_SLOT_X[slot], TRAY_Y);
    center
        + Vec2::new(
            (cell.0 as f32 - (w as f32 - 1.0) * 0.5) * cell_size,
            ((h as f32 - 1.0) * 0.5 - cell.1 as f32) * cell_size,
        )
}

/// Hit-test tray khi nhấn chuột: slot nào chứa điểm (kèm dung sai nhỏ) và còn mảnh?
/// Trả về `(slot, anchor)` trong đó anchor là vị trí con trỏ theo đơn vị ô mảnh
/// tính từ góc trên-trái bbox — giữ nguyên ô đã bấm dưới con trỏ (DESIGN §3.7).
pub fn tray_hit(world: Vec2, slots: &[Option<Piece>; 3]) -> Option<(usize, (f32, f32))> {
    const PAD: f32 = 14.0;
    // Nhiều slot khớp (bbox mảnh rộng chồng vùng đệm của slot kề): chọn slot
    // click gần tâm nhất theo khoảng cách đã chuẩn hoá, không lấy slot đầu tiên.
    let mut best: Option<(usize, (f32, f32), f32)> = None;
    for (slot, piece) in slots.iter().enumerate() {
        let Some(piece) = piece else { continue };
        let shape = piece.shape();
        let cell_size = tray_tile_size(shape.w, shape.h);
        let center = Vec2::new(TRAY_SLOT_X[slot], TRAY_Y);
        let half_w = shape.w as f32 * cell_size * 0.5;
        let half_h = shape.h as f32 * cell_size * 0.5;
        let dx = (world.x - center.x).abs();
        let dy = (world.y - center.y).abs();
        if dx <= half_w + PAD && dy <= half_h + PAD {
            let dist = (dx / half_w).powi(2) + (dy / half_h).powi(2);
            if best.is_none_or(|(_, _, d)| dist < d) {
                let anchor = (
                    (world.x - (center.x - half_w)) / cell_size,
                    ((center.y + half_h) - world.y) / cell_size,
                );
                best = Some((slot, anchor, dist));
            }
        }
    }
    best.map(|(slot, anchor, _)| (slot, anchor))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_center_round_trips_with_world_to_tile() {
        for (x, y) in [(0u8, 0u8), (7, 0), (0, 7), (7, 7), (3, 5)] {
            assert_eq!(
                world_to_tile(tile_center(x, y)),
                (x as f32 + 0.5, y as f32 + 0.5)
            );
        }
    }

    #[test]
    fn tray_hit_finds_slot_and_anchor() {
        use gridcalm_core::shapes::PieceShape;
        let piece = Piece::new(PieceShape::I2H, ColorId::Red);
        let slots = [None, Some(piece), None];
        // Bấm chính giữa mảnh slot 1 (2 ô ngang): anchor = tâm bbox = (1.0, 0.5).
        let (slot, anchor) = tray_hit(Vec2::new(0.0, TRAY_Y), &slots).unwrap();
        assert_eq!(slot, 1);
        assert_eq!(anchor, (1.0, 0.5));
        // Ngoài mọi slot / slot trống → không bắt.
        assert!(tray_hit(Vec2::new(0.0, 0.0), &slots).is_none());
        let empty = [None, None, None];
        assert!(tray_hit(Vec2::new(0.0, TRAY_Y), &empty).is_none());
    }

    #[test]
    fn tray_tile_size_shrinks_for_five_cell_pieces() {
        // Mảnh nhỏ giữ nguyên 64; thanh 5 thu nhỏ để vừa slot và không tràn.
        assert_eq!(tray_tile_size(2, 1), TRAY_TILE);
        assert!(
            tray_tile_size(5, 1) * 5.0 < 270.0,
            "I5H không tràn sang slot kề"
        );
        assert!(
            tray_tile_size(1, 5) * 5.0 <= 200.0,
            "I5V vừa chiều cao panel 200"
        );
    }

    #[test]
    fn wide_tray_piece_stays_within_its_half_of_the_slot_gap() {
        // Điểm giữa hai slot 0 và 1 là x = -135: ô cuối của slot 0 và ô đầu
        // của slot 1 (đều là I5H) phải nằm đúng phía của mình.
        let last_of_slot0 = tray_cell_center(0, (4, 0), 5, 1);
        let first_of_slot1 = tray_cell_center(1, (0, 0), 5, 1);
        assert!(last_of_slot0.x < -135.0, "ô cuối slot 0 ở {last_of_slot0}");
        assert!(first_of_slot1.x > -135.0, "ô đầu slot 1 ở {first_of_slot1}");
    }
}
