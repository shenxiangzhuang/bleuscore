use crate::tokenizer::{
    for_each_token_13a_normalized, normalize_13a_slow, try_for_each_token_13a,
    try_for_each_token_13a_while,
};
use ahash::AHashMap;
#[cfg(feature = "parallel")]
use rayon::prelude::*;
use std::cell::RefCell;
use std::cmp::{max, min};
use std::fmt;
use std::str::FromStr;

#[cfg(feature = "parallel")]
const PARALLEL_THRESHOLD: usize = 64;

const FAST_MAX_ORDER: usize = 4;
const FAST_MAX_TOKENS: usize = 64;
const NONE_POS: u8 = u8::MAX;

/// Maximum supported n-gram order for BLEU computation.
pub const MAX_ORDER: usize = 1024;

/// Errors returned when BLEU input invariants are violated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BleuError {
    EmptyInput,
    LengthMismatch {
        references: usize,
        predictions: usize,
    },
    EmptyReferences {
        index: usize,
    },
    ZeroMaxOrder,
    MaxOrderTooLarge {
        max_order: usize,
        max_supported: usize,
    },
    InvalidRefLenMethod(String),
}

impl fmt::Display for BleuError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "references and predictions must not be empty"),
            Self::LengthMismatch {
                references,
                predictions,
            } => write!(
                f,
                "references length ({references}) does not match predictions length ({predictions})"
            ),
            Self::EmptyReferences { index } => {
                write!(f, "references[{index}] must contain at least one reference")
            }
            Self::ZeroMaxOrder => write!(f, "max_order must be >= 1"),
            Self::MaxOrderTooLarge {
                max_order,
                max_supported,
            } => write!(
                f,
                "max_order ({max_order}) exceeds maximum supported order ({max_supported})"
            ),
            Self::InvalidRefLenMethod(other) => write!(
                f,
                "Unknown ref_len_method {other:?}. Valid values: \"shortest\", \"hf\", \"closest\", \"sacrebleu\"."
            ),
        }
    }
}

impl std::error::Error for BleuError {}

/// Method for selecting the effective reference length in multi-reference BLEU.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RefLenMethod {
    #[default]
    Shortest,
    Closest,
}

impl FromStr for RefLenMethod {
    type Err = BleuError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "shortest" | "hf" => Ok(Self::Shortest),
            "closest" | "sacrebleu" => Ok(Self::Closest),
            other => Err(BleuError::InvalidRefLenMethod(other.to_owned())),
        }
    }
}

/// The BLEU score data struct.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct BleuScore {
    pub bleu: f64,
    pub precisions: Vec<f64>,
    pub brevity_penalty: f64,
    pub length_ratio: f64,
    pub translation_length: usize,
    pub reference_length: usize,
}

#[derive(Debug, Clone, Copy, Default)]
struct FastStat {
    translation_length: usize,
    reference_length: usize,
    possible: [usize; FAST_MAX_ORDER],
    matches: [usize; FAST_MAX_ORDER],
}

#[cfg(feature = "parallel")]
impl FastStat {
    #[inline]
    fn merge(mut self, other: Self) -> Self {
        self.translation_length += other.translation_length;
        self.reference_length += other.reference_length;
        for i in 0..FAST_MAX_ORDER {
            self.possible[i] += other.possible[i];
            self.matches[i] += other.matches[i];
        }
        self
    }
}

#[derive(Debug, Clone)]
struct Stat {
    translation_length: usize,
    reference_length: usize,
    possible_matches_by_order: Vec<usize>,
    matches_by_order: Vec<usize>,
}

impl Stat {
    fn new(max_order: usize) -> Self {
        Self {
            translation_length: 0,
            reference_length: 0,
            possible_matches_by_order: vec![0; max_order],
            matches_by_order: vec![0; max_order],
        }
    }

    #[cfg(feature = "parallel")]
    fn merge(mut self, other: Self) -> Self {
        self.translation_length += other.translation_length;
        self.reference_length += other.reference_length;
        for (a, b) in self
            .possible_matches_by_order
            .iter_mut()
            .zip(other.possible_matches_by_order)
        {
            *a += b;
        }
        for (a, b) in self.matches_by_order.iter_mut().zip(other.matches_by_order) {
            *a += b;
        }
        self
    }
}

