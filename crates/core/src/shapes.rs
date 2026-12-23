//! Catalog hình khối v1 (SSOT theo DESIGN.md §2.1).
//!
//! Mỗi *hướng* của mỗi nhóm hình là một [`PieceShape`] riêng trong
//! [`CATALOG`] (15 nhóm ý tưởng, 37 hướng thực tế). Mảnh không xoay/lật
//! trong gameplay — hướng được chọn sẵn lúc sinh mảnh (spawner, Phase 3).

/// Định danh từng hướng hình. Thứ tự khai báo không có ý nghĩa gameplay.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum ShapeId {
    I1,
    I2H,
    I2V,
    I3H,
    I3V,
    Corner3R0,
    Corner3R1,
    Corner3R2,
    Corner3R3,
    I4H,
    I4V,
    O4,
    L4R0,
    L4R1,
    L4R2,
    L4R3,
    J4R0,
    J4R1,
    J4R2,
    J4R3,
    T4R0,
    T4R1,
    T4R2,
    T4R3,
    S4R0,
    S4R1,
    Z4R0,
    Z4R1,
    I5H,
    I5V,
    Corner5R0,
    Corner5R1,
    Corner5R2,
    Corner5R3,
    Rect6H,
    Rect6V,
    O9,
}

/// Hình dạng một mảnh: bounding box + danh sách ô + bitmask theo hàng.
///
/// `rows[ry]` có bit `rx` bật nếu ô `(rx, ry)` thuộc mảnh. Đây là cách
/// kiểm tra va chạm theo từng hàng, tránh bẫy tràn hàng của `u64` (DESIGN §3.3).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PieceShape {
    pub id: ShapeId,
    pub w: u8,
    pub h: u8,
    pub cell_count: u8,
    /// Ô tương đối so với góc trên-trái của bounding box; chỉ `cell_count` ô đầu có nghĩa.
    pub cells: [(u8, u8); 9],
    pub rows: [u8; 5],
}

const fn make_shape<const N: usize>(id: ShapeId, cells: [(u8, u8); N]) -> PieceShape {
    let mut shape = PieceShape {
        id,
        w: 0,
        h: 0,
        cell_count: N as u8,
        cells: [(0, 0); 9],
        rows: [0; 5],
    };
    let mut i = 0;
    while i < N {
        let (x, y) = cells[i];
        shape.cells[i] = (x, y);
        shape.rows[y as usize] |= 1 << x;
        if x + 1 > shape.w {
            shape.w = x + 1;
        }
        if y + 1 > shape.h {
            shape.h = y + 1;
        }
        i += 1;
    }
    shape
}

impl PieceShape {
    pub const I1: Self = make_shape(ShapeId::I1, [(0, 0)]);

    pub const I2H: Self = make_shape(ShapeId::I2H, [(0, 0), (1, 0)]);
    pub const I2V: Self = make_shape(ShapeId::I2V, [(0, 0), (0, 1)]);

    pub const I3H: Self = make_shape(ShapeId::I3H, [(0, 0), (1, 0), (2, 0)]);
    pub const I3V: Self = make_shape(ShapeId::I3V, [(0, 0), (0, 1), (0, 2)]);

    // Corner3: ô 2x2 thiếu 1 ô, lần lượt thiếu góc dưới-phải, dưới-trái, trên-trái, trên-phải.
    pub const CORNER3_R0: Self = make_shape(ShapeId::Corner3R0, [(0, 0), (1, 0), (0, 1)]);
    pub const CORNER3_R1: Self = make_shape(ShapeId::Corner3R1, [(0, 0), (1, 0), (1, 1)]);
    pub const CORNER3_R2: Self = make_shape(ShapeId::Corner3R2, [(1, 0), (0, 1), (1, 1)]);
    pub const CORNER3_R3: Self = make_shape(ShapeId::Corner3R3, [(0, 0), (0, 1), (1, 1)]);

