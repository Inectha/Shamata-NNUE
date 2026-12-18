//! Deterministic compile-time Zobrist hash keys for incremental board hashing.

use crate::types::{Color, Piece};

const fn splitmix64(mut x: u64) -> (u64, u64) {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (x, z ^ (z >> 31))
}

pub struct ZobristKeys {
    pub piece: [[[u64; 64]; 6]; 2],
    pub side: u64,
    pub castling: [u64; 16],
    pub ep_file: [u64; 8],
}

const fn generate_keys() -> ZobristKeys {
    let mut state = 0x5A48_414D_4154_4101u64; // "SHAMATA\x01"
    let mut piece = [[[0u64; 64]; 6]; 2];
    let mut c = 0;
    while c < 2 {
        let mut p = 0;
        while p < 6 {
            let mut sq = 0;
            while sq < 64 {
                let (ns, val) = splitmix64(state);
                state = ns;
                piece[c][p][sq] = val;
                sq += 1;
            }
            p += 1;
        }
        c += 1;
    }

    let (ns, side) = splitmix64(state);
    state = ns;

    let mut castling = [0u64; 16];
    let mut i = 0;
    while i < 16 {
        let (ns, val) = splitmix64(state);
        state = ns;
        castling[i] = val;
        i += 1;
    }

    let mut ep_file = [0u64; 8];
    let mut f = 0;
    while f < 8 {
        let (ns, val) = splitmix64(state);
        state = ns;
        ep_file[f] = val;
        f += 1;
    }

    ZobristKeys {
        piece,
        side,
        castling,
        ep_file,
    }
}

pub static ZOBRIST: ZobristKeys = generate_keys();

#[inline(always)]
pub fn piece_key(color: Color, piece: Piece, sq: u8) -> u64 {
    ZOBRIST.piece[color.index()][piece.index()][sq as usize]
}