#[inline(always)]
fn pack_inline_16(bytes: &[u8]) -> (u64, u64) {
    let len = bytes.len();
    if len >= 8 {
        let lo = u64::from_ne_bytes(bytes[0..8].try_into().unwrap());
        let hi = u64::from_ne_bytes(bytes[len - 8..len].try_into().unwrap());
        (lo, hi)
    } else if len >= 4 {
        let lo = u32::from_ne_bytes(bytes[0..4].try_into().unwrap()) as u64;
        let hi = u32::from_ne_bytes(bytes[len - 4..len].try_into().unwrap()) as u64;
        (lo | (hi << 32), 0)
    } else {
        let lo =
            (bytes[0] as u64) | ((bytes[len >> 1] as u64) << 8) | ((bytes[len - 1] as u64) << 16);
        (lo, 0)
    }
}

#[inline(always)]
fn hash_inline_16(lo: u64, hi: u64, len: usize) -> usize {
    ((lo ^ hi.rotate_left(7) ^ ((len as u64) << 56)).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 57)
        as usize
}

#[inline]
fn hash_long_bytes(bytes: &[u8]) -> u64 {
    const K: u64 = 0x517c_c1b7_2722_0a95;
    let len = bytes.len();
    let mut h = (len as u64).wrapping_mul(K);
    let (chunks, _) = bytes.as_chunks::<8>();
    for &chunk in chunks {
        let w = u64::from_ne_bytes(chunk);
        h = (h.rotate_left(5) ^ w).wrapping_mul(K);
    }
    let tail = u64::from_ne_bytes(bytes[len - 8..len].try_into().unwrap());
    h = (h.rotate_left(5) ^ tail).wrapping_mul(K);
    h ^ (h >> 32)
}

#[derive(Clone, Copy, Default)]
struct InternSlot {
    lo: u64,
    hi: u64,
    gen: u32,
    len: u16,
    id: u8,
    _pad: u8,
}

const INTERN_CAP: usize = 128;
const INTERN_MASK: usize = INTERN_CAP - 1;

struct Scratch {
    hyp_norm: String,
    ref_norm: String,
    intern_gen: u32,
    intern_table: [InternSlot; INTERN_CAP],
    hyp_ids: [u8; FAST_MAX_TOKENS],
    next_pos: [u8; FAST_MAX_TOKENS],
    head: [u8; FAST_MAX_TOKENS + 1],
    long_buf: Vec<u8>,
}

impl Scratch {
    fn new() -> Self {
        Self {
            hyp_norm: String::new(),
            ref_norm: String::new(),
            intern_gen: 0,
            intern_table: [InternSlot::default(); INTERN_CAP],
            hyp_ids: [0; FAST_MAX_TOKENS],
            next_pos: [NONE_POS; FAST_MAX_TOKENS],
            head: [NONE_POS; FAST_MAX_TOKENS + 1],
            long_buf: Vec::with_capacity(64),
        }
    }

    #[inline(always)]
    fn next_gen(&mut self) -> u32 {
        if self.intern_gen == u32::MAX {
            for s in &mut self.intern_table {
                s.gen = 0;
            }
            self.intern_gen = 1;
        } else {
            self.intern_gen += 1;
        }
        self.long_buf.clear();
        self.intern_gen
    }

    #[inline(always)]
    fn intern_token(&mut self, tok: &[u8], gen: u32, num_unique: &mut usize) -> Option<(u8, bool)> {
        let len = tok.len();
        if len > u16::MAX as usize {
            return None;
        }
        if len <= 16 {
            let (lo, hi) = pack_inline_16(tok);
            let mut idx = hash_inline_16(lo, hi, len);
            loop {
                let slot = &self.intern_table[idx];
                if slot.gen != gen {
                    let id = (*num_unique + 1) as u8;
                    *num_unique += 1;
                    self.intern_table[idx] = InternSlot {
                        lo,
                        hi,
                        gen,
                        len: len as u16,
                        id,
                        _pad: 0,
                    };
                    return Some((id, true));
                }
                if slot.lo == lo && slot.hi == hi && slot.len as usize == len {
                    return Some((slot.id, false));
                }
                idx = (idx + 1) & INTERN_MASK;
            }
        } else {
            let hash = hash_long_bytes(tok);
            let mut idx = (hash as usize) & INTERN_MASK;
            loop {
                let slot = &self.intern_table[idx];
                if slot.gen != gen {
                    let off = self.long_buf.len() as u64;
                    self.long_buf.extend_from_slice(tok);
                    let id = (*num_unique + 1) as u8;
                    *num_unique += 1;
                    self.intern_table[idx] = InternSlot {
                        lo: hash,
                        hi: off,
                        gen,
                        len: len as u16,
                        id,
                        _pad: 0,
                    };
                    return Some((id, true));
                }
                if slot.len as usize == len && slot.lo == hash {
                    let off = slot.hi as usize;
                    if &self.long_buf[off..off + len] == tok {
                        return Some((slot.id, false));
                    }
                }
                idx = (idx + 1) & INTERN_MASK;
            }
        }
    }