    pub const I4H: Self = make_shape(ShapeId::I4H, [(0, 0), (1, 0), (2, 0), (3, 0)]);
    pub const I4V: Self = make_shape(ShapeId::I4V, [(0, 0), (0, 1), (0, 2), (0, 3)]);

    pub const O4: Self = make_shape(ShapeId::O4, [(0, 0), (1, 0), (0, 1), (1, 1)]);

    // L4: thanh 3 + chân ở đầu trái; xoay 90° mỗi lần (theo chiều kim đồng hồ).
    pub const L4_R0: Self = make_shape(ShapeId::L4R0, [(0, 0), (1, 0), (2, 0), (0, 1)]);
    pub const L4_R1: Self = make_shape(ShapeId::L4R1, [(0, 0), (1, 0), (1, 1), (1, 2)]);
    pub const L4_R2: Self = make_shape(ShapeId::L4R2, [(2, 0), (0, 1), (1, 1), (2, 1)]);
    pub const L4_R3: Self = make_shape(ShapeId::L4R3, [(0, 0), (0, 1), (0, 2), (1, 2)]);

    // J4: gương của L4 (chân ở đầu phải).
    pub const J4_R0: Self = make_shape(ShapeId::J4R0, [(0, 0), (1, 0), (2, 0), (2, 1)]);
    pub const J4_R1: Self = make_shape(ShapeId::J4R1, [(0, 2), (1, 0), (1, 1), (1, 2)]);
    pub const J4_R2: Self = make_shape(ShapeId::J4R2, [(0, 0), (0, 1), (1, 1), (2, 1)]);
    pub const J4_R3: Self = make_shape(ShapeId::J4R3, [(0, 0), (1, 0), (0, 1), (0, 2)]);

    // T4: thanh 3 + tâm; R0/R1/R2/R3 lần lượt có núm xuống/trái/lên/phải.
    pub const T4_R0: Self = make_shape(ShapeId::T4R0, [(0, 0), (1, 0), (2, 0), (1, 1)]);
    pub const T4_R1: Self = make_shape(ShapeId::T4R1, [(1, 0), (0, 1), (1, 1), (1, 2)]);
    pub const T4_R2: Self = make_shape(ShapeId::T4R2, [(1, 0), (0, 1), (1, 1), (2, 1)]);
    pub const T4_R3: Self = make_shape(ShapeId::T4R3, [(0, 0), (0, 1), (1, 1), (0, 2)]);

    pub const S4_R0: Self = make_shape(ShapeId::S4R0, [(1, 0), (2, 0), (0, 1), (1, 1)]);
    pub const S4_R1: Self = make_shape(ShapeId::S4R1, [(0, 0), (0, 1), (1, 1), (1, 2)]);

    pub const Z4_R0: Self = make_shape(ShapeId::Z4R0, [(0, 0), (1, 0), (1, 1), (2, 1)]);
    pub const Z4_R1: Self = make_shape(ShapeId::Z4R1, [(1, 0), (0, 1), (1, 1), (0, 2)]);

    pub const I5H: Self = make_shape(ShapeId::I5H, [(0, 0), (1, 0), (2, 0), (3, 0), (4, 0)]);
    pub const I5V: Self = make_shape(ShapeId::I5V, [(0, 0), (0, 1), (0, 2), (0, 3), (0, 4)]);

    // Corner5: chữ L lớn 3x3 (3 ô mỗi cạnh).
    pub const CORNER5_R0: Self =
        make_shape(ShapeId::Corner5R0, [(0, 0), (0, 1), (0, 2), (1, 2), (2, 2)]);
    pub const CORNER5_R1: Self =
        make_shape(ShapeId::Corner5R1, [(0, 0), (1, 0), (2, 0), (0, 1), (0, 2)]);
    pub const CORNER5_R2: Self =
        make_shape(ShapeId::Corner5R2, [(0, 0), (1, 0), (2, 0), (2, 1), (2, 2)]);
    pub const CORNER5_R3: Self =
        make_shape(ShapeId::Corner5R3, [(2, 0), (2, 1), (0, 2), (1, 2), (2, 2)]);

