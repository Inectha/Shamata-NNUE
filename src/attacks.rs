//! O(1) Plain Magic Bitboards for Rook, Bishop, and Queen sliding attacks.
//! Tables are deterministically generated and verified once on first access via OnceLock.

use std::sync::OnceLock;

use crate::bitboard::{file_of, rank_of, Bitboard};

struct MagicEntry {
    mask: Bitboard,
    magic: u64,
    shift: u32,
    offset: usize,
}

const ROOK_TABLE_SIZE: usize = 102_400;
const BISHOP_TABLE_SIZE: usize = 5_248;

struct MagicTables {
    rook_entries: [MagicEntry; 64],
    bishop_entries: [MagicEntry; 64],
    rook_attacks: [Bitboard; ROOK_TABLE_SIZE],
    bishop_attacks: [Bitboard; BISHOP_TABLE_SIZE],
}

static MAGICS: OnceLock<&'static MagicTables> = OnceLock::new();

#[inline(always)]
fn tables() -> &'static MagicTables {
    MAGICS.get_or_init(|| Box::leak(init_magic_tables()))
}

/// Optional explicit warm-up (called once at engine startup so first move has zero init latency).
pub fn init_attacks() {
    let _ = tables();
}

#[inline(always)]
pub fn rook_attacks(sq: u8, occ: Bitboard) -> Bitboard {
    debug_assert!(sq < 64);
    let t = tables();
    // SAFETY: `sq < 64` is masked with `& 63`; `e.offset + idx` is bounded by `init_magic_tables`.
    unsafe {
        let e = t.rook_entries.get_unchecked((sq & 63) as usize);
        let idx = (((occ & e.mask).wrapping_mul(e.magic)) >> e.shift) as usize;
        *t.rook_attacks.get_unchecked(e.offset + idx)
    }
}

#[inline(always)]
pub fn bishop_attacks(sq: u8, occ: Bitboard) -> Bitboard {
    debug_assert!(sq < 64);
    let t = tables();
    // SAFETY: `sq < 64` is masked with `& 63`; `e.offset + idx` is bounded by `init_magic_tables`.
    unsafe {
        let e = t.bishop_entries.get_unchecked((sq & 63) as usize);
        let idx = (((occ & e.mask).wrapping_mul(e.magic)) >> e.shift) as usize;
        *t.bishop_attacks.get_unchecked(e.offset + idx)
    }
}

#[inline(always)]
pub fn queen_attacks(sq: u8, occ: Bitboard) -> Bitboard {
    rook_attacks(sq, occ) | bishop_attacks(sq, occ)
}

fn rook_mask(sq: u8) -> Bitboard {
    let r = rank_of(sq) as i32;
    let f = file_of(sq) as i32;
    let mut mask = 0u64;
    for rr in (r + 1)..7 {
        mask |= 1u64 << (rr * 8 + f);
    }
    for rr in 1..r {
        mask |= 1u64 << (rr * 8 + f);
    }
    for ff in (f + 1)..7 {
        mask |= 1u64 << (r * 8 + ff);
    }
    for ff in 1..f {
        mask |= 1u64 << (r * 8 + ff);
    }
    mask
}

fn bishop_mask(sq: u8) -> Bitboard {
    let r = rank_of(sq) as i32;
    let f = file_of(sq) as i32;
    let mut mask = 0u64;
    let dirs = [(1, 1), (1, -1), (-1, 1), (-1, -1)];
    for (dr, df) in dirs {
        let mut rr = r + dr;
        let mut ff = f + df;
        while rr > 0 && rr < 7 && ff > 0 && ff < 7 {
            mask |= 1u64 << (rr * 8 + ff);
            rr += dr;
            ff += df;
        }
    }
    mask
}

fn rook_attacks_slow(sq: u8, occ: Bitboard) -> Bitboard {
    let r = rank_of(sq) as i32;
    let f = file_of(sq) as i32;
    let mut att = 0u64;
    for (dr, df) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        let mut rr = r + dr;
        let mut ff = f + df;
        while (0..8).contains(&rr) && (0..8).contains(&ff) {
            let b = 1u64 << (rr * 8 + ff);
            att |= b;
            if (occ & b) != 0 {
                break;
            }
            rr += dr;
            ff += df;
        }
    }
    att
}

