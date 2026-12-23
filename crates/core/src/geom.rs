//! Chuyển vị trí con trỏ (theo đơn vị ô, float) thành ô gốc ứng viên để thả
//! mảnh — hàm thuần dùng chung cho ghost và lúc thả (DESIGN §3.7).

/// Dung sai lố mép bàn (theo ô). Mặc định 0.4, chỉnh khi playtest.
pub const SNAP_TOL: f32 = 0.4;

/// Tính ô gốc trên-trái `(ix, iy)` cho mảnh `w × h` khi con trỏ ở `cursor_tile`
/// và điểm cầm `anchor` (đều theo đơn vị ô, toạ độ float).
///
/// `None` nếu vị trí ứng viên cách vị trí lý tưởng quá `0.5 + SNAP_TOL` sau
/// khi làm tròn + clamp. Va chạm với khối đã có *không* xử lý ở đây — đó là
/// việc của `crate::shapes::PieceShape::can_place`.
pub fn resolve_drop_origin(
    cursor_tile: (f32, f32),
    anchor: (f32, f32),
    w: u8,
    h: u8,
) -> Option<(u32, u32)> {
    if w == 0 || h == 0 || w > 8 || h > 8 {
        return None;
    }
    let origin_x = cursor_tile.0 - anchor.0;
    let origin_y = cursor_tile.1 - anchor.1;
    let max_x = 8i32 - w as i32;
    let max_y = 8i32 - h as i32;
    let ix = origin_x.round() as i32;
    let iy = origin_y.round() as i32;
    let ix = ix.clamp(0, max_x);
    let iy = iy.clamp(0, max_y);
    if (ix as f32 - origin_x).abs() > 0.5 + SNAP_TOL
        || (iy as f32 - origin_y).abs() > 0.5 + SNAP_TOL
    {
        return None;
    }
    Some((ix as u32, iy as u32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inside_board_snaps_to_nearest() {
        assert_eq!(
            resolve_drop_origin((2.2, 3.7), (0.0, 0.0), 2, 2),
            Some((2, 4))
        );
        assert_eq!(
            resolve_drop_origin((2.2, 3.4), (0.0, 0.0), 2, 2),
            Some((2, 3))
        );
    }

    #[test]
    fn anchor_offset_is_respected() {
        // Cầm mảnh ở ô tương đối (1, 0): ô đã bấm nằm nguyên dưới con trỏ.
        assert_eq!(
            resolve_drop_origin((3.0, 1.0), (1.0, 0.0), 3, 2),
            Some((2, 1))
        );
        // Anchor tâm bbox của mảnh 3x2 bằng phím 1/2/3: ((3-1)/2, (2-1)/2) = (1, 0.5).
        assert_eq!(
            resolve_drop_origin((4.0, 4.0), (1.0, 0.5), 3, 2),
            Some((3, 4))
        );
    }

    #[test]
    fn clamps_at_edges_within_tolerance() {
        // Lố mép trong dung sai: vẫn ăn vào ô sát biên.
        assert_eq!(
            resolve_drop_origin((-0.4, 0.2), (0.0, 0.0), 1, 1),
            Some((0, 0))
        );
        assert_eq!(
            resolve_drop_origin((7.6, 7.8), (0.0, 0.0), 1, 1),
            Some((7, 7))
        );
        // Thanh 5 đặt sát biên phải: origin 3.3 -> 3
        assert_eq!(
            resolve_drop_origin((3.3, 0.0), (0.0, 0.0), 5, 1),
            Some((3, 0))
        );
    }

    #[test]
    fn beyond_tolerance_is_rejected() {
        assert_eq!(resolve_drop_origin((-1.2, 0.0), (0.0, 0.0), 1, 1), None);
        assert_eq!(resolve_drop_origin((9.0, 0.0), (0.0, 0.0), 1, 1), None);
        assert_eq!(resolve_drop_origin((4.0, -1.5), (0.0, 0.0), 2, 2), None);
    }

    #[test]
    fn half_cell_rounding() {
        assert_eq!(
            resolve_drop_origin((2.5, 0.0), (0.0, 0.0), 1, 1),
            Some((3, 0))
        );
        assert_eq!(
            resolve_drop_origin((-0.5, 0.0), (0.0, 0.0), 1, 1),
            Some((0, 0))
        );
    }

    #[test]
    fn invalid_piece_size() {
        assert_eq!(resolve_drop_origin((0.0, 0.0), (0.0, 0.0), 0, 1), None);
        assert_eq!(resolve_drop_origin((0.0, 0.0), (0.0, 0.0), 9, 1), None);
    }
}
