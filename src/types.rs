//! Core chess types: Color, Piece, and compact Move encoding.

use crate::bitboard::square_to_uci;

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[repr(u8)]
pub enum Color {
    White = 0,
    Black = 1,
}

impl Color {
    #[inline(always)]
    pub const fn opposite(self) -> Color {
        match self {
            Color::White => Color::Black,
            Color::Black => Color::White,
        }
    }

    #[inline(always)]
    pub const fn index(self) -> usize {
        self as usize
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[repr(u8)]
pub enum Piece {
    Pawn = 0,
    Knight = 1,
    Bishop = 2,
    Rook = 3,
    Queen = 4,
    King = 5,
}

impl Piece {
    #[inline(always)]
    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn promo_char(self) -> char {
        match self {
            Piece::Knight => 'n',
            Piece::Bishop => 'b',
            Piece::Rook => 'r',
            Piece::Queen => 'q',
            _ => '?',
        }
    }
}

/// Compact 16-bit move encoding:
/// bits 0..6: from square (0..63)
/// bits 6..12: to square (0..63)
/// bits 12..16: move flags
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct Move(pub u16);

impl Move {
    pub const NONE: Move = Move(0);

    pub const FLAG_QUIET: u16 = 0;
    pub const FLAG_DOUBLE_PAWN: u16 = 1;
    pub const FLAG_KING_CASTLE: u16 = 2;
    pub const FLAG_QUEEN_CASTLE: u16 = 3;
    pub const FLAG_CAPTURE: u16 = 4;
    pub const FLAG_EP_CAPTURE: u16 = 5;
    pub const FLAG_PROMO_N: u16 = 8;
    pub const FLAG_PROMO_B: u16 = 9;
    pub const FLAG_PROMO_R: u16 = 10;
    pub const FLAG_PROMO_Q: u16 = 11;
    pub const FLAG_PROMO_CAP_N: u16 = 12;
    pub const FLAG_PROMO_CAP_B: u16 = 13;
    pub const FLAG_PROMO_CAP_R: u16 = 14;
    pub const FLAG_PROMO_CAP_Q: u16 = 15;

    #[inline(always)]
    pub const fn new(from: u8, to: u8, flag: u16) -> Move {
        Move((from as u16) | ((to as u16) << 6) | (flag << 12))
    }

    #[inline(always)]
    pub const fn from_sq(self) -> u8 {
        (self.0 & 0x3F) as u8
    }

    #[inline(always)]
    pub const fn to_sq(self) -> u8 {
        ((self.0 >> 6) & 0x3F) as u8
    }

    #[inline(always)]
    pub const fn flag(self) -> u16 {
        (self.0 >> 12) & 0xF
    }

    #[inline(always)]
    pub const fn is_capture(self) -> bool {
        (self.flag() & 0x4) != 0
    }

    #[inline(always)]
    pub const fn is_castle(self) -> bool {
        matches!(
            self.flag(),
            Self::FLAG_KING_CASTLE | Self::FLAG_QUEEN_CASTLE
        )
    }

    #[inline(always)]
    pub const fn is_promotion(self) -> bool {
        (self.flag() & 0x8) != 0
    }

    #[inline(always)]
    pub const fn promo_piece(self) -> Option<Piece> {
        if !self.is_promotion() {
            return None;
        }
        match self.flag() & 0x3 {
            0 => Some(Piece::Knight),
            1 => Some(Piece::Bishop),
            2 => Some(Piece::Rook),
            _ => Some(Piece::Queen),
        }
    }

    pub fn to_uci(self) -> String {
        if self == Move::NONE {
            return "0000".to_string();
        }
        let mut s = format!(
            "{}{}",
            square_to_uci(self.from_sq()),
            square_to_uci(self.to_sq())
        );
        if let Some(p) = self.promo_piece() {
            s.push(p.promo_char());
        }
        s
    }
}