    #[inline(always)]
    fn lookup_token(&self, tok: &[u8], gen: u32) -> u8 {
        let len = tok.len();
        if len <= 16 {
            let (lo, hi) = pack_inline_16(tok);
            let mut idx = hash_inline_16(lo, hi, len);
            loop {
                let slot = &self.intern_table[idx];
                if slot.gen != gen {
                    return 0;
                }
                if slot.lo == lo && slot.hi == hi && slot.len as usize == len {
                    return slot.id;
                }
                idx = (idx + 1) & INTERN_MASK;
            }
        } else {
            let hash = hash_long_bytes(tok);
            let mut idx = (hash as usize) & INTERN_MASK;
            loop {
                let slot = &self.intern_table[idx];
                if slot.gen != gen {
                    return 0;
                }
                if slot.len as usize == len && slot.lo == hash {
                    let off = slot.hi as usize;
                    if &self.long_buf[off..off + len] == tok {
                        return slot.id;
                    }
                }
                idx = (idx + 1) & INTERN_MASK;
            }
        }
    }
}

thread_local! {
    static SCRATCH: RefCell<Scratch> = RefCell::new(Scratch::new());
}

#[inline]
fn update_ref_len(
    ref_len_method: RefLenMethod,
    hyp_len: usize,
    best_ref_len: &mut usize,
    ref_len: usize,
) {
    match ref_len_method {
        RefLenMethod::Shortest => {
            if ref_len < *best_ref_len {
                *best_ref_len = ref_len;
            }
        }
        RefLenMethod::Closest => {
            if (hyp_len.abs_diff(ref_len), ref_len)
                < (hyp_len.abs_diff(*best_ref_len), *best_ref_len)
            {
                *best_ref_len = ref_len;
            }
        }
    }
}

fn score_pair_fast(
    scratch: &mut Scratch,
    references: &[String],
    translation: &str,
    max_order: usize,
    ref_len_method: RefLenMethod,
    stat: &mut FastStat,
) -> bool {
    let gen = scratch.next_gen();
    let mut hyp_len = 0usize;
    let mut num_unique = 0usize;

    let hyp_ok = try_for_each_token_13a_while(translation, |tok| {
        if hyp_len >= FAST_MAX_TOKENS {
            return false;
        }
        let Some((id, is_new)) = scratch.intern_token(tok.as_bytes(), gen, &mut num_unique) else {
            return false;
        };
        let pos = hyp_len as u8;
        scratch.hyp_ids[hyp_len] = id;
        scratch.next_pos[hyp_len] = if is_new {
            NONE_POS
        } else {
            scratch.head[id as usize]
        };
        scratch.head[id as usize] = pos;
        hyp_len += 1;
        true
    });
    if !hyp_ok {
        return false;
    }

    let mut max_used1 = 0u64;
    let mut max_used2 = 0u64;
    let mut max_used3 = 0u64;
    let mut max_used4 = 0u64;
    let mut best_ref_len = usize::MAX;

    for reference in references {
        let mut cur_used1 = 0u64;
        let mut cur_used2 = 0u64;
        let mut cur_used3 = 0u64;
        let mut cur_used4 = 0u64;
        let mut ref_len = 0usize;
        let mut prev1 = 0u8;
        let mut prev2 = 0u8;
        let mut prev3 = 0u8;
        let mut streak = 0usize;

        let ok = try_for_each_token_13a(reference, |tok| {
            ref_len += 1;
            if hyp_len == 0 {
                return;
            }
            let cur = scratch.lookup_token(tok.as_bytes(), gen);
            if cur == 0 {
                streak = 0;
                return;
            }

            let mut need: u8 = 1;
            if max_order >= 2 && streak >= 1 {
                need |= 2;
                if max_order >= 3 && streak >= 2 {
                    need |= 4;
                    if max_order >= 4 && streak >= 3 {
                        need |= 8;
                    }
                }
            }

            let mut p = scratch.head[cur as usize];
            while p != NONE_POS && need != 0 {
                let pu = p as usize;
                let bit = 1u64 << pu;
                if (need & 1) != 0 && (cur_used1 & bit) == 0 {
                    cur_used1 |= bit;
                    need &= !1;
                }
                if (need & 14) != 0 && pu >= 1 && scratch.hyp_ids[pu - 1] == prev1 {
                    if (need & 2) != 0 && (cur_used2 & bit) == 0 {
                        cur_used2 |= bit;
                        need &= !2;
                    }
                    if (need & 12) != 0 && pu >= 2 && scratch.hyp_ids[pu - 2] == prev2 {
                        if (need & 4) != 0 && (cur_used3 & bit) == 0 {
                            cur_used3 |= bit;
                            need &= !4;
                        }
                        if (need & 8) != 0
                            && pu >= 3
                            && scratch.hyp_ids[pu - 3] == prev3
                            && (cur_used4 & bit) == 0
                        {
                            cur_used4 |= bit;
                            need &= !8;
                        }
                    }
                }
                p = scratch.next_pos[pu];
            }

            prev3 = prev2;
            prev2 = prev1;
            prev1 = cur;
            streak += 1;
        });
        if !ok {
            return false;
        }

        max_used1 |= cur_used1;
        max_used2 |= cur_used2;
        max_used3 |= cur_used3;
        max_used4 |= cur_used4;
        update_ref_len(ref_len_method, hyp_len, &mut best_ref_len, ref_len);
    }

    stat.translation_length += hyp_len;
    stat.reference_length += best_ref_len;
    let matches = [
        max_used1.count_ones() as usize,
        max_used2.count_ones() as usize,
        max_used3.count_ones() as usize,
        max_used4.count_ones() as usize,
    ];
    for (order, &m) in matches.iter().enumerate().take(max_order) {
        stat.possible[order] += hyp_len.saturating_sub(order);
        stat.matches[order] += m;
    }
    true
}

