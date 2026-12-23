//! Spawner đầy đủ (DESIGN §3.9): weighted bag + luật batch + lookahead
//! "đặt được cả 3 mảnh" (solvable) + tier theo điểm + RNG có seed.
//!
//! Deterministic: cùng seed + cùng chuỗi `(occupied, score)` đầu vào ⇒
//! cùng chuỗi batch. Mọi tham số cân bằng (weight, tier, số lượt thử,
//! `p_accept`) nằm ở file này theo §3.9d/e, chỉnh tại một chỗ.

use crate::piece::{ColorId, Piece};
use crate::rng::Rng;
use crate::shapes::{CATALOG, PieceShape, ShapeId};

/// Ngân sách nút duyệt tối đa cho một lần kiểm tra solvable (§3.9c).
pub const SOLVABLE_NODE_BUDGET: u32 = 20_000;

/// Độ khó theo tiến trình (§3.9d) — suy ra thuần từ điểm hiện tại.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tier {
    /// Điểm `0..1000`: batch luôn solvable (thử tối đa 16 lần), cấm mảnh lớn.
    WarmUp,
    /// Điểm `1000..10000`: thử tối đa 4 lần, thỉnh thoảng chấp nhận batch khó.
    Standard,
    /// Điểm `> 10000`: thử tối đa 2 lần, thường xuyên chấp nhận batch khó.
    Pressure,
}

impl Tier {
    pub fn for_score(score: u32) -> Self {
        match score {
            0..=999 => Tier::WarmUp,
            1000..=10_000 => Tier::Standard,
            _ => Tier::Pressure,
        }
    }

    /// Số ứng viên batch tối đa để tìm một batch solvable.
    const fn max_tries(self) -> u32 {
        match self {
            Tier::WarmUp => 16,
            Tier::Standard => 4,
            Tier::Pressure => 2,
        }
    }

    /// Xác suất (%) chấp nhận batch không solvable sau khi hết lượt thử.
    const fn p_accept_percent(self) -> u32 {
        match self {
            Tier::WarmUp => 0,
            Tier::Standard => 10,
            Tier::Pressure => 45,
        }
    }
}

/// Nhóm hình của một hướng (để áp luật "tối đa 2 mảnh cùng nhóm"): các
/// hướng xoay của cùng một hình chung nhóm, vd cả 4 hướng `L4` là một nhóm.
const fn group_of(id: ShapeId) -> u8 {
    match id {
        ShapeId::I1 => 0,
        ShapeId::I2H | ShapeId::I2V => 1,
        ShapeId::I3H | ShapeId::I3V => 2,
        ShapeId::Corner3R0 | ShapeId::Corner3R1 | ShapeId::Corner3R2 | ShapeId::Corner3R3 => 3,
        ShapeId::I4H | ShapeId::I4V => 4,
        ShapeId::O4 => 5,
        ShapeId::L4R0 | ShapeId::L4R1 | ShapeId::L4R2 | ShapeId::L4R3 => 6,
        ShapeId::J4R0 | ShapeId::J4R1 | ShapeId::J4R2 | ShapeId::J4R3 => 7,
        ShapeId::T4R0 | ShapeId::T4R1 | ShapeId::T4R2 | ShapeId::T4R3 => 8,
        ShapeId::S4R0 | ShapeId::S4R1 => 9,
        ShapeId::Z4R0 | ShapeId::Z4R1 => 10,
        ShapeId::I5H | ShapeId::I5V => 11,
        ShapeId::Corner5R0 | ShapeId::Corner5R1 | ShapeId::Corner5R2 | ShapeId::Corner5R3 => 12,
        ShapeId::Rect6H | ShapeId::Rect6V => 13,
        ShapeId::O9 => 14,
    }
}

