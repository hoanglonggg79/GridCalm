//! Bàn cờ 8x8: bitboard `u64` + mảng màu song song (DESIGN §3.3).
//!
//! Bất biến: `colors[i] != 0` khi và chỉ khi bit `i` của `occupied` bật.
//! Bit `i = y * 8 + x`, `y = 0` là hàng trên cùng.

use crate::piece::ColorId;
use crate::shapes::PieceShape;

pub const WIDTH: usize = 8;
pub const HEIGHT: usize = 8;
pub const CELLS: usize = WIDTH * HEIGHT;

/// Tập hàng/cột đầy cần xoá, tính trên **cùng một** trạng thái bàn cờ.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ClearSet {
    /// Bit `y` bật nếu hàng `y` đầy.
    pub rows: u8,
    /// Bit `x` bật nếu cột `x` đầy.
    pub cols: u8,
}

impl ClearSet {
    pub const fn new(rows: u8, cols: u8) -> Self {
        Self { rows, cols }
    }

    pub fn row_count(&self) -> u32 {
        self.rows.count_ones()
    }

    pub fn col_count(&self) -> u32 {
        self.cols.count_ones()
    }

    /// Tổng số dòng tính điểm `L = r + c` (DESIGN §2.2).
    pub fn line_count(&self) -> u32 {
        self.row_count() + self.col_count()
    }

    pub fn is_empty(&self) -> bool {
        self.rows == 0 && self.cols == 0
    }

    /// Hợp bitmask của mọi hàng + cột cần xoá; ô giao nhau chỉ tính một lần.
    pub fn mask(&self) -> u64 {
        let mut mask = 0u64;
        for y in 0..HEIGHT {
            if self.rows & (1 << y) != 0 {
                mask |= 0xFFu64 << (y * 8);
            }
        }
        for x in 0..WIDTH {
            if self.cols & (1 << x) != 0 {
                for y in 0..HEIGHT {
                    mask |= 1u64 << (y * 8 + x);
                }
            }
        }
        mask
    }

    /// Số ô bị xoá = `8r + 8c - r*c`.
    pub fn cleared_cells(&self) -> u32 {
        self.mask().count_ones()
    }
}

/// Bàn cờ 8x8 gồm bitboard chiếm chỗ và màu từng ô (`0` = trống).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Grid {
    occupied: u64,
    colors: [u8; CELLS],
}

impl Default for Grid {
    fn default() -> Self {
        Self::new()
    }
}

impl Grid {
    pub const fn new() -> Self {
        Self {
            occupied: 0,
            colors: [0; CELLS],
        }
    }

    pub fn occupied(&self) -> u64 {
        self.occupied
    }

    pub fn colors(&self) -> &[u8; CELLS] {
        &self.colors
    }

    pub fn color_at(&self, x: u8, y: u8) -> u8 {
        if x as usize >= WIDTH || y as usize >= HEIGHT {
            return 0;
        }
        self.colors[(y as usize) * WIDTH + x as usize]
    }

    pub fn is_occupied(&self, x: u8, y: u8) -> bool {
        if x as usize >= WIDTH || y as usize >= HEIGHT {
            return false;
        }
        self.occupied & (1u64 << ((y as usize) * WIDTH + x as usize)) != 0
    }

    pub fn occupied_count(&self) -> u32 {
        self.occupied.count_ones()
    }

    /// Quét hàng + cột đầy trên một bitboard cho trước (không sửa bàn).
    pub fn lines_to_clear_for(occupied: u64) -> ClearSet {
        let mut set = ClearSet::default();
        for y in 0..HEIGHT {
            let row_mask = 0xFFu64 << (y * 8);
            if occupied & row_mask == row_mask {
                set.rows |= 1 << y;
            }
        }
        for x in 0..WIDTH {
            let mut col_mask = 0u64;
            for y in 0..HEIGHT {
                col_mask |= 1u64 << (y * 8 + x);
            }
            if occupied & col_mask == col_mask {
                set.cols |= 1 << x;
            }
        }
        set
    }

    pub fn lines_to_clear(&self) -> ClearSet {
        Self::lines_to_clear_for(self.occupied)
    }

    /// Ghi/xoá một ô, giữ bất biến màu<->bit. Dùng cho test dựng bàn cờ.
    #[cfg(test)]
    pub(crate) fn set_cell(&mut self, x: u8, y: u8, color: u8) {
        debug_assert!(x < 8 && y < 8);
        let i = (y as usize) * WIDTH + x as usize;
        self.colors[i] = color;
        if color == 0 {
            self.occupied &= !(1u64 << i);
        } else {
            self.occupied |= 1u64 << i;
        }
        self.debug_assert_invariant();
    }

    /// Xoá mọi ô thuộc `mask` (cả bit lẫn màu).
    pub fn clear_mask(&mut self, mask: u64) {
        self.occupied &= !mask;
        for (i, color) in self.colors.iter_mut().enumerate() {
            if mask & (1u64 << i) != 0 {
                *color = 0;
            }
        }
        self.debug_assert_invariant();
    }

    /// Đặt mảnh rồi xoá dòng đồng thời (DESIGN §2.2) — bất biến, không viết lại tuỳ tiện.
    ///
    /// Trả `None` (không thay đổi gì) nếu không đặt được. Ngược lại trả tập
    /// hàng/cột đã xoá, tính trên trạng thái bàn *sau khi đặt và trước khi xoá*.
    pub fn place_and_clear(
        &mut self,
        shape: &PieceShape,
        color: ColorId,
        x: u32,
        y: u32,
    ) -> Option<ClearSet> {
        if !shape.can_place(self.occupied, x, y) {
            return None;
        }
        for &(cx, cy) in shape.cells() {
            let gx = x + cx as u32;
            let gy = y + cy as u32;
            let i = (gy as usize) * WIDTH + gx as usize;
            self.colors[i] = color.as_u8();
            self.occupied |= 1u64 << i;
        }
        self.debug_assert_invariant();

        let lines = self.lines_to_clear();
        self.clear_mask(lines.mask());
        Some(lines)
    }