    pub const RECT6H: Self = make_shape(
        ShapeId::Rect6H,
        [(0, 0), (1, 0), (2, 0), (0, 1), (1, 1), (2, 1)],
    );
    pub const RECT6V: Self = make_shape(
        ShapeId::Rect6V,
        [(0, 0), (1, 0), (0, 1), (1, 1), (0, 2), (1, 2)],
    );

    pub const O9: Self = make_shape(
        ShapeId::O9,
        [
            (0, 0),
            (1, 0),
            (2, 0),
            (0, 1),
            (1, 1),
            (2, 1),
            (0, 2),
            (1, 2),
            (2, 2),
        ],
    );

    /// Các ô tương đối của mảnh (chỉ `cell_count` ô đầu).
    pub fn cells(&self) -> &[(u8, u8)] {
        &self.cells[..self.cell_count as usize]
    }

    /// `(x, y)` có nằm trọn trong bàn 8x8 không.
    pub fn in_bounds(&self, x: u32, y: u32) -> bool {
        self.w <= 8 && self.h <= 8 && x <= 8u32 - self.w as u32 && y <= 8u32 - self.h as u32
    }

    /// Bitmask các ô mảnh chiếm khi đặt góc trên-trái tại `(x, y)`.
    /// Trả `0` nếu đặt ra ngoài bàn.
    pub fn mask_at(&self, x: u32, y: u32) -> u64 {
        if !self.in_bounds(x, y) {
            return 0;
        }
        let mut mask = 0u64;
        for &(cx, cy) in self.cells() {
            mask |= 1u64 << ((y + cy as u32) * 8 + (x + cx as u32));
        }
        mask
    }

    /// Kiểm tra đặt được: trong bàn + không trùng ô đã có (DESIGN §3.3).
    pub fn can_place(&self, occupied: u64, x: u32, y: u32) -> bool {
        if !self.in_bounds(x, y) {
            return false;
        }
        // Chặn biên trước rồi mới kiểm từng hàng: tránh bit dịch tràn sang hàng kế.
        (0..self.h as usize).all(|ry| {
            let row_mask = (self.rows[ry] as u64) << (x + (y + ry as u32) * 8);
            row_mask & occupied == 0
        })
    }
}

/// Toàn bộ 37 hướng hình khối của v1.
pub const CATALOG: [PieceShape; 37] = [
    PieceShape::I1,
    PieceShape::I2H,
    PieceShape::I2V,
    PieceShape::I3H,
    PieceShape::I3V,
    PieceShape::CORNER3_R0,
    PieceShape::CORNER3_R1,
    PieceShape::CORNER3_R2,
    PieceShape::CORNER3_R3,
    PieceShape::I4H,
    PieceShape::I4V,
    PieceShape::O4,
    PieceShape::L4_R0,
    PieceShape::L4_R1,
    PieceShape::L4_R2,
    PieceShape::L4_R3,
    PieceShape::J4_R0,
    PieceShape::J4_R1,
    PieceShape::J4_R2,
    PieceShape::J4_R3,
    PieceShape::T4_R0,
    PieceShape::T4_R1,
    PieceShape::T4_R2,
    PieceShape::T4_R3,
    PieceShape::S4_R0,
    PieceShape::S4_R1,
    PieceShape::Z4_R0,
    PieceShape::Z4_R1,
    PieceShape::I5H,
    PieceShape::I5V,
    PieceShape::CORNER5_R0,
    PieceShape::CORNER5_R1,
    PieceShape::CORNER5_R2,
    PieceShape::CORNER5_R3,
    PieceShape::RECT6H,
    PieceShape::RECT6V,
    PieceShape::O9,
];

#[cfg(test)]
mod tests {
    use super::*;

    fn cell_set(shape: &PieceShape) -> Vec<(u8, u8)> {
        let mut v: Vec<(u8, u8)> = shape.cells().to_vec();
        v.sort_unstable();
        v.dedup();
        v
    }