/// Vé gốc (Tier Standard) cho mỗi hướng — bảng §3.9e. Tổng = 102.
const fn base_weight(id: ShapeId) -> u32 {
    match id {
        ShapeId::I1 => 4,
        ShapeId::I2H | ShapeId::I2V => 6,
        ShapeId::I3H | ShapeId::I3V => 5,
        ShapeId::Corner3R0 | ShapeId::Corner3R1 | ShapeId::Corner3R2 | ShapeId::Corner3R3 => 4,
        ShapeId::I4H | ShapeId::I4V => 3,
        ShapeId::O4 => 5,
        ShapeId::L4R0
        | ShapeId::L4R1
        | ShapeId::L4R2
        | ShapeId::L4R3
        | ShapeId::J4R0
        | ShapeId::J4R1
        | ShapeId::J4R2
        | ShapeId::J4R3
        | ShapeId::T4R0
        | ShapeId::T4R1
        | ShapeId::T4R2
        | ShapeId::T4R3 => 2,
        ShapeId::S4R0 | ShapeId::S4R1 | ShapeId::Z4R0 | ShapeId::Z4R1 => 2,
        ShapeId::I5H | ShapeId::I5V => 2,
        ShapeId::Corner5R0 | ShapeId::Corner5R1 | ShapeId::Corner5R2 | ShapeId::Corner5R3 => 2,
        ShapeId::Rect6H | ShapeId::Rect6V => 2,
        ShapeId::O9 => 1,
    }
}

/// Warm-up cấm mọi mảnh ≥ 5 ô (§3.9d): `I5*`, `Corner5*`, `Rect6*`, `O9`.
const fn banned_in_warmup(id: ShapeId) -> bool {
    matches!(
        id,
        ShapeId::I5H
            | ShapeId::I5V
            | ShapeId::Corner5R0
            | ShapeId::Corner5R1
            | ShapeId::Corner5R2
            | ShapeId::Corner5R3
            | ShapeId::Rect6H
            | ShapeId::Rect6V
            | ShapeId::O9
    )
}

#[derive(Clone, Debug)]
pub struct Spawner {
    rng: Rng,
    /// ShapeId của batch trước (chống lặp §3.9e): vé của chúng bị giảm một nửa.
    prev_batch: [Option<ShapeId>; 3],
}

