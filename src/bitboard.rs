//! Bitboard primitives, square indexing, and non-sliding attack tables.

pub type Bitboard = u64;

#[allow(dead_code)]
pub const EMPTY: Bitboard = 0;

pub const FILE_A: Bitboard = 0x0101_0101_0101_0101;
pub const FILE_B: Bitboard = FILE_A << 1;
pub const FILE_G: Bitboard = FILE_A << 6;
pub const FILE_H: Bitboard = FILE_A << 7;

pub const NOT_FILE_A: Bitboard = !FILE_A;
pub const NOT_FILE_H: Bitboard = !FILE_H;
pub const NOT_FILE_AB: Bitboard = !(FILE_A | FILE_B);
pub const NOT_FILE_GH: Bitboard = !(FILE_G | FILE_H);

pub const RANK_1: Bitboard = 0x0000_0000_0000_00FF;
pub const RANK_2: Bitboard = RANK_1 << 8;
pub const RANK_7: Bitboard = RANK_1 << 48;
#[allow(dead_code)]
pub const RANK_8: Bitboard = RANK_1 << 56;

/// Returns a bitboard with only `sq` (0..63, A1=0..H8=63) set.
#[inline(always)]
pub const fn bit(sq: u8) -> Bitboard {
    1u64 << sq
}

#[inline(always)]
pub const fn file_of(sq: u8) -> u8 {
    sq & 7
}

#[inline(always)]
pub const fn rank_of(sq: u8) -> u8 {
    sq >> 3
}

#[inline(always)]
pub const fn make_square(file: u8, rank: u8) -> u8 {
    (rank << 3) | file
}

/// Pops and returns the index of the least significant set bit.
#[inline(always)]
pub fn pop_lsb(bb: &mut Bitboard) -> u8 {
    let sq = bb.trailing_zeros() as u8;
    *bb &= *bb - 1;
    sq
}

#[inline(always)]
pub const fn lsb(bb: Bitboard) -> u8 {
    bb.trailing_zeros() as u8
}

#[inline(always)]
pub const fn count_bits(bb: Bitboard) -> u32 {
    bb.count_ones()
}

pub fn square_to_uci(sq: u8) -> String {
    let file = (b'a' + file_of(sq)) as char;
    let rank = (b'1' + rank_of(sq)) as char;
    format!("{file}{rank}")
}

pub fn uci_to_square(s: &str) -> Option<u8> {
    let bytes = s.as_bytes();
    if bytes.len() != 2 {
        return None;
    }
    let file = bytes[0].checked_sub(b'a')?;
    let rank = bytes[1].checked_sub(b'1')?;
    if file < 8 && rank < 8 {
        Some(make_square(file, rank))
    } else {
        None
    }
}

/// Precomputed knight attack bitboards for each square.
pub const KNIGHT_ATTACKS: [Bitboard; 64] = {
    let mut table = [0u64; 64];
    let mut sq = 0;
    while sq < 64 {
        let b = 1u64 << sq;
        let mut attacks = 0u64;
        attacks |= (b & NOT_FILE_H) << 17;
        attacks |= (b & NOT_FILE_A) << 15;
        attacks |= (b & NOT_FILE_GH) << 10;
        attacks |= (b & NOT_FILE_AB) << 6;
        attacks |= (b & NOT_FILE_A) >> 17;
        attacks |= (b & NOT_FILE_H) >> 15;
        attacks |= (b & NOT_FILE_AB) >> 10;
        attacks |= (b & NOT_FILE_GH) >> 6;
        table[sq] = attacks;
        sq += 1;
    }
    table
};

/// Precomputed king attack bitboards for each square.
pub const KING_ATTACKS: [Bitboard; 64] = {
    let mut table = [0u64; 64];
    let mut sq = 0;
    while sq < 64 {
        let b = 1u64 << sq;
        let mut attacks = 0u64;
        attacks |= b << 8;
        attacks |= b >> 8;
        attacks |= (b & NOT_FILE_H) << 1;
        attacks |= (b & NOT_FILE_A) >> 1;
        attacks |= (b & NOT_FILE_H) << 9;
        attacks |= (b & NOT_FILE_A) << 7;
        attacks |= (b & NOT_FILE_A) >> 9;
        attacks |= (b & NOT_FILE_H) >> 7;
        table[sq] = attacks;
        sq += 1;
    }
    table
};

/// Pawn attack bitboards indexed by `[color][square]` (0 = White, 1 = Black).
pub const PAWN_ATTACKS: [[Bitboard; 64]; 2] = {
    let mut table = [[0u64; 64]; 2];
    let mut sq = 0;
    while sq < 64 {
        let b = 1u64 << sq;
        table[0][sq] = ((b & NOT_FILE_A) << 7) | ((b & NOT_FILE_H) << 9);
        table[1][sq] = ((b & NOT_FILE_H) >> 7) | ((b & NOT_FILE_A) >> 9);
        sq += 1;
    }
    table
};