    #[test]
    fn catalog_has_37_unique_ids() {
        assert_eq!(CATALOG.len(), 37);
        for (i, a) in CATALOG.iter().enumerate() {
            for b in CATALOG.iter().skip(i + 1) {
                assert_ne!(a.id, b.id);
            }
        }
    }

    #[test]
    fn catalog_shapes_are_well_formed() {
        for shape in &CATALOG {
            assert!((1..=9).contains(&shape.cell_count), "{:?}", shape.id);
            assert!(shape.w <= 5 && shape.h <= 5, "{:?}", shape.id);
            // Không trùng ô, mọi ô nằm trong bounding box đã khai báo.
            assert_eq!(
                cell_set(shape).len(),
                shape.cell_count as usize,
                "{:?}",
                shape.id
            );
            assert_eq!(
                shape.w,
                shape.cells().iter().map(|c| c.0).max().unwrap() + 1
            );
            assert_eq!(
                shape.h,
                shape.cells().iter().map(|c| c.1).max().unwrap() + 1
            );
            // rows[] phải khớp đúng danh sách ô.
            for ry in 0..shape.h as usize {
                let mut expect = 0u8;
                for &(cx, cy) in shape.cells() {
                    if cy as usize == ry {
                        expect |= 1 << cx;
                    }
                }
                assert_eq!(shape.rows[ry], expect, "{:?} hàng {}", shape.id, ry);
            }
            for ry in shape.h as usize..5 {
                assert_eq!(shape.rows[ry], 0, "{:?} hàng thừa {}", shape.id, ry);
            }
        }
    }

    #[test]
    fn can_place_empty_board_and_edges() {
        assert!(PieceShape::I1.can_place(0, 7, 7));
        assert!(
            PieceShape::I5H.can_place(0, 3, 0),
            "thanh 5 ngang sát biên phải"
        );
        assert!(!PieceShape::I5H.can_place(0, 4, 0));
        assert!(
            PieceShape::I5V.can_place(0, 0, 3),
            "thanh 5 dọc sát biên dưới"
        );
        assert!(!PieceShape::I5V.can_place(0, 0, 4));
        assert!(PieceShape::O9.can_place(0, 5, 5));
        assert!(!PieceShape::O9.can_place(0, 6, 0));
    }

    #[test]
    fn can_place_detects_collision() {
        let occ = 1u64 << (8 + 1); // ô (1,1)
        assert!(!PieceShape::I1.can_place(occ, 1, 1));
        assert!(
            !PieceShape::O4.can_place(occ, 0, 0),
            "O4 tại (0,0) phủ (1,1)"
        );
        assert!(PieceShape::O4.can_place(occ, 2, 2));
    }

    #[test]
    fn wrap_around_regression() {
        // Ô cột 7 hàng 0 không được đụng cột 0 hàng 1 (bẫy dịch bit ngang, DESIGN §3.3).
        let occ = 1u64 << 7; // (7, 0)
        assert!(PieceShape::I1.can_place(occ, 0, 1));
        assert!(!PieceShape::I2H.can_place(occ, 6, 0));
        assert_eq!(PieceShape::I2H.mask_at(0, 1), 0b11 << 8);
        assert_eq!(PieceShape::I2H.mask_at(0, 1) & occ, 0);
    }

    #[test]
    fn mask_at_out_of_bounds_is_zero() {
        assert_eq!(PieceShape::I5H.mask_at(4, 0), 0);
        assert_eq!(PieceShape::O9.mask_at(0, 6), 0);
    }

    #[test]
    fn catalog_contains_expected_extremes() {
        let by_cells = |n: u8| CATALOG.iter().filter(|s| s.cell_count == n).count();
        assert_eq!(by_cells(1), 1);
        assert_eq!(by_cells(9), 1);
        assert_eq!(CATALOG.iter().filter(|s| s.id == ShapeId::O9).count(), 1);
        assert_eq!(CATALOG.iter().filter(|s| s.id == ShapeId::I1).count(), 1);
    }
}
