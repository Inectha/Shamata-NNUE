//! Lock-free thread-safe Transposition Table using atomic XOR verification
//! for Lazy SMP multi-core search.

use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};

use crate::types::Move;

pub const TT_NONE: u8 = 0;
pub const TT_EXACT: u8 = 1;
pub const TT_LOWER: u8 = 2;
pub const TT_UPPER: u8 = 3;

pub const MATE_SCORE: i32 = 29_000;
pub const MATE_THRESHOLD: i32 = 28_000;

#[allow(dead_code)]
#[derive(Copy, Clone, Default, Debug)]
pub struct TtEntry {
    pub key: u64,
    pub mv: u16,
    pub score: i16,
    pub depth: u8,
    pub flag: u8,
    pub tt_pv: bool,
}

struct AtomicTtSlot {
    key_xor_data: AtomicU64,
    data: AtomicU64,
}

impl AtomicTtSlot {
    fn new() -> Self {
        Self {
            key_xor_data: AtomicU64::new(0),
            data: AtomicU64::new(0),
        }
    }
}

#[inline(always)]
fn pack_data(mv: u16, score: i16, depth: u8, flag: u8, age: u8, tt_pv: bool) -> u64 {
    (mv as u64)
        | (((score as u16) as u64) << 16)
        | ((depth as u64) << 32)
        | ((flag as u64) << 40)
        | ((age as u64) << 48)
        | (u64::from(tt_pv) << 56)
}

#[inline(always)]
fn unpack_data(data: u64) -> (u16, i16, u8, u8, u8, bool) {
    let mv = (data & 0xFFFF) as u16;
    let score = ((data >> 16) & 0xFFFF) as u16 as i16;
    let depth = ((data >> 32) & 0xFF) as u8;
    let flag = ((data >> 40) & 0xFF) as u8;
    let age = ((data >> 48) & 0xFF) as u8;
    let tt_pv = ((data >> 56) & 1) != 0;
    (mv, score, depth, flag, age, tt_pv)
}

const BUCKET_SIZE: usize = 4;

#[repr(align(64))]
struct TtBucket {
    slots: [AtomicTtSlot; BUCKET_SIZE],
}

impl TtBucket {
    fn new() -> Self {
        Self {
            slots: [
                AtomicTtSlot::new(),
                AtomicTtSlot::new(),
                AtomicTtSlot::new(),
                AtomicTtSlot::new(),
            ],
        }
    }
}

pub struct TranspositionTable {
    buckets: Vec<TtBucket>,
    mask: usize,
    generation: AtomicU8,
}

impl TranspositionTable {
    pub fn new(mb: usize) -> Self {
        let bytes = mb.clamp(1, 16384) * 1024 * 1024;
        let bucket_size = std::mem::size_of::<TtBucket>().max(64);
        let raw_count = (bytes / bucket_size).max(256);
        let count =
            raw_count.next_power_of_two() >> if raw_count.is_power_of_two() { 0 } else { 1 };
        let mut buckets = Vec::with_capacity(count);
        for _ in 0..count {
            buckets.push(TtBucket::new());
        }
        Self {
            buckets,
            mask: count - 1,
            generation: AtomicU8::new(1),
        }
    }

    pub fn new_search(&self) {
        self.generation.fetch_add(1, Ordering::Relaxed);
    }

    pub fn clear(&self) {
        for bucket in &self.buckets {
            for slot in &bucket.slots {
                slot.key_xor_data.store(0, Ordering::Relaxed);
                slot.data.store(0, Ordering::Relaxed);
            }
        }
        self.generation.store(1, Ordering::Relaxed);
    }

    #[inline(always)]
    pub fn prefetch(&self, key: u64) {
        #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
        unsafe {
            #[cfg(target_arch = "x86")]
            use std::arch::x86::{_mm_prefetch, _MM_HINT_T0};
            #[cfg(target_arch = "x86_64")]
            use std::arch::x86_64::{_mm_prefetch, _MM_HINT_T0};
            let idx = (key as usize) & self.mask;
            let ptr = self.buckets.as_ptr().add(idx) as *const i8;
            _mm_prefetch(ptr, _MM_HINT_T0);
        }
        #[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
        {
            let _ = key;
        }
    }

    #[inline(always)]
    pub fn probe(&self, key: u64) -> Option<TtEntry> {
        let idx = (key as usize) & self.mask;
        let bucket = &self.buckets[idx];
        for slot in &bucket.slots {
            let data = slot.data.load(Ordering::Relaxed);
            let key_xor = slot.key_xor_data.load(Ordering::Relaxed);
            if (key_xor ^ data) == key {
                let (mv, score, depth, flag, _, tt_pv) = unpack_data(data);
                if flag != TT_NONE {
                    return Some(TtEntry {
                        key,
                        mv,
                        score,
                        depth,
                        flag,
                        tt_pv,
                    });
                }
            }
        }
        None
    }

