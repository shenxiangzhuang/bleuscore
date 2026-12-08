use bleuscore::tokenizer::{Tokenizer, Tokenizer13a};
use bleuscore::{compute_score, RefLenMethod};
use std::hint::black_box;
use std::time::Instant;

struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) as usize
    }
}

const VOCAB: &[&str] = &[
    "the",
    "model",
    "achieves",
    "strong",
    "translation",
    "quality",
    "across",
    "multiple",
    "domains",
    "including",
    "news",
    "medical",
    "legal",
    "technical",
    "documentation",
    "however",
    "latency",
    "remains",
    "critical",
    "when",
    "evaluating",
    "large",
    "corpora",
    "in",
    "real",
    "time",
    "systems",
    "with",
    "strict",
    "budgets",
    "and",
    "high",
    "throughput",
    "requirements",
    "for",
    "production",
    "workloads",
    "modern",
    "compilers",
    "optimize",
    "memory",
    "access",
    "patterns",
    "while",
    "avoiding",
    "unnecessary",
    "allocations",
    "locks",
    "contention",
    "overhead",
    "during",
    "parallel",
    "execution",
    "on",
    "multi-core",
    "processors",
    "benchmark",
    "results",
    "show",
    "consistent",
    "improvements",
    "over",
    "baseline",
    "implementations",
];

const PUNCT: &[&str] = &[
    ",",
    ".",
    ";",
    ":",
    "!",
    "?",
    " -",
    " (v2.1)",
    " &quot;ok&quot;",
    "",
];

fn build_unique_corpus(n: usize, refs_per_pred: usize) -> (Vec<Vec<String>>, Vec<String>, usize) {
    let mut rng = Lcg(0x5eed_cafe_1234_5678);
    let mut references = Vec::with_capacity(n);
    let mut predictions = Vec::with_capacity(n);
    let mut total_bytes = 0usize;

    for i in 0..n {
        let len = 18 + (rng.next() % 14);
        let mut base_words = Vec::with_capacity(len);
        for _ in 0..len {
            base_words.push(VOCAB[rng.next() % VOCAB.len()]);
        }

        let mut pred = String::with_capacity(len * 8 + 16);
        for (j, &w) in base_words.iter().enumerate() {
            if j > 0 {
                pred.push(' ');
            }
            if j == 2 {
                pred.push_str(&format!("id-{i}"));
            } else if rng.next().is_multiple_of(7) {
                pred.push_str(VOCAB[rng.next() % VOCAB.len()]);
            } else {
                pred.push_str(w);
            }
            if j % 6 == 5 {
                pred.push_str(PUNCT[rng.next() % PUNCT.len()]);
            }
        }
        total_bytes += pred.len();
        predictions.push(pred);

        let mut seg_refs = Vec::with_capacity(refs_per_pred);
        for r in 0..refs_per_pred {
            let mut ref_str = String::with_capacity(len * 8 + 16);
            for (j, &w) in base_words.iter().enumerate() {
                if j > 0 {
                    ref_str.push(' ');
                }
                if j == 2 && r == 0 {
                    ref_str.push_str(&format!("id-{i}"));
                } else if rng.next().is_multiple_of(5) {
                    ref_str.push_str(VOCAB[rng.next() % VOCAB.len()]);
                } else {
                    ref_str.push_str(w);
                }
                if j % 7 == 6 {
                    ref_str.push_str(PUNCT[rng.next() % PUNCT.len()]);
                }
            }
            total_bytes += ref_str.len();
            seg_refs.push(ref_str);
        }
        references.push(seg_refs);
    }

    (references, predictions, total_bytes)
}

fn build_repeated_corpus(n: usize) -> (Vec<Vec<String>>, Vec<String>, usize) {
    let mut references = Vec::with_capacity(n);
    let mut predictions = Vec::with_capacity(n);
    let mut total_bytes = 0usize;
    for i in 0..n {
        if i % 2 == 0 {
            let p = "hello there general kenobi".to_string();
            let r1 = "hello there general kenobi".to_string();
            let r2 = "hello there !".to_string();
            total_bytes += p.len() + r1.len() + r2.len();
            predictions.push(p);
            references.push(vec![r1, r2]);
        } else {
            let p = "foo bar foobar".to_string();
            let r1 = "foo bar foobar".to_string();
            total_bytes += p.len() + r1.len();
            predictions.push(p);
            references.push(vec![r1]);
        }
    }
    (references, predictions, total_bytes)
}

