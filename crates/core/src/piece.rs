//! Mảnh (hình + màu) và khay 3 slot (DESIGN §2.1, §2.3).

use crate::shapes::PieceShape;

/// Màu khối: 7 màu, giá trị lưu trong bàn là `1..=7` (`0` = ô trống).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum ColorId {
    Red,
    Orange,
    Yellow,
    Green,
    Cyan,
    Blue,
    Purple,
}

impl ColorId {
    pub const ALL: [ColorId; 7] = [
        ColorId::Red,
        ColorId::Orange,
        ColorId::Yellow,
        ColorId::Green,
        ColorId::Cyan,
        ColorId::Blue,
        ColorId::Purple,
    ];

    pub const fn as_u8(self) -> u8 {
        match self {
            ColorId::Red => 1,
            ColorId::Orange => 2,
            ColorId::Yellow => 3,
            ColorId::Green => 4,
            ColorId::Cyan => 5,
            ColorId::Blue => 6,
            ColorId::Purple => 7,
        }
    }

    pub fn from_u8(value: u8) -> Option<Self> {
        Self::ALL.iter().find(|c| c.as_u8() == value).copied()
    }
}

/// Một mảnh trong tray: hình dạng cố định (không xoay/lật) + màu.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Piece {
    shape: PieceShape,
    color: ColorId,
}

impl Piece {
    pub const fn new(shape: PieceShape, color: ColorId) -> Self {
        Self { shape, color }
    }

    pub fn shape(&self) -> &PieceShape {
        &self.shape
    }

    pub fn color(&self) -> ColorId {
        self.color
    }

    pub fn cell_count(&self) -> u8 {
        self.shape.cell_count
    }
}

/// Khay 3 slot cố định; slot đã đặt để trống tới lần refill (DESIGN §2.1).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Tray {
    slots: [Option<Piece>; 3],
}

impl Tray {
    pub const SLOT_COUNT: usize = 3;

    pub const fn new() -> Self {
        Self { slots: [None; 3] }
    }

    pub fn get(&self, slot: usize) -> Option<Piece> {
        self.slots.get(slot).copied().flatten()
    }

    pub fn slots(&self) -> &[Option<Piece>; 3] {
        &self.slots
    }

    pub fn is_empty(&self) -> bool {
        self.slots.iter().all(Option::is_none)
    }

    pub fn occupied_count(&self) -> usize {
        self.slots.iter().filter(|s| s.is_some()).count()
    }

    pub(crate) fn set(&mut self, slot: usize, piece: Option<Piece>) {
        if let Some(s) = self.slots.get_mut(slot) {
            *s = piece;
        }
    }

    pub(crate) fn take(&mut self, slot: usize) -> Option<Piece> {
        self.slots.get_mut(slot).and_then(Option::take)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes::PieceShape;

    #[test]
    fn color_round_trip() {
        for c in ColorId::ALL {
            assert!((1..=7).contains(&c.as_u8()));
            assert_eq!(ColorId::from_u8(c.as_u8()), Some(c));
        }
        assert_eq!(ColorId::from_u8(0), None);
        assert_eq!(ColorId::from_u8(8), None);
    }

    #[test]
    fn tray_slots_take_and_refill_flags() {
        let p = Piece::new(PieceShape::I1, ColorId::Red);
        assert!(Tray::new().is_empty());

        let mut tray = Tray::new();
        tray.set(1, Some(p));
        assert_eq!(tray.get(1), Some(p));
        assert_eq!(tray.get(0), None);
        assert_eq!(tray.get(3), None, "slot ngoài 0..2 coi như trống");
        assert_eq!(tray.occupied_count(), 1);

        assert_eq!(tray.take(1), Some(p));
        assert_eq!(tray.get(1), None);
        assert!(tray.is_empty(), "slot đã đặt để trống tới refill");
        assert_eq!(tray.take(1), None);
    }
}