fn bishop_attacks_slow(sq: u8, occ: Bitboard) -> Bitboard {
    let r = rank_of(sq) as i32;
    let f = file_of(sq) as i32;
    let mut att = 0u64;
    for (dr, df) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
        let mut rr = r + dr;
        let mut ff = f + df;
        while (0..8).contains(&rr) && (0..8).contains(&ff) {
            let b = 1u64 << (rr * 8 + ff);
            att |= b;
            if (occ & b) != 0 {
                break;
            }
            rr += dr;
            ff += df;
        }
    }
    att
}

struct Rng(u64);

impl Rng {
    #[inline(always)]
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    #[inline(always)]
    fn sparse_magic(&mut self) -> u64 {
        self.next_u64() & self.next_u64() & self.next_u64()
    }
}

fn find_magic(
    sq: u8,
    is_rook: bool,
    rng: &mut Rng,
    attack_storage: &mut Vec<Bitboard>,
) -> MagicEntry {
    let mask = if is_rook {
        rook_mask(sq)
    } else {
        bishop_mask(sq)
    };
    let bits = mask.count_ones();
    let shift = 64 - bits;
    let size = 1usize << bits;

    // Enumerate all occupancy subsets of `mask` using Carry-Rippler trick
    let mut occupancies = Vec::with_capacity(size);
    let mut attacks = Vec::with_capacity(size);
    let mut sub = 0u64;
    loop {
        occupancies.push(sub);
        attacks.push(if is_rook {
            rook_attacks_slow(sq, sub)
        } else {
            bishop_attacks_slow(sq, sub)
        });
        sub = sub.wrapping_sub(mask) & mask;
        if sub == 0 {
            break;
        }
    }

    let mut used = vec![0u64; size];
    let mut epoch = vec![0u32; size];
    let mut cur_epoch = 0u32;

    loop {
        let magic = rng.sparse_magic();
        if (mask.wrapping_mul(magic) & 0xFF00_0000_0000_0000).count_ones() < 6 {
            continue;
        }
        cur_epoch = cur_epoch.wrapping_add(1);
        if cur_epoch == 0 {
            epoch.fill(0);
            cur_epoch = 1;
        }

        let mut collision = false;
        for i in 0..size {
            let idx = (occupancies[i].wrapping_mul(magic) >> shift) as usize;
            if epoch[idx] != cur_epoch {
                epoch[idx] = cur_epoch;
                used[idx] = attacks[i];
            } else if used[idx] != attacks[i] {
                collision = true;
                break;
            }
        }

        if !collision {
            let offset = attack_storage.len();
            attack_storage.extend_from_slice(&used);
            return MagicEntry {
                mask,
                magic,
                shift,
                offset,
            };
        }
    }
}

fn init_magic_tables() -> Box<MagicTables> {
    let mut rng = Rng(0x5A48_414D_4154_4166);
    let mut rook_vec = Vec::with_capacity(ROOK_TABLE_SIZE);
    let mut bishop_vec = Vec::with_capacity(BISHOP_TABLE_SIZE);

    let rook_entries: [MagicEntry; 64] =
        std::array::from_fn(|sq| find_magic(sq as u8, true, &mut rng, &mut rook_vec));
    let bishop_entries: [MagicEntry; 64] =
        std::array::from_fn(|sq| find_magic(sq as u8, false, &mut rng, &mut bishop_vec));

    assert!(rook_vec.len() <= ROOK_TABLE_SIZE);
    assert!(bishop_vec.len() <= BISHOP_TABLE_SIZE);

    let layout = std::alloc::Layout::new::<MagicTables>();
    // SAFETY: `MagicTables` is POD integer/array fields; zero-initialization is valid.
    let mut boxed = unsafe {
        let ptr = std::alloc::alloc_zeroed(layout) as *mut MagicTables;
        if ptr.is_null() {
            std::alloc::handle_alloc_error(layout);
        }
        Box::from_raw(ptr)
    };
    boxed.rook_entries = rook_entries;
    boxed.bishop_entries = bishop_entries;
    boxed.rook_attacks[..rook_vec.len()].copy_from_slice(&rook_vec);
    boxed.bishop_attacks[..bishop_vec.len()].copy_from_slice(&bishop_vec);
    boxed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn magic_bitboards_match_slow_rays() {
        let mut rng = Rng(0x1234_5678_9ABC_DEF0);
        for sq in 0..64u8 {
            for _ in 0..32 {
                let occ = rng.next_u64();
                assert_eq!(rook_attacks(sq, occ), rook_attacks_slow(sq, occ));
                assert_eq!(bishop_attacks(sq, occ), bishop_attacks_slow(sq, occ));
            }
        }
    }
}