fn score_pair_general(
    scratch: &mut Scratch,
    references: &[String],
    translation: &str,
    max_order: usize,
    ref_len_method: RefLenMethod,
    stat: &mut Stat,
) {
    let mut hyp_ids: Vec<u32> = Vec::new();
    let mut vocab: AHashMap<&str, u32> = AHashMap::new();
    let hyp_ok = try_for_each_token_13a(translation, |tok| {
        let next_id = vocab.len() as u32 + 1;
        let id = *vocab.entry(tok).or_insert(next_id);
        hyp_ids.push(id);
    });
    if !hyp_ok {
        vocab.clear();
        hyp_ids.clear();
        normalize_13a_slow(translation, &mut scratch.hyp_norm);
        for_each_token_13a_normalized(&scratch.hyp_norm, |tok| {
            let next_id = vocab.len() as u32 + 1;
            let id = *vocab.entry(tok).or_insert(next_id);
            hyp_ids.push(id);
        });
    }

    let hyp_len = hyp_ids.len();
    stat.translation_length += hyp_len;
    for (order, slot) in stat
        .possible_matches_by_order
        .iter_mut()
        .enumerate()
        .take(max_order)
    {
        *slot += hyp_len.saturating_sub(order);
    }

    let effective_max = min(max_order, hyp_len);
    let mut hyp_ngrams: AHashMap<&[u32], usize> = AHashMap::new();
    for order in 1..=effective_max {
        for start in 0..=hyp_len - order {
            *hyp_ngrams
                .entry(&hyp_ids[start..start + order])
                .or_insert(0) += 1;
        }
    }

    let mut ref_ids: Vec<u32> = Vec::new();
    if references.len() == 1 {
        let reference = &references[0];
        if !try_for_each_token_13a(reference, |tok| {
            ref_ids.push(vocab.get(tok).copied().unwrap_or(0));
        }) {
            ref_ids.clear();
            normalize_13a_slow(reference, &mut scratch.ref_norm);
            for_each_token_13a_normalized(&scratch.ref_norm, |tok| {
                ref_ids.push(vocab.get(tok).copied().unwrap_or(0));
            });
        }
        let ref_max = min(effective_max, ref_ids.len());
        for order in 1..=ref_max {
            for start in 0..=ref_ids.len() - order {
                let slice = &ref_ids[start..start + order];
                if let Some(rem) = hyp_ngrams.get_mut(slice) {
                    if *rem > 0 {
                        *rem -= 1;
                        stat.matches_by_order[order - 1] += 1;
                    }
                }
            }
        }
        stat.reference_length += ref_ids.len();
        return;
    }

    let mut merged_ref: AHashMap<&[u32], usize> = AHashMap::new();
    let mut ref_counts: AHashMap<&[u32], usize> = AHashMap::new();
    let mut best_ref_len = usize::MAX;
    for reference in references {
        ref_ids.clear();
        if !try_for_each_token_13a(reference, |tok| {
            ref_ids.push(vocab.get(tok).copied().unwrap_or(0));
        }) {
            ref_ids.clear();
            normalize_13a_slow(reference, &mut scratch.ref_norm);
            for_each_token_13a_normalized(&scratch.ref_norm, |tok| {
                ref_ids.push(vocab.get(tok).copied().unwrap_or(0));
            });
        }
        update_ref_len(ref_len_method, hyp_len, &mut best_ref_len, ref_ids.len());

        ref_counts.clear();
        let ref_max = min(effective_max, ref_ids.len());
        for order in 1..=ref_max {
            for start in 0..=ref_ids.len() - order {
                let slice = &ref_ids[start..start + order];
                if let Some((&hyp_key, _)) = hyp_ngrams.get_key_value(slice) {
                    *ref_counts.entry(hyp_key).or_insert(0) += 1;
                }
            }
        }
        for (k, v) in ref_counts.drain() {
            merged_ref
                .entry(k)
                .and_modify(|cur| *cur = max(*cur, v))
                .or_insert(v);
        }
    }

    stat.reference_length += best_ref_len;
    for (k, v) in hyp_ngrams {
        if let Some(&rc) = merged_ref.get(k) {
            stat.matches_by_order[k.len() - 1] += min(rc, v);
        }
    }
}