fn measure<T, F: FnMut() -> T>(
    name: &str,
    warmup: usize,
    runs: usize,
    total_bytes: usize,
    mut f: F,
) -> T {
    for _ in 0..warmup {
        black_box(f());
    }
    let mut samples_us = Vec::with_capacity(runs);
    let mut last = None;
    for _ in 0..runs {
        let start = Instant::now();
        let out = black_box(f());
        samples_us.push(start.elapsed().as_secs_f64() * 1e6);
        last = Some(out);
    }
    samples_us.sort_by(|a, b| a.total_cmp(b));
    let median = samples_us[runs / 2];
    let min = samples_us[0];
    let max = samples_us[runs - 1];
    let mb_s = (total_bytes as f64) / (median * 1e-6) / (1024.0 * 1024.0);
    println!(
        "{name:<24} median={median:10.2} us  min={min:10.2} us  max={max:10.2} us  throughput={mb_s:8.2} MB/s  runs={runs}"
    );
    last.unwrap()
}

fn main() {
    let (r_single, p_single, b_single) = build_unique_corpus(1, 2);
    let (r_1k, p_1k, b_1k) = build_unique_corpus(1_000, 1);
    let (r_10k, p_10k, b_10k) = build_unique_corpus(10_000, 2);
    let (r_40k, p_40k, b_40k) = build_unique_corpus(40_000, 2);
    let (r_100k, p_100k, b_100k) = build_unique_corpus(100_000, 1);
    let (r_rep, p_rep, b_rep) = build_repeated_corpus(10_000);

    let s_single = measure("single_2ref", 5, 11, b_single, || {
        compute_score(&r_single, &p_single, 4, true, RefLenMethod::Shortest)
    });
    let s_1k = measure("unique_1k_1ref", 2, 9, b_1k, || {
        compute_score(&r_1k, &p_1k, 4, false, RefLenMethod::Shortest)
    });
    let s_10k = measure("unique_10k_2ref", 2, 9, b_10k, || {
        compute_score(&r_10k, &p_10k, 4, false, RefLenMethod::Closest)
    });
    let s_40k = measure("unique_40k_2ref", 1, 5, b_40k, || {
        compute_score(&r_40k, &p_40k, 4, false, RefLenMethod::Closest)
    });
    let s_100k = measure("unique_100k_1ref", 1, 5, b_100k, || {
        compute_score(&r_100k, &p_100k, 4, false, RefLenMethod::Shortest)
    });
    let s_rep = measure("repeated_10k_2ref", 2, 9, b_rep, || {
        compute_score(&r_rep, &p_rep, 4, false, RefLenMethod::Shortest)
    });

    let tok = Tokenizer13a::new();
    let tok_bytes: usize = p_100k.iter().map(String::len).sum();
    let tok_count = measure("tok13a_unique_100k", 1, 5, tok_bytes, || {
        let mut total = 0usize;
        for line in &p_100k {
            total += tok.tokenize(line).len();
        }
        total
    });

    println!(
        "CHECK single: bleu={:.12} len={}/{} bp={:.12}",
        s_single.bleu,
        s_single.translation_length,
        s_single.reference_length,
        s_single.brevity_penalty
    );
    println!(
        "CHECK 1k:     bleu={:.12} len={}/{} bp={:.12}",
        s_1k.bleu, s_1k.translation_length, s_1k.reference_length, s_1k.brevity_penalty
    );
    println!(
        "CHECK 10k:    bleu={:.12} len={}/{} bp={:.12}",
        s_10k.bleu, s_10k.translation_length, s_10k.reference_length, s_10k.brevity_penalty
    );
    println!(
        "CHECK 40k:    bleu={:.12} len={}/{} bp={:.12}",
        s_40k.bleu, s_40k.translation_length, s_40k.reference_length, s_40k.brevity_penalty
    );
    println!(
        "CHECK 100k:   bleu={:.12} len={}/{} bp={:.12}",
        s_100k.bleu, s_100k.translation_length, s_100k.reference_length, s_100k.brevity_penalty
    );
    println!(
        "CHECK rep10k: bleu={:.12} len={}/{} bp={:.12}",
        s_rep.bleu, s_rep.translation_length, s_rep.reference_length, s_rep.brevity_penalty
    );
    println!("CHECK tok100k: tokens={tok_count} errors=0");
}
