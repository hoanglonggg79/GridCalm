//! RNG có seed do core sở hữu — deterministic theo seed (DESIGN §3.1, §3.9a).
//!
//! SplitMix64 tự viết: đủ dùng cho spawner tạm và test, không thêm dependency
//! `rand` ở Phase 1. Trạng thái `Clone` được để mô phỏng/tìm kiếm sau này.

use crate::piece::ColorId;
use crate::shapes::{CATALOG, PieceShape};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Số nguyên trong `[0, bound)`; `bound` phải dương.
    ///
    /// Dùng rejection sampling để không bị lệch phân phối do phép chia lấy dư
    /// (modulo bias) — quan trọng cho weighted bag ở Phase 3.
    pub fn gen_usize(&mut self, bound: usize) -> usize {
        assert!(bound > 0);
        let bound = bound as u64;
        // (2^64 mod bound): các giá trị nhỏ hơn ngưỡng này sẽ làm lệch phân phối.
        let threshold = bound.wrapping_neg() % bound;
        loop {
            let value = self.next_u64();
            if value >= threshold {
                return (value % bound) as usize;
            }
        }
    }

    pub fn gen_color(&mut self) -> ColorId {
        ColorId::ALL[self.gen_usize(ColorId::ALL.len())]
    }

    pub fn gen_shape(&mut self) -> PieceShape {
        CATALOG[self.gen_usize(CATALOG.len())]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_sequence() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..100 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn clone_continues_same_sequence() {
        let mut a = Rng::new(7);
        let _ = a.next_u64();
        let mut b = a.clone();
        assert_eq!(a.next_u64(), b.next_u64());
    }

    #[test]
    fn gen_usize_within_bound() {
        let mut rng = Rng::new(1);
        for _ in 0..1000 {
            assert!(rng.gen_usize(37) < 37);
        }
    }

    #[test]
    fn gen_usize_bound_one_and_large_bound() {
        let mut rng = Rng::new(123);
        for _ in 0..100 {
            assert_eq!(rng.gen_usize(1), 0);
            assert!(rng.gen_usize(usize::MAX) < usize::MAX);
        }
    }
}