fn score_chunk_fast(
    refs: &[Vec<String>],
    preds: &[String],
    max_order: usize,
    ref_len_method: RefLenMethod,
) -> FastStat {
    SCRATCH.with(|cell| {
        let mut scratch = cell.borrow_mut();
        let mut stat = FastStat::default();
        for (r, p) in refs.iter().zip(preds.iter()) {
            if !score_pair_fast(&mut scratch, r, p, max_order, ref_len_method, &mut stat) {
                let mut gen_stat = Stat::new(max_order);
                score_pair_general(&mut scratch, r, p, max_order, ref_len_method, &mut gen_stat);
                stat.translation_length += gen_stat.translation_length;
                stat.reference_length += gen_stat.reference_length;
                for o in 0..max_order {
                    stat.possible[o] += gen_stat.possible_matches_by_order[o];
                    stat.matches[o] += gen_stat.matches_by_order[o];
                }
            }
        }
        stat
    })
}

fn score_chunk_general(
    refs: &[Vec<String>],
    preds: &[String],
    max_order: usize,
    ref_len_method: RefLenMethod,
) -> Stat {
    let mut stat = Stat::new(max_order);
    SCRATCH.with(|cell| {
        let mut scratch = cell.borrow_mut();
        for (r, p) in refs.iter().zip(preds.iter()) {
            score_pair_general(&mut scratch, r, p, max_order, ref_len_method, &mut stat);
        }
    });
    stat
}

