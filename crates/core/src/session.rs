//! `GameSession` — nguồn sự thật duy nhất khi đang chơi (DESIGN §3.4).
//!
//! Luồng một nước đi (DESIGN §2.3): đặt -> xoá dòng -> tính điểm/combo ->
//! refill nếu tray rỗng -> **sau đó** mới kiểm tra Game Over.
//! V1 chỉ Classic, không Undo/Hold (D-017, D-018).

use crate::grid::{ClearSet, Grid};
use crate::piece::{ColorId, Tray};
use crate::scoring;
use crate::spawner::Spawner;

const BOARD: u32 = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MoveError {
    SlotEmpty,
    OutOfBounds,
    Collision,
    GameOver,
}

/// Xem trước kết quả xoá dòng cho ghost/highlight; `Copy`, không cấp phát.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ClearPreview {
    pub lines: ClearSet,
    pub cells_mask: u64,
}

/// Kết quả một nước đặt hợp lệ — tầng Bevy đọc từ đây để vẽ/VFX/âm thanh.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MoveOutcome {
    pub slot: usize,
    /// Các ô tuyệt đối đã đặt (tối đa 9).
    pub placed: [(u8, u8); 9],
    pub placed_count: u8,
    pub placed_color: ColorId,
    pub lines: ClearSet,
    pub cells_cleared: u64,
    pub points_placed: u32,
    pub points_cleared: u32,
    /// Combo *sau* nước đi này.
    pub combo: u32,
    /// Hệ số combo nhân 4 (4..=12), tránh float.
    pub combo_multiplier_quarter: u32,
    /// Nước này làm đứt chuỗi combo đang có (3 lượt không xoá dòng).
    pub combo_broken: bool,
    pub tray_refilled: bool,
    pub game_over: bool,
}

#[derive(Clone, Debug)]
pub struct GameSession {
    grid: Grid,
    tray: Tray,
    score: u32,
    combo: u32,
    dry_placements: u32,
    spawner: Spawner,
    game_over: bool,
}

impl GameSession {
    pub fn new(seed: u64) -> Self {
        let mut spawner = Spawner::new(seed);
        let batch = spawner.next_batch(0, 0);
        let mut tray = Tray::new();
        for (slot, piece) in batch.into_iter().enumerate() {
            tray.set(slot, Some(piece));
        }
        Self {
            grid: Grid::new(),
            tray,
            score: 0,
            combo: 0,
            dry_placements: 0,
            spawner,
            game_over: false,
        }
    }

    pub fn grid(&self) -> &Grid {
        &self.grid
    }

    pub fn tray(&self) -> &Tray {
        &self.tray
    }

    pub fn score(&self) -> u32 {
        self.score
    }

    pub fn combo(&self) -> u32 {
        self.combo
    }

    pub fn dry_placements(&self) -> u32 {
        self.dry_placements
    }

    pub fn is_game_over(&self) -> bool {
        self.game_over
    }

    /// Đặt được mảnh ở `slot` vào `(x, y)` không (đúng biên + không va chạm)?
    pub fn can_place(&self, slot: usize, x: u32, y: u32) -> bool {
        if self.game_over {
            return false;
        }
        match self.tray.get(slot) {
            Some(piece) => piece.shape().can_place(self.grid.occupied(), x, y),
            None => false,
        }
    }

    /// Xem trước dòng sẽ xoá nếu đặt mảnh ở `slot` vào `(x, y)`.
    pub fn preview(&self, slot: usize, x: u32, y: u32) -> Option<ClearPreview> {
        let piece = self.tray.get(slot)?;
        if self.game_over || !piece.shape().can_place(self.grid.occupied(), x, y) {
            return None;
        }
        let after = self.grid.occupied() | piece.shape().mask_at(x, y);
        let lines = Grid::lines_to_clear_for(after);
        Some(ClearPreview {
            lines,
            cells_mask: lines.mask(),
        })
    }