impl Spawner {
    pub const fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            prev_batch: [None, None, None],
        }
    }

    /// Sinh batch 3 mảnh cho bàn `occupied` tại mức điểm `score` (tier).
    ///
    /// Rút ứng viên theo weight + luật batch; giữ ứng viên đầu tiên đặt được
    /// cả 3 mảnh tuần tự (`solvable`). Hết lượt thử mà không có ứng viên
    /// solvable: chấp nhận ứng viên cuối cùng với xác suất `p_accept` của
    /// tier, ngược lại rơi xuống batch "ít nhất 1 mảnh đặt được ngay".
    pub fn next_batch(&mut self, occupied: u64, score: u32) -> [Piece; 3] {
        let tier = Tier::for_score(score);
        let mut last_candidate = [PieceShape::I1; 3];
        let mut accepted: Option<[PieceShape; 3]> = None;
        for _ in 0..tier.max_tries() {
            last_candidate = self.draw_batch_shapes(tier);
            if solvable(occupied, &last_candidate) {
                accepted = Some(last_candidate);
                break;
            }
        }
        let shapes = match accepted {
            Some(s) => s,
            None => {
                let p = tier.p_accept_percent();
                if p > 0 && self.rng.gen_usize(100) < p as usize {
                    last_candidate
                } else {
                    self.fallback_batch_shapes(occupied, tier)
                }
            }
        };
        self.prev_batch = [Some(shapes[0].id), Some(shapes[1].id), Some(shapes[2].id)];
        self.assign_colors(&shapes)
    }

    /// Vé hiện hành cho mọi hướng: gốc × hệ số tier × phạt chống lặp.
    fn weights(&self, tier: Tier) -> [u32; CATALOG.len()] {
        let mut weights = [0u32; CATALOG.len()];
        for (i, shape) in CATALOG.iter().enumerate() {
            let id = shape.id;
            if tier == Tier::WarmUp && banned_in_warmup(id) {
                continue;
            }
            let mut w = base_weight(id);
            match tier {
                Tier::WarmUp => {
                    if id == ShapeId::I1 {
                        w *= 2;
                    } else if group_of(id) == group_of(ShapeId::Corner3R0) {
                        w = w * 3 / 2;
                    }
                }
                Tier::Standard => {}
                Tier::Pressure => {
                    if id == ShapeId::I1 {
                        w /= 2;
                    } else if id == ShapeId::O9 {
                        w *= 2;
                    }
                }
            }
            // Chống lặp (§3.9e): shape vừa xuất hiện ở batch trước giảm 50%
            // (trừ I1), làm tròn lên để không bao giờ bị loại hẳn.
            if id != ShapeId::I1 && self.prev_batch.contains(&Some(id)) {
                w = w.div_ceil(2);
            }
            weights[i] = w;
        }
        weights
    }

    fn weighted_pick(&mut self, weights: &[u32; CATALOG.len()]) -> PieceShape {
        let total: u32 = weights.iter().sum();
        debug_assert!(total > 0, "tổng vé phải dương");
        let mut roll = self.rng.gen_usize(total as usize) as u32;
        for (shape, &w) in CATALOG.iter().zip(weights.iter()) {
            if roll < w {
                return *shape;
            }
            roll -= w;
        }
        CATALOG[CATALOG.len() - 1]
    }

    /// Rút một batch ứng viên tuân thủ luật batch (§3.9b).
    fn draw_batch_shapes(&mut self, tier: Tier) -> [PieceShape; 3] {
        let weights = self.weights(tier);
        let mut batch = [PieceShape::I1; 3];
        let mut filled = 0;
        while filled < 3 {
            batch[filled] = self.pick_valid(&weights, &batch[..filled]);
            filled += 1;
        }
        batch
    }

    /// Rút một shape theo weight thỏa luật batch so với `chosen` đã có.
    /// Chạy tối đa 200 lần rút; nếu vẫn miss thì quét tất định `CATALOG`
    /// để tìm shape hợp lệ (tôn trọng vé > 0 và `batch_ok`) trước khi rơi về `I1`.
    fn pick_valid(&mut self, weights: &[u32; CATALOG.len()], chosen: &[PieceShape]) -> PieceShape {
        for _ in 0..200 {
            let shape = self.weighted_pick(weights);
            if batch_ok(shape, chosen) {
                return shape;
            }
        }
        for (shape, &w) in CATALOG.iter().zip(weights.iter()) {
            if w > 0 && batch_ok(*shape, chosen) {
                return *shape;
            }
        }
        PieceShape::I1
    }

    /// Batch dự phòng: mảnh đầu tiên chắc chắn đặt được ngay trên bàn hiện
    /// tại (nếu bàn còn bất kỳ chỗ trống nào cho một mảnh nào đó), hai mảnh
    /// còn lại rút thường theo luật batch.
    fn fallback_batch_shapes(&mut self, occupied: u64, tier: Tier) -> [PieceShape; 3] {
        let weights = self.weights(tier);
        let mut first = PieceShape::I1;
        for _ in 0..500 {
            let shape = self.weighted_pick(&weights);
            if shape_has_placement(shape, occupied) {
                first = shape;
                break;
            }
        }
        let second = self.pick_valid(&weights, &[first]);
        let third = self.pick_valid(&weights, &[first, second]);
        [first, second, third]
    }

    /// Gán màu ngẫu nhiên, ưu tiên khác màu giữa các mảnh cùng batch (§3.9b,
    /// chỉ thẩm mỹ — không ảnh hưởng luật).
    fn assign_colors(&mut self, shapes: &[PieceShape; 3]) -> [Piece; 3] {
        let mut used: [ColorId; 3] = [ColorId::Red; 3];
        let mut pieces = [Piece::new(PieceShape::I1, ColorId::Red); 3];
        for (i, shape) in shapes.iter().enumerate() {
            let mut allowed: Vec<ColorId> = ColorId::ALL
                .iter()
                .copied()
                .filter(|c| !used[..i].contains(c))
                .collect();
            if allowed.is_empty() {
                allowed = ColorId::ALL.to_vec();
            }
            let color = allowed[self.rng.gen_usize(allowed.len())];
            used[i] = color;
            pieces[i] = Piece::new(*shape, color);
        }
        pieces
    }
}