/// Compute the BLEU score with `Tokenizer13a`, returning `Err(BleuError)` on invalid inputs.
pub fn try_compute_score(
    references: &[Vec<String>],
    predictions: &[String],
    max_order: usize,
    smooth: bool,
    ref_len_method: RefLenMethod,
) -> Result<BleuScore, BleuError> {
    if max_order == 0 {
        return Err(BleuError::ZeroMaxOrder);
    }
    if max_order > MAX_ORDER {
        return Err(BleuError::MaxOrderTooLarge {
            max_order,
            max_supported: MAX_ORDER,
        });
    }
    if references.len() != predictions.len() {
        return Err(BleuError::LengthMismatch {
            references: references.len(),
            predictions: predictions.len(),
        });
    }
    if references.is_empty() {
        return Err(BleuError::EmptyInput);
    }
    if let Some(index) = references.iter().position(Vec::is_empty) {
        return Err(BleuError::EmptyReferences { index });
    }

    let stat = if max_order <= FAST_MAX_ORDER {
        #[cfg(feature = "parallel")]
        let fast = if references.len() >= PARALLEL_THRESHOLD {
            let chunk_size =
                (references.len() / (rayon::current_num_threads() * 16)).clamp(32, 512);
            references
                .par_chunks(chunk_size)
                .zip(predictions.par_chunks(chunk_size))
                .map(|(rc, pc)| score_chunk_fast(rc, pc, max_order, ref_len_method))
                .reduce(FastStat::default, FastStat::merge)
        } else {
            score_chunk_fast(references, predictions, max_order, ref_len_method)
        };

        #[cfg(not(feature = "parallel"))]
        let fast = score_chunk_fast(references, predictions, max_order, ref_len_method);

        Stat {
            translation_length: fast.translation_length,
            reference_length: fast.reference_length,
            possible_matches_by_order: fast.possible[..max_order].to_vec(),
            matches_by_order: fast.matches[..max_order].to_vec(),
        }
    } else {
        #[cfg(feature = "parallel")]
        let general = if references.len() >= PARALLEL_THRESHOLD {
            let chunk_size = (references.len() / (rayon::current_num_threads() * 8)).clamp(32, 256);
            references
                .par_chunks(chunk_size)
                .zip(predictions.par_chunks(chunk_size))
                .map(|(rc, pc)| score_chunk_general(rc, pc, max_order, ref_len_method))
                .reduce(|| Stat::new(max_order), Stat::merge)
        } else {
            score_chunk_general(references, predictions, max_order, ref_len_method)
        };

        #[cfg(not(feature = "parallel"))]
        let general = score_chunk_general(references, predictions, max_order, ref_len_method);

        general
    };

    let Stat {
        translation_length,
        reference_length,
        possible_matches_by_order,
        matches_by_order,
    } = stat;

    let mut precisions: Vec<f64> = vec![0.0; max_order];
    for i in 0..max_order {
        if smooth {
            precisions[i] =
                (matches_by_order[i] as f64 + 1.0) / (possible_matches_by_order[i] as f64 + 1.0);
        } else if possible_matches_by_order[i] > 0 {
            precisions[i] = (matches_by_order[i] as f64) / (possible_matches_by_order[i] as f64);
        }
    }

    let mut geo_mean = 0.0;
    if precisions.iter().fold(f64::INFINITY, |a, &b| a.min(b)) > 0.0 {
        let p_log_sum: f64 =
            (1.0 / max_order as f64) * precisions.iter().map(|&x| x.ln()).sum::<f64>();
        geo_mean = p_log_sum.exp();
    }

    let (length_ratio, brevity_penalty) = if translation_length == 0 {
        (0.0, 0.0)
    } else if reference_length == 0 {
        (f64::INFINITY, 1.0)
    } else {
        let ratio = translation_length as f64 / reference_length as f64;
        let bp = if ratio <= 1.0 {
            (1.0 - 1.0 / ratio).exp()
        } else {
            1.0
        };
        (ratio, bp)
    };
    let bleu = geo_mean * brevity_penalty;

    Ok(BleuScore {
        bleu,
        precisions,
        brevity_penalty,
        length_ratio,
        translation_length,
        reference_length,
    })
}

/// Compute the BLEU score with `Tokenizer13a` as default tokenizer.
///
/// Panics if inputs fail [`try_compute_score`] validation.
pub fn compute_score(
    references: &[Vec<String>],
    predictions: &[String],
    max_order: usize,
    smooth: bool,
    ref_len_method: RefLenMethod,
) -> BleuScore {
    try_compute_score(references, predictions, max_order, smooth, ref_len_method)
        .unwrap_or_else(|err| panic!("{err}"))
}

#[cfg(test)]
mod test {
    use crate::bleu::{
        compute_score, score_pair_fast, score_pair_general, try_compute_score, BleuError, FastStat,
        RefLenMethod, Scratch, Stat, MAX_ORDER,
    };