    fn debug_assert_invariant(&self) {
        debug_assert!(
            (0..CELLS).all(|i| (self.colors[i] != 0) == (self.occupied & (1u64 << i) != 0)),
            "bất biến colors[i] != 0 <=> bit i bật bị phá vỡ"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::piece::ColorId;
    use crate::shapes::PieceShape;

    fn assert_invariant(grid: &Grid) {
        for i in 0..CELLS {
            assert_eq!(
                grid.colors[i] != 0,
                grid.occupied & (1u64 << i) != 0,
                "ô {}",
                i
            );
        }
    }

    fn grid_with(cells: &[(u8, u8)]) -> Grid {
        let mut g = Grid::new();
        for &(x, y) in cells {
            g.set_cell(x, y, 1);
        }
        g
    }

    #[test]
    fn lines_single_row_and_column() {
        let row: Vec<(u8, u8)> = (0..8).map(|x| (x, 3)).collect();
        let set = grid_with(&row).lines_to_clear();
        assert_eq!(set, ClearSet::new(1 << 3, 0));
        assert_eq!(set.line_count(), 1);
        assert_eq!(set.cleared_cells(), 8);

        let col: Vec<(u8, u8)> = (0..8).map(|y| (5, y)).collect();
        let set = grid_with(&col).lines_to_clear();
        assert_eq!(set, ClearSet::new(0, 1 << 5));
        assert_eq!(set.cleared_cells(), 8);
    }

    #[test]
    fn lines_row_and_column_intersecting() {
        let mut cells: Vec<(u8, u8)> = (0..8).map(|x| (x, 2)).collect();
        cells.extend((0..8).map(|y| (4, y)));
        let set = grid_with(&cells).lines_to_clear();
        assert_eq!(set, ClearSet::new(1 << 2, 1 << 4));
        assert_eq!(set.line_count(), 2);
        assert_eq!(set.cleared_cells(), 15, "8 + 8 - 1");
    }

    #[test]
    fn lines_multiple_rows_and_cols_and_full_board() {
        let mut cells = Vec::new();
        for x in 0..8 {
            cells.push((x, 0));
            cells.push((x, 7));
        }
        for y in 0..8 {
            cells.push((0, y));
            cells.push((7, y));
        }
        let set = grid_with(&cells).lines_to_clear();
        assert_eq!(set.row_count(), 2);
        assert_eq!(set.col_count(), 2);
        assert_eq!(set.cleared_cells(), 8 * 2 + 8 * 2 - 4);

        let full = Grid::lines_to_clear_for(u64::MAX);
        assert_eq!(full, ClearSet::new(0xFF, 0xFF));
        assert_eq!(full.line_count(), 16);
        assert_eq!(full.cleared_cells(), 64);
    }

    #[test]
    fn place_and_clear_simultaneous_row_and_column() {
        // Hồi quy bắt buộc DESIGN §2.2: hàng 3 thiếu (5,3), cột 5 thiếu (5,3);
        // đặt I1 vào đó phải xoá đồng thời 1 hàng + 1 cột = 15 ô, L = 2.
        let mut cells: Vec<(u8, u8)> = (0..8).filter(|&x| x != 5).map(|x| (x, 3)).collect();
        cells.extend((0..8).filter(|&y| y != 3).map(|y| (5, y)));
        let mut grid = grid_with(&cells);

        let lines = grid
            .place_and_clear(&PieceShape::I1, ColorId::Red, 5, 3)
            .expect("phải đặt được");
        assert_eq!(lines, ClearSet::new(1 << 3, 1 << 5));
        assert_eq!(lines.line_count(), 2);
        assert_eq!(grid.occupied(), 0, "15 ô bị xoá, bàn trống");
        assert!(grid.lines_to_clear().is_empty());
        assert_invariant(&grid);
    }

    #[test]
    fn place_and_clear_rejected_keeps_board() {
        let mut grid = grid_with(&[(0, 0)]);
        let before = grid;
        assert_eq!(
            grid.place_and_clear(&PieceShape::I1, ColorId::Red, 0, 0),
            None
        );
        assert_eq!(
            grid.place_and_clear(&PieceShape::I5H, ColorId::Red, 4, 0),
            None
        );
        assert_eq!(grid, before);
    }

    #[test]
    fn place_without_clear_keeps_piece_and_color() {
        let mut grid = Grid::new();
        let lines = grid
            .place_and_clear(&PieceShape::O4, ColorId::Blue, 2, 2)
            .unwrap();
        assert!(lines.is_empty());
        assert_eq!(grid.occupied_count(), 4);
        assert_eq!(grid.color_at(3, 3), ColorId::Blue.as_u8());
        assert_eq!(grid.color_at(0, 0), 0);
        assert_invariant(&grid);
    }

    #[test]
    fn after_clear_no_full_line_remains() {
        // Điền 2 hàng đầy + đặt thêm mảnh chạm hàng dưới: sau xoá không còn dòng đầy.
        let mut cells: Vec<(u8, u8)> = (0..8).map(|x| (x, 0)).collect();
        cells.extend((0..8).filter(|&x| x != 0).map(|x| (x, 1)));
        let mut grid = grid_with(&cells);
        let lines = grid
            .place_and_clear(&PieceShape::I1, ColorId::Green, 0, 1)
            .unwrap();
        assert_eq!(lines.row_count(), 2);
        assert!(grid.lines_to_clear().is_empty());
        assert_invariant(&grid);
    }
}