    #[inline(always)]
    pub fn store(&self, key: u64, depth: u8, score: i32, flag: u8, mv: Move, ply: i32) {
        self.store_pv(key, depth, score, flag, mv, ply, false);
    }

    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    pub fn store_pv(
        &self,
        key: u64,
        depth: u8,
        score: i32,
        flag: u8,
        mv: Move,
        ply: i32,
        tt_pv: bool,
    ) {
        let idx = (key as usize) & self.mask;
        let bucket = &self.buckets[idx];
        let cur_gen = self.generation.load(Ordering::Relaxed);

        let mut replace_idx = 0usize;
        let mut empty_idx: Option<usize> = None;
        let mut worst_priority = i32::MAX;
        let mut preserved_mv = 0u16;
        let mut preserved_pv = false;
        let mut found_same_key = false;
        let mut matched_old_data = 0u64;

        for (i, slot) in bucket.slots.iter().enumerate() {
            let old_data = slot.data.load(Ordering::Relaxed);
            let old_key_xor = slot.key_xor_data.load(Ordering::Relaxed);
            let old_key = old_key_xor ^ old_data;
            let (old_mv, _, old_depth, old_flag, old_gen, old_pv) = unpack_data(old_data);

            if old_flag == TT_NONE {
                if empty_idx.is_none() {
                    empty_idx = Some(i);
                }
                continue;
            }

            if old_key == key {
                // Same position: only overwrite if newer gen, exact, or competitive depth
                if old_gen != cur_gen || depth + 2 >= old_depth || flag == TT_EXACT {
                    replace_idx = i;
                    preserved_mv = old_mv;
                    preserved_pv = old_pv;
                    found_same_key = true;
                    matched_old_data = old_data;
                    break;
                } else {
                    return;
                }
            }

            // Different position: compute retention priority (stale gen penalized heavily)
            let age_diff = cur_gen.wrapping_sub(old_gen) as i32;
            let priority = (old_depth as i32) - age_diff * 8;
            if priority < worst_priority {
                worst_priority = priority;
                replace_idx = i;
            }
        }

        if !found_same_key {
            if let Some(ei) = empty_idx {
                replace_idx = ei;
            } else if depth == 0 && worst_priority > 0 {
                // Never let a depth-0 QSearch entry evict a deep same-generation PVS entry
                return;
            }
        }

        let best_mv = if mv != Move::NONE { mv.0 } else { preserved_mv };
        let final_pv = tt_pv || (found_same_key && preserved_pv);
        let new_data = pack_data(
            best_mv,
            score_to_tt(score, ply) as i16,
            depth,
            flag,
            cur_gen,
            final_pv,
        );
        if found_same_key && matched_old_data == new_data {
            // Identical entry already stored: skip both atomic stores to avoid
            // redundant MESI RFO cache-line ping-pong across Lazy SMP threads.
            return;
        }
        let slot = &bucket.slots[replace_idx];
        slot.key_xor_data.store(key ^ new_data, Ordering::Relaxed);
        slot.data.store(new_data, Ordering::Relaxed);
    }

    pub fn hashfull_permille(&self) -> usize {
        let sample_buckets = self.buckets.len().min(250);
        let mut used = 0;
        let cur_gen = self.generation.load(Ordering::Relaxed);
        for bucket in &self.buckets[..sample_buckets] {
            for slot in &bucket.slots {
                let data = slot.data.load(Ordering::Relaxed);
                let (_, _, _, flag, gen, _) = unpack_data(data);
                if flag != TT_NONE && gen == cur_gen {
                    used += 1;
                }
            }
        }
        let total_slots = (sample_buckets * BUCKET_SIZE).max(1);
        (used * 1000) / total_slots
    }
}

#[inline(always)]
pub fn score_to_tt(score: i32, ply: i32) -> i32 {
    if score > MATE_THRESHOLD {
        score + ply
    } else if score < -MATE_THRESHOLD {
        score - ply
    } else {
        score
    }
}

#[inline(always)]
pub fn score_from_tt(score: i32, ply: i32) -> i32 {
    if score > MATE_THRESHOLD {
        score - ply
    } else if score < -MATE_THRESHOLD {
        score + ply
    } else {
        score
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_store_preserves_exact_entry() {
        let tt = TranspositionTable::new(1);
        let key = 0x1234_5678_9abc_def0;
        let mv = Move::new(12, 28, Move::FLAG_QUIET);

        tt.store(key, 6, 42, TT_EXACT, mv, 3);
        let first = tt.probe(key).expect("entry stored");

        // Storing the exact same entry again takes the duplicate-skip fast path
        tt.store(key, 6, 42, TT_EXACT, mv, 3);
        let second = tt.probe(key).expect("entry preserved");

        assert_eq!(first.mv, second.mv);
        assert_eq!(first.score, second.score);
        assert_eq!(first.depth, second.depth);
        assert_eq!(first.flag, second.flag);
        assert_eq!(second.mv, mv.0);
        assert_eq!(second.score, 42);
    }

    #[test]
    fn tt_pv_bit56_roundtrips_and_is_preserved() {
        let tt = TranspositionTable::new(1);
        let key = 0xCAFE_BABE_1234_5678;
        let mv = Move::new(12, 28, Move::FLAG_QUIET);

        tt.store_pv(key, 8, 77, TT_EXACT, mv, 2, true);
        let e1 = tt.probe(key).expect("entry stored with tt_pv");
        assert!(e1.tt_pv);
        assert_eq!(e1.depth, 8);
        assert_eq!(e1.score, 77);
        assert_eq!(e1.flag, TT_EXACT);
        assert_eq!(e1.mv, mv.0);

        // Deeper non-PV overwrite preserves tt_pv=true flag
        tt.store_pv(key, 10, 88, TT_LOWER, mv, 2, false);
        let e2 = tt.probe(key).expect("entry overwritten");
        assert!(e2.tt_pv, "tt_pv bit56 must persist across same-key update");
        assert_eq!(e2.depth, 10);
        assert_eq!(e2.score, 88);
        assert_eq!(e2.flag, TT_LOWER);
    }
}