    #[test]
    fn test_try_compute_score_validation_and_zero_length() {
        assert_eq!(
            try_compute_score(&[], &[], 4, false, RefLenMethod::Shortest),
            Err(BleuError::EmptyInput)
        );
        assert_eq!(
            try_compute_score(
                &[vec!["a".to_string()]],
                &["a".to_string(), "b".to_string()],
                4,
                false,
                RefLenMethod::Shortest,
            ),
            Err(BleuError::LengthMismatch {
                references: 1,
                predictions: 2,
            })
        );
        assert_eq!(
            try_compute_score(
                &[vec![]],
                &["a".to_string()],
                4,
                false,
                RefLenMethod::Shortest
            ),
            Err(BleuError::EmptyReferences { index: 0 })
        );
        assert_eq!(
            try_compute_score(
                &[vec!["a".to_string()]],
                &["a".to_string()],
                0,
                false,
                RefLenMethod::Shortest,
            ),
            Err(BleuError::ZeroMaxOrder)
        );
        assert_eq!(
            try_compute_score(
                &[vec!["a".to_string()]],
                &["a".to_string()],
                MAX_ORDER + 1,
                false,
                RefLenMethod::Shortest,
            ),
            Err(BleuError::MaxOrderTooLarge {
                max_order: MAX_ORDER + 1,
                max_supported: MAX_ORDER,
            })
        );
        assert_eq!(
            try_compute_score(
                &[vec!["a".to_string()]],
                &["a".to_string()],
                usize::MAX,
                false,
                RefLenMethod::Shortest,
            ),
            Err(BleuError::MaxOrderTooLarge {
                max_order: usize::MAX,
                max_supported: MAX_ORDER,
            })
        );
        let max_ok = try_compute_score(
            &[vec!["a".to_string()]],
            &["a".to_string()],
            MAX_ORDER,
            false,
            RefLenMethod::Shortest,
        )
        .unwrap();
        assert_eq!(max_ok.precisions.len(), MAX_ORDER);
        assert_eq!(max_ok.precisions[0], 1.0);

        let empty_smooth = try_compute_score(
            &[vec!["".to_string()]],
            &["".to_string()],
            4,
            true,
            RefLenMethod::Shortest,
        )
        .unwrap();
        assert_eq!(empty_smooth.bleu, 0.0);
        assert_eq!(empty_smooth.brevity_penalty, 0.0);
        assert_eq!(empty_smooth.length_ratio, 0.0);
        assert!(!empty_smooth.length_ratio.is_nan());

        let empty_ref = try_compute_score(
            &[vec!["".to_string()]],
            &["hello".to_string()],
            4,
            false,
            RefLenMethod::Shortest,
        )
        .unwrap();
        assert_eq!(empty_ref.length_ratio, f64::INFINITY);
        assert_eq!(empty_ref.brevity_penalty, 1.0);
        assert_eq!(empty_ref.bleu, 0.0);

        for err in [
            BleuError::EmptyInput,
            BleuError::LengthMismatch {
                references: 1,
                predictions: 2,
            },
            BleuError::EmptyReferences { index: 0 },
            BleuError::ZeroMaxOrder,
            BleuError::MaxOrderTooLarge {
                max_order: MAX_ORDER + 1,
                max_supported: MAX_ORDER,
            },
            BleuError::InvalidRefLenMethod("bad".to_string()),
        ] {
            assert!(!err.to_string().is_empty());
        }

        assert!(std::panic::catch_unwind(|| {
            compute_score(&[], &[], 4, false, RefLenMethod::Shortest)
        })
        .is_err());

        assert_eq!(
            "shortest".parse::<RefLenMethod>(),
            Ok(RefLenMethod::Shortest)
        );
        assert_eq!("hf".parse::<RefLenMethod>(), Ok(RefLenMethod::Shortest));
        assert_eq!("closest".parse::<RefLenMethod>(), Ok(RefLenMethod::Closest));
        assert_eq!(
            "sacrebleu".parse::<RefLenMethod>(),
            Ok(RefLenMethod::Closest)
        );
        assert_eq!(
            "invalid".parse::<RefLenMethod>(),
            Err(BleuError::InvalidRefLenMethod("invalid".to_string()))
        );
        assert_eq!(
            "".parse::<RefLenMethod>(),
            Err(BleuError::InvalidRefLenMethod(String::new()))
        );
    }

    #[test]
    fn test_bleu() {
        let references = vec![vec!["Hello, World!".to_string()]];
        let predictions = vec!["Yellow, World!".to_string()];
        let res = compute_score(&references, &predictions, 4, true, RefLenMethod::Shortest);
        assert!((res.bleu - 0.668740304976422).abs() < 1e-10);
    }

    #[test]
    fn test_bleu_multi_ref() {
        let references = vec![vec!["a".to_string(), "a".to_string()]];
        let predictions = vec!["a a".to_string()];
        let res = compute_score(&references, &predictions, 1, false, RefLenMethod::Shortest);
        assert!((res.precisions[0] - 0.5).abs() < 1e-10);
    }

    #[test]
    fn test_bleu_ref_len_method_closest() {
        let references = vec![vec![
            "hello there !".to_string(),
            "hello there general kenobi".to_string(),
        ]];
        let predictions = vec!["hello there general kenobi".to_string()];

        let shortest = compute_score(&references, &predictions, 4, false, RefLenMethod::Shortest);
        let closest = compute_score(&references, &predictions, 4, false, RefLenMethod::Closest);

        assert_eq!(shortest.reference_length, 3);
        assert_eq!(closest.reference_length, 4);
    }

    #[test]
    fn test_bleu_high_order_general_path() {
        let references = vec![vec!["one two three four five six".to_string()]];
        let predictions = vec!["one two three four five seven".to_string()];
        let res = compute_score(&references, &predictions, 6, false, RefLenMethod::Shortest);
        assert_eq!(res.precisions.len(), 6);
        assert!((res.precisions[0] - 5.0 / 6.0).abs() < 1e-12);
        assert!((res.precisions[4] - 1.0 / 2.0).abs() < 1e-12);
        assert!((res.precisions[5] - 0.0).abs() < 1e-12);
    }