/// Luật batch (§3.9b) khi thêm `shape` vào các mảnh đã chọn trong batch:
/// không 3 mảnh giống hệt (cùng shape + hướng), tối đa 2 mảnh cùng nhóm
/// hình, tối đa 1 `O9` và tối đa 1 mảnh ≥ 6 ô.
fn batch_ok(shape: PieceShape, chosen: &[PieceShape]) -> bool {
    let same_id = chosen.iter().filter(|s| s.id == shape.id).count();
    let same_group = chosen
        .iter()
        .filter(|s| group_of(s.id) == group_of(shape.id))
        .count();
    let o9_count = chosen.iter().filter(|s| s.id == ShapeId::O9).count();
    let big_count = chosen.iter().filter(|s| s.cell_count >= 6).count();
    same_id < 2
        && same_group < 2
        && (shape.id != ShapeId::O9 || o9_count == 0)
        && (shape.cell_count < 6 || big_count == 0)
}

fn shape_has_placement(shape: PieceShape, occupied: u64) -> bool {
    for y in 0..=(8 - shape.h as u32) {
        for x in 0..=(8 - shape.w as u32) {
            if shape.can_place(occupied, x, y) {
                return true;
            }
        }
    }
    false
}

/// Có tồn tại chuỗi đặt tuần tự cả 3 mảnh (thứ tự bất kỳ) trên bàn `occupied`
/// không (§3.9c — DFS/backtracking, không mô phỏng xoá dòng). Giới hạn
/// `SOLVABLE_NODE_BUDGET` nút duyệt; hết ngân sách coi như không solvable.
pub fn solvable(occupied: u64, shapes: &[PieceShape; 3]) -> bool {
    let mut budget = SOLVABLE_NODE_BUDGET;
    solvable_dfs(occupied, 0, shapes, &mut budget)
}