    /// Nguồn duy nhất cho điều kiện Game Over (DESIGN §2.3).
    pub fn any_move_available(&self) -> bool {
        for slot in 0..Tray::SLOT_COUNT {
            let Some(piece) = self.tray.get(slot) else {
                continue;
            };
            let shape = piece.shape();
            for y in 0..=(BOARD - shape.h as u32) {
                for x in 0..=(BOARD - shape.w as u32) {
                    if shape.can_place(self.grid.occupied(), x, y) {
                        return true;
                    }
                }
            }
        }
        false
    }

    pub fn place(&mut self, slot: usize, x: u32, y: u32) -> Result<MoveOutcome, MoveError> {
        if self.game_over {
            return Err(MoveError::GameOver);
        }
        let Some(piece) = self.tray.get(slot) else {
            return Err(MoveError::SlotEmpty);
        };
        let shape = *piece.shape();
        if !shape.in_bounds(x, y) {
            return Err(MoveError::OutOfBounds);
        }
        if shape.mask_at(x, y) & self.grid.occupied() != 0 {
            return Err(MoveError::Collision);
        }

        self.tray.take(slot);
        let mut placed = [(0u8, 0u8); 9];
        for (i, &(cx, cy)) in shape.cells().iter().enumerate() {
            placed[i] = ((x + cx as u32) as u8, (y + cy as u32) as u8);
        }
        let lines = self
            .grid
            .place_and_clear(&shape, piece.color(), x, y)
            .expect("đã kiểm tra can_place ở trên");
        let cells_cleared = lines.mask();

        let points_placed = piece.cell_count() as u32 * scoring::POINTS_PER_CELL;
        let line_count = lines.line_count();
        let mut combo_broken = false;
        let points_cleared = if line_count > 0 {
            self.combo += 1;
            self.dry_placements = 0;
            scoring::clear_points(line_count, self.combo)
        } else {
            self.dry_placements += 1;
            if self.dry_placements == scoring::DRY_LIMIT {
                combo_broken = self.combo > 0;
                self.combo = 0;
            }
            0
        };
        self.score += points_placed + points_cleared;

        let tray_refilled = if self.tray.is_empty() {
            let batch = self.spawner.next_batch(self.grid.occupied(), self.score);
            for (i, p) in batch.into_iter().enumerate() {
                self.tray.set(i, Some(p));
            }
            true
        } else {
            false
        };

        // Game Over chỉ sau clear + refill (DESIGN §2.3).
        self.game_over = !self.any_move_available();

        Ok(MoveOutcome {
            slot,
            placed,
            placed_count: piece.cell_count(),
            placed_color: piece.color(),
            lines,
            cells_cleared,
            points_placed,
            points_cleared,
            combo: self.combo,
            combo_multiplier_quarter: scoring::multiplier_quarter(self.combo),
            combo_broken,
            tray_refilled,
            game_over: self.game_over,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::piece::Piece;
    use crate::shapes::PieceShape;

    fn piece(shape: PieceShape) -> Piece {
        Piece::new(shape, ColorId::Red)
    }

    fn session_with(grid: Grid, slots: [Option<Piece>; 3]) -> GameSession {
        let mut tray = Tray::new();
        for (i, p) in slots.into_iter().enumerate() {
            tray.set(i, p);
        }
        GameSession {
            grid,
            tray,
            score: 0,
            combo: 0,
            dry_placements: 0,
            spawner: Spawner::new(1234),
            game_over: false,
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
    fn place_valid_updates_board_tray_and_score() {
        let mut s = session_with(
            Grid::new(),
            [
                Some(piece(PieceShape::I2H)),
                Some(piece(PieceShape::I1)),
                None,
            ],
        );
        let out = s.place(0, 2, 3).unwrap();
        assert_eq!(out.placed_count, 2);
        assert_eq!(&out.placed[..2], &[(2, 3), (3, 3)]);
        assert_eq!(out.points_placed, 2);
        assert_eq!(out.points_cleared, 0);
        assert!(!out.tray_refilled);
        assert!(!out.game_over);
        assert_eq!(s.score(), 2);
        assert_eq!(s.grid().color_at(2, 3), ColorId::Red.as_u8());
        assert_eq!(s.tray().get(0), None, "slot đã đặt để trống");
        assert_eq!(s.tray().get(1), Some(piece(PieceShape::I1)));
    }

    #[test]
    fn place_errors_leave_state_unchanged() {
        let mut s = session_with(
            grid_with(&[(0, 0)]),
            [
                Some(piece(PieceShape::I5H)),
                None,
                Some(piece(PieceShape::I1)),
            ],
        );
        let before_grid = *s.grid();
        assert_eq!(s.place(1, 0, 0), Err(MoveError::SlotEmpty));
        assert_eq!(s.place(9, 0, 0), Err(MoveError::SlotEmpty));
        assert_eq!(
            s.place(0, 4, 0),
            Err(MoveError::OutOfBounds),
            "I5H ở x=4 tràn bàn"
        );
        assert_eq!(s.place(2, 0, 0), Err(MoveError::Collision));
        assert_eq!(s.place(2, 8, 0), Err(MoveError::OutOfBounds));
        assert_eq!(*s.grid(), before_grid);
        assert_eq!(s.score(), 0);
    }

    #[test]
    fn preview_reports_simultaneous_clear_and_rejects_bad_spots() {
        // Hàng 0 thiếu mỗi (5,0); cột 5 thiếu mỗi (5,0): preview phải thấy cả hai.
        let mut cells: Vec<(u8, u8)> = (0..8).filter(|&x| x != 5).map(|x| (x, 0)).collect();
        cells.extend((0..8).filter(|&y| y != 0).map(|y| (5, y)));
        let s = session_with(grid_with(&cells), [Some(piece(PieceShape::I1)), None, None]);
        let preview = s.preview(0, 5, 0).unwrap();
        assert_eq!(preview.lines, ClearSet::new(1, 1 << 5));
        assert_eq!(preview.cells_mask.count_ones(), 15);
        assert_eq!(s.preview(0, 4, 0), None, "va chạm");
        assert_eq!(s.preview(1, 5, 0), None, "slot trống");
        assert_eq!(s.preview(0, 8, 0), None, "ra ngoài bàn");
    }

    #[test]
    fn refill_only_when_tray_fully_empty() {
        let mut s = session_with(
            Grid::new(),
            [
                Some(piece(PieceShape::I1)),
                Some(piece(PieceShape::I1)),
                Some(piece(PieceShape::I1)),
            ],
        );
        let out = s.place(0, 0, 0).unwrap();
        assert!(!out.tray_refilled);
        assert_eq!(s.tray().occupied_count(), 2);

        let out = s.place(1, 1, 0).unwrap();
        assert!(!out.tray_refilled);

        let out = s.place(2, 2, 0).unwrap();
        assert!(out.tray_refilled);
        assert_eq!(s.tray().occupied_count(), 3, "refill đủ 3 slot");
    }

    #[test]
    fn place_clearing_scores_and_builds_combo() {
        // Hàng 7 thiếu (7,7): đặt I1 lấp vào -> xoá 1 hàng, combo 1, base 100.
        let cells: Vec<(u8, u8)> = (0..7).map(|x| (x, 7)).collect();
        let mut s = session_with(
            grid_with(&cells),
            [
                Some(piece(PieceShape::I1)),
                Some(piece(PieceShape::I1)),
                None,
            ],
        );
        let out = s.place(0, 7, 7).unwrap();
        assert_eq!(out.lines.line_count(), 1);
        assert_eq!(out.combo, 1);
        assert_eq!(out.points_placed, 1);
        assert_eq!(out.points_cleared, 100);
        assert_eq!(s.score(), 101);
        assert!(!out.game_over);
    }

    #[test]
    fn combo_breaks_after_three_dry_placements() {
        let mut s = session_with(
            Grid::new(),
            [
                Some(piece(PieceShape::I1)),
                Some(piece(PieceShape::I1)),
                Some(piece(PieceShape::I1)),
            ],
        );
        // Ép sẵn combo = 2 (mô phỏng chuỗi đang có), sau đó đặt khô 3 lần.
        s.combo = 2;
        s.place(0, 0, 0).unwrap();
        s.place(1, 1, 0).unwrap();
        let out = s.place(2, 2, 0).unwrap();
        assert!(out.combo_broken);
        assert_eq!(out.combo, 0);
        assert_eq!(out.combo_multiplier_quarter, 4);
    }

    #[test]
    fn combo_increments_and_scales_across_consecutive_clears() {
        // Hàng 7 và hàng 6 mỗi hàng thiếu ô (7, y): hai lần đặt I1 liên tiếp
        // sẽ xoá hàng liên tiếp -> combo 1 rồi 2, hệ số ×1.0 rồi ×1.25.
        let mut cells: Vec<(u8, u8)> = (0..7).map(|x| (x, 7)).collect();
        cells.extend((0..7).map(|x| (x, 6)));
        let mut s = session_with(
            grid_with(&cells),
            [
                Some(piece(PieceShape::I1)),
                Some(piece(PieceShape::I1)),
                Some(piece(PieceShape::I1)),
            ],
        );

        let first = s.place(0, 7, 7).unwrap();
        assert_eq!(first.combo, 1);
        assert_eq!(first.combo_multiplier_quarter, 4);
        assert_eq!(first.points_cleared, 100);
        assert!(!first.combo_broken);

        let second = s.place(1, 7, 6).unwrap();
        assert_eq!(second.combo, 2);
        assert_eq!(second.combo_multiplier_quarter, 5);
        assert_eq!(second.points_cleared, 125, "100 * 5 / 4");
        assert!(!second.combo_broken);
        assert_eq!(s.score(), 1 + 100 + 1 + 125);
    }

    #[test]
    fn combo_survives_clear_on_third_placement_after_previous_clear() {
        // Hàng 7 thiếu (7,7): nước đầu xoá hàng -> combo = 1.
        let cells: Vec<(u8, u8)> = (0..7).map(|x| (x, 7)).collect();
        let mut s = session_with(
            grid_with(&cells),
            [
                Some(piece(PieceShape::I1)),
                Some(piece(PieceShape::I1)),
                Some(piece(PieceShape::I1)),
            ],
        );
        let first = s.place(0, 7, 7).unwrap();
        assert_eq!(first.combo, 1);

        // Hai lượt đặt khô: combo vẫn giữ vì chưa chạm mốc 3 lượt.
        let dry1 = s.place(1, 0, 0).unwrap();
        assert_eq!(dry1.combo, 1);
        assert!(!dry1.combo_broken);
        assert_eq!(s.dry_placements(), 1);

        let dry2 = s.place(2, 1, 0).unwrap();
        assert_eq!(dry2.combo, 1);
        assert!(!dry2.combo_broken);
        assert_eq!(s.dry_placements(), 2);

        // Tray đã cạn -> vừa refill. Ép slot 0 thành I1 và mở lỗ ở hàng 5 để
        // lượt đặt thứ 3 kể từ lần xoá trước thực sự xoá dòng -> giữ chuỗi.
        s.tray.set(0, Some(piece(PieceShape::I1)));
        for x in 0..7u8 {
            s.grid.set_cell(x, 5, 1);
        }
        let keep = s.place(0, 7, 5).unwrap();
        assert_eq!(keep.lines.row_count(), 1);
        assert_eq!(keep.combo, 2, "xoá ở lượt thứ 3 vẫn giữ chuỗi");
        assert!(!keep.combo_broken);
        assert_eq!(s.dry_placements(), 0);
    }

    fn sparse_grid_with_gap_in_row0() -> Grid {
        // Hàng 0 thiếu mỗi (4,0). Thêm 4 ô lưới (2,2),(5,2),(2,5),(5,5):
        // mọi cửa sổ 3x3 đều chứa một trong 4 ô này nên O9 không đặt được
        // ở bất cứ đâu, trong khi I1 vẫn đặt vào (4,0) và chỉ xoá hàng 0.
        let mut g = Grid::new();
        for x in 0..8u8 {
            if x != 4 {
                g.set_cell(x, 0, 1);
            }
        }
        for &(x, y) in &[(2u8, 2u8), (5, 2), (2, 5), (5, 5)] {
            g.set_cell(x, y, 1);
        }
        g
    }

    #[test]
    fn game_over_only_after_clear_and_refill() {
        // Tray còn [O9, O9] không mảnh nào đặt vừa 3x3 -> thua ngay sau clear.
        let mut s = session_with(
            sparse_grid_with_gap_in_row0(),
            [
                Some(piece(PieceShape::I1)),
                Some(piece(PieceShape::O9)),
                Some(piece(PieceShape::O9)),
            ],
        );
        assert!(
            s.any_move_available(),
            "I1 vẫn đặt được vào (4,0) trước nước đi"
        );
        let out = s.place(0, 4, 0).unwrap();
        assert_eq!(out.lines.rows, 1 << 0, "chỉ hàng 0 được xoá");
        assert!(!out.tray_refilled);
        assert!(out.game_over, "kiểm tra cuối cùng sau khi đã xoá dòng");
        assert!(s.is_game_over());
        assert!(!s.any_move_available());
        assert_eq!(s.place(1, 0, 0), Err(MoveError::GameOver));
    }

    #[test]
    fn refill_runs_before_game_over_check() {
        // Tray chỉ có 1 mảnh: đặt xong tray rỗng tức thời. Nếu kiểm tra Game
        // Over trước refill thì sẽ thua oan; refill xong (bàn trống) phải chơi tiếp.
        let mut s = session_with(Grid::new(), [Some(piece(PieceShape::I1)), None, None]);
        let out = s.place(0, 0, 0).unwrap();
        assert!(out.tray_refilled);
        assert!(!out.game_over);
        assert!(s.any_move_available());
    }

    #[test]
    fn one_placeable_piece_prevents_game_over() {
        // Cùng bàn nhưng tray còn I1: đặt được vào hàng trống -> chưa thua.
        let mut s = session_with(
            sparse_grid_with_gap_in_row0(),
            [
                Some(piece(PieceShape::I1)),
                Some(piece(PieceShape::O9)),
                Some(piece(PieceShape::I1)),
            ],
        );
        let out = s.place(0, 4, 0).unwrap();
        assert!(!out.game_over);
        assert!(s.any_move_available());
    }

    #[test]
    fn new_session_deterministic_for_same_seed() {
        fn play_out(seed: u64) -> (u32, u64, u32) {
            let mut s = GameSession::new(seed);
            for _step in 0..500 {
                if s.is_game_over() {
                    break;
                }
                let mut moved = false;
                'search: for slot in 0..3 {
                    for y in 0..8 {
                        for x in 0..8 {
                            if s.can_place(slot, x, y) {
                                s.place(slot, x, y).expect("can_place phải đặt được");
                                moved = true;
                                break 'search;
                            }
                        }
                    }
                }
                if !moved {
                    break;
                }
            }
            (s.score(), s.grid().occupied(), s.combo())
        }
        assert_eq!(play_out(2024), play_out(2024));
    }

    #[test]
    fn new_session_starts_with_full_tray_on_empty_board() {
        let s = GameSession::new(5);
        assert_eq!(s.tray().occupied_count(), 3);
        assert_eq!(s.grid().occupied(), 0);
        assert!(!s.is_game_over());
        assert!(s.any_move_available());
    }
}
