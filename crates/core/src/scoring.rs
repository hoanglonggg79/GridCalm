//! Hằng số & hàm điểm/combo thuần (DESIGN §2.4). Số nguyên, không float.
//!
//! Phase 1 chỉ cần mức đủ cho `GameSession::place` trả `MoveOutcome` đúng
//! hợp đồng; bộ test điểm/combo đầy đủ thuộc Phase 3 theo roadmap.

/// Điểm cho mỗi ô của mảnh đặt xuống (không nhân combo).
pub const POINTS_PER_CELL: u32 = 1;

/// Số lượt đặt liên tiếp không xoá dòng làm đứt chuỗi combo.
pub const DRY_LIMIT: u32 = 3;

/// Điểm cơ bản theo số dòng xoá đồng thời `L`.
pub fn base_points(lines: u32) -> u32 {
    match lines {
        0 => 0,
        1 => 100,
        2 => 300,
        3 => 600,
        4 => 1000,
        l => 1500 + (l - 5) * 500,
    }
}

/// Hệ số combo theo phần tư: `mult = (4 + min(combo - 1, 8)) / 4` (combo 1 = x1.0, 9+ = x3.0).
/// Combo 0 (chưa có chuỗi) coi như x1.0.
pub fn multiplier_quarter(combo: u32) -> u32 {
    if combo == 0 {
        4
    } else {
        4 + (combo - 1).min(8)
    }
}

/// Điểm xoá dòng thực nhận: `base(L) * (4 + min(combo - 1, 8)) / 4`, làm tròn xuống.
/// `combo` ở đây là combo *sau khi* đã tăng cho lần xoá này.
pub fn clear_points(lines: u32, combo: u32) -> u32 {
    base_points(lines) * multiplier_quarter(combo) / 4
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_table() {
        assert_eq!(base_points(0), 0);
        assert_eq!(base_points(1), 100);
        assert_eq!(base_points(2), 300);
        assert_eq!(base_points(3), 600);
        assert_eq!(base_points(4), 1000);
        assert_eq!(base_points(5), 1500);
        assert_eq!(base_points(6), 2000);
    }

    #[test]
    fn multiplier_caps_at_3x() {
        assert_eq!(multiplier_quarter(0), 4);
        assert_eq!(multiplier_quarter(1), 4);
        assert_eq!(multiplier_quarter(2), 5);
        assert_eq!(multiplier_quarter(9), 12);
        assert_eq!(multiplier_quarter(100), 12);
    }

    #[test]
    fn clear_points_apply_multiplier() {
        assert_eq!(clear_points(1, 1), 100);
        assert_eq!(clear_points(1, 2), 125);
        assert_eq!(clear_points(2, 9), 900);
        assert_eq!(clear_points(0, 5), 0);
    }
}