fn solvable_dfs(occupied: u64, used_mask: u8, shapes: &[PieceShape; 3], budget: &mut u32) -> bool {
    if used_mask == 0b111 {
        return true;
    }
    if *budget == 0 {
        return false;
    }
    *budget -= 1;
    for (i, shape) in shapes.iter().enumerate() {
        if used_mask & (1 << i) != 0 {
            continue;
        }
        for y in 0..=(8 - shape.h as u32) {
            for x in 0..=(8 - shape.w as u32) {
                if shape.can_place(occupied, x, y)
                    && solvable_dfs(
                        occupied | shape.mask_at(x, y),
                        used_mask | (1 << i),
                        shapes,
                        budget,
                    )
                {
                    return true;
                }
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes::PieceShape as S;

    fn occupied_of(cells: &[(u32, u32)]) -> u64 {
        cells
            .iter()
            .fold(0u64, |acc, &(x, y)| acc | (1u64 << (y * 8 + x)))
    }

    #[test]
    fn tier_boundaries() {
        assert_eq!(Tier::for_score(0), Tier::WarmUp);
        assert_eq!(Tier::for_score(999), Tier::WarmUp);
        assert_eq!(Tier::for_score(1000), Tier::Standard);
        assert_eq!(Tier::for_score(10_000), Tier::Standard);
        assert_eq!(Tier::for_score(10_001), Tier::Pressure);
    }

    #[test]
    fn base_weights_sum_to_102() {
        let total: u32 = CATALOG.iter().map(|s| base_weight(s.id)).sum();
        assert_eq!(total, 102, "bảng §3.9e");
    }

    #[test]
    fn deterministic_by_seed_under_same_board_and_score_sequence() {
        let mut a = Spawner::new(99);
        let mut b = Spawner::new(99);
        // Bàn/điểm thay đổi theo bước để cả đường tier + solvable được dùng.
        let mut occ = 0u64;
        for step in 0..30u32 {
            let score = step * 500;
            assert_eq!(a.next_batch(occ, score), b.next_batch(occ, score));
            occ = occ.wrapping_add(0x0101_0101_0101_0101);
        }
    }

    #[test]
    fn batches_obey_batch_laws_at_every_tier() {
        for score in [0u32, 5_000, 50_000] {
            let mut spawner = Spawner::new(7 + score as u64);
            for _ in 0..200 {
                let batch = spawner.next_batch(0, score);
                for (i, piece) in batch.iter().enumerate() {
                    // Không 3 mảnh giống hệt; tối đa 2 cùng nhóm (kiểm tại
                    // mảnh thứ 3 là đủ vì 2 mảnh đầu không ràng buộc nhau).
                    let same_id = batch
                        .iter()
                        .filter(|p| p.shape().id == piece.shape().id)
                        .count();
                    let same_group = batch
                        .iter()
                        .filter(|p| group_of(p.shape().id) == group_of(piece.shape().id))
                        .count();
                    assert!(same_id <= 2, "3 mảnh giống hệt ở score {score}");
                    assert!(same_group <= 2, "3 mảnh cùng nhóm ở score {score}");
                    let _ = i;
                }
                assert!(
                    batch.iter().filter(|p| p.shape().id == ShapeId::O9).count() <= 1,
                    "tối đa 1 O9 mỗi batch"
                );
                assert!(
                    batch.iter().filter(|p| p.shape().cell_count >= 6).count() <= 1,
                    "tối đa 1 mảnh ≥ 6 ô mỗi batch, score {score}"
                );
            }
        }
    }

    #[test]
    fn warmup_bans_pieces_of_five_or_more_cells() {
        // Batch đầu ván (điểm 0) không có mảnh ≥ 5 ô (§3.9b/d) — và mọi
        // batch Warm-up khác cũng vậy.
        let mut spawner = Spawner::new(3);
        for _ in 0..100 {
            for piece in spawner.next_batch(0, 0) {
                assert!(
                    piece.shape().cell_count < 5,
                    "{:?} xuất hiện ở Warm-up",
                    piece.shape().id
                );
            }
        }
    }

    #[test]
    fn warmup_batches_are_solvable_on_empty_board() {
        let mut spawner = Spawner::new(42);
        for _ in 0..100 {
            let batch = spawner.next_batch(0, 0);
            let shapes = [batch[0].shape(), batch[1].shape(), batch[2].shape()];
            let shapes = [*shapes[0], *shapes[1], *shapes[2]];
            assert!(solvable(0, &shapes), "batch Warm-up phải đặt được cả 3");
        }
    }

    #[test]
    fn solvable_finds_sequential_placements_on_empty_board() {
        assert!(solvable(0, &[S::O9, S::O9, S::O9]));
        assert!(solvable(0, &[S::I5H, S::I5V, S::O4]));
    }

    #[test]
    fn solvable_rejects_when_no_sequence_fits() {
        // Bàn của session test: hàng 0 thiếu mỗi (4,0) + 4 ô chặn mọi cửa
        // sổ 3x3 — O9 không vừa ở đâu, I1 vừa ở (4,0).
        let mut cells: Vec<(u32, u32)> = (0..8).filter(|&x| x != 4).map(|x| (x, 0)).collect();
        cells.extend([(2, 2), (5, 2), (2, 5), (5, 5)]);
        let occ = occupied_of(&cells);
        assert!(!solvable(occ, &[S::O9, S::I1, S::I1]), "O9 không vừa ở đâu");
        assert!(!solvable(occ, &[S::I1, S::O9, S::I1]));
        assert!(
            solvable(occ, &[S::I1, S::I1, S::I1]),
            "bàn còn rất nhiều ô trống cho I1"
        );
    }

    #[test]
    fn solvable_respects_node_budget() {
        // Với ngân sách 1 nút, không thể duyệt sâu tới lá thứ 3 -> trả false.
        let mut budget = 1u32;
        assert!(!solvable_dfs(0, 0, &[S::I1, S::I1, S::I1], &mut budget));
        assert_eq!(budget, 0);
    }

    #[test]
    fn fallback_batch_picks_placeable_first_piece_on_tight_board() {
        // Bàn chỉ trống đúng 1 ô (7, 7): batch dự phòng phải tìm được mảnh vừa ô đó.
        let occ = !(1u64 << 63);
        let mut spawner = Spawner::new(11);
        let batch = spawner.fallback_batch_shapes(occ, Tier::Standard);
        assert!(shape_has_placement(batch[0], occ));
    }

    #[test]
    fn pick_valid_fallback_avoids_three_identical_pieces() {
        let mut spawner = Spawner::new(1);
        let mut weights = [0u32; CATALOG.len()];
        weights[0] = 1; // I1
        weights[1] = 1; // I2H
        let picked = spawner.pick_valid(&weights, &[S::I1, S::I1]);
        assert_eq!(picked, S::I2H);
    }
}