    #[test]
    fn test_bleu_skipped_and_hyphen_newline_fallback() {
        let references = vec![vec![
            "Hello, &quot;World!<skipped>".to_string(),
            "foo-\nbar baz".to_string(),
        ]];
        let predictions = vec!["Hello, \"World! foobar".to_string()];
        let res = compute_score(&references, &predictions, 4, false, RefLenMethod::Shortest);
        assert_eq!(res.translation_length, 6);
        assert_eq!(res.reference_length, 2);
        assert!((res.precisions[0] - 1.0).abs() < 1e-12);
    }

    #[test]
    fn test_fast_matches_general_differential() {
        let vocab = [
            "a",
            "b",
            "c",
            "d",
            "longword1234567890",
            "supercalifragilistic",
            ",",
            ".",
            "&quot;",
        ];
        let mut seed: u64 = 0xdead_beef_cafe_babe;
        let mut next = || -> usize {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            (seed >> 33) as usize
        };

        let mut scratch = Scratch::new();
        for _ in 0..2_000 {
            let hyp_n = 1 + next() % 24;
            let mut pred = String::new();
            for i in 0..hyp_n {
                if i > 0 {
                    pred.push(' ');
                }
                pred.push_str(vocab[next() % vocab.len()]);
            }
            let num_refs = 1 + next() % 4;
            let mut refs = Vec::with_capacity(num_refs);
            for _ in 0..num_refs {
                let ref_n = 1 + next() % 24;
                let mut r = String::new();
                for i in 0..ref_n {
                    if i > 0 {
                        r.push(' ');
                    }
                    r.push_str(vocab[next() % vocab.len()]);
                }
                refs.push(r);
            }

            let max_order = 1 + next() % 4;
            let method = if next() % 2 == 0 {
                RefLenMethod::Shortest
            } else {
                RefLenMethod::Closest
            };

            let mut fast = FastStat::default();
            assert!(score_pair_fast(
                &mut scratch,
                &refs,
                &pred,
                max_order,
                method,
                &mut fast
            ));

            let mut general = Stat::new(max_order);
            score_pair_general(&mut scratch, &refs, &pred, max_order, method, &mut general);

            assert_eq!(fast.translation_length, general.translation_length);
            assert_eq!(fast.reference_length, general.reference_length);
            assert_eq!(
                &fast.possible[..max_order],
                &general.possible_matches_by_order[..]
            );
            assert_eq!(&fast.matches[..max_order], &general.matches_by_order[..]);
        }
    }

    #[test]
    fn test_bleu_python_whitespace_separators() {
        for sep in ['\u{001C}', '\u{001D}', '\u{001E}', '\u{001F}'] {
            let hyp = format!("a{sep}b");
            let res = compute_score(
                &[vec!["a b".to_string()]],
                &[hyp],
                1,
                false,
                RefLenMethod::Shortest,
            );
            assert!((res.bleu - 1.0).abs() < 1e-12, "failed for {sep:?}");
            assert_eq!(res.translation_length, 2);
            assert_eq!(res.reference_length, 2);
        }
    }

    #[test]
    fn test_score_pair_fast_overflow_fallback() {
        let long_hyp = (0..100)
            .map(|i| format!("w{i}"))
            .collect::<Vec<_>>()
            .join(" ");
        let refs = vec![long_hyp.clone(), "w0 w1".to_string()];

        let mut scratch = Scratch::new();
        let mut fast = FastStat::default();
        assert!(!score_pair_fast(
            &mut scratch,
            &refs,
            &long_hyp,
            4,
            RefLenMethod::Shortest,
            &mut fast
        ));

        let res = compute_score(&[refs], &[long_hyp], 4, false, RefLenMethod::Closest);
        assert!((res.bleu - 1.0).abs() < 1e-12);
        assert_eq!(res.translation_length, 100);
        assert_eq!(res.reference_length, 100);

        let huge_tok = "a".repeat(u16::MAX as usize + 1);
        assert!(!score_pair_fast(
            &mut scratch,
            std::slice::from_ref(&huge_tok),
            &huge_tok,
            1,
            RefLenMethod::Shortest,
            &mut fast
        ));
        let res_huge = compute_score(
            &[vec![huge_tok.clone()]],
            &[huge_tok],
            1,
            false,
            RefLenMethod::Shortest,
        );
        assert!((res_huge.bleu - 1.0).abs() < 1e-12);
    }
}
