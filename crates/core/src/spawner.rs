//! Spawner **tạm thời cho Phase 1**: rút đều ngẫu nhiên từ catalog + màu ngẫu nhiên.
//!
//! Thuật toán chuẩn (weighted bag + luật batch + lookahead solvable + tier)
//! thuộc Phase 3 theo DESIGN §3.9 — file này chỉ giữ bề mặt API và tính
//! deterministic theo seed để `GameSession` chạy trọn vòng ngay từ Phase 1.

use crate::piece::Piece;
use crate::rng::Rng;

#[derive(Clone, Debug)]
pub struct Spawner {
    rng: Rng,
}

impl Spawner {
    pub const fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
        }
    }

    pub fn next_piece(&mut self) -> Piece {
        let shape = self.rng.gen_shape();
        let color = self.rng.gen_color();
        Piece::new(shape, color)
    }

    pub fn next_batch(&mut self) -> [Piece; 3] {
        [self.next_piece(), self.next_piece(), self.next_piece()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_by_seed() {
        let mut a = Spawner::new(99);
        let mut b = Spawner::new(99);
        for _ in 0..10 {
            assert_eq!(a.next_batch(), b.next_batch());
        }
    }

    #[test]
    fn batch_has_three_placeable_pieces_on_empty_board() {
        let mut spawner = Spawner::new(3);
        for _ in 0..100 {
            for piece in spawner.next_batch() {
                let shape = piece.shape();
                assert!(
                    shape.can_place(0, 0, 0),
                    "{:?} không đặt được lên bàn trống",
                    shape.id
                );
            }
        }
    }
}
