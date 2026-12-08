use divan::{black_box, Bencher};

fn main() {
    divan::main();
}

fn unique_pairs(n: usize) -> (Vec<Vec<String>>, Vec<String>) {
    let references = (0..n)
        .map(|i| {
            vec![format!(
                "Hello, World! Sentence number {i} for BLEU evaluation."
            )]
        })
        .collect();
    let predictions = (0..n)
        .map(|i| format!("Yellow, World! Sentence number {i} for BLEU scoring."))
        .collect();
    (references, predictions)
}

#[divan::bench(sample_count = 500, sample_size = 50)]
fn bleu_single(bencher: Bencher) {
    let references = vec![vec!["Hello, World!".to_string()]];
    let predictions = vec!["Yellow, World!".to_string()];

    bencher.bench_local(|| {
        black_box(bleuscore::compute_score(
            black_box(&references),
            black_box(&predictions),
            black_box(4),
            black_box(true),
            black_box(bleuscore::RefLenMethod::Shortest),
        ))
    });
}

#[divan::bench(args = [100, 500, 1000], sample_count = 100, sample_size = 10)]
fn bleu_batch(bencher: Bencher, n: usize) {
    let references = vec![vec!["Hello, World!".to_string()]; n];
    let predictions = vec!["Yellow, World!".to_string(); n];

    bencher.bench_local(|| {
        black_box(bleuscore::compute_score(
            black_box(&references),
            black_box(&predictions),
            black_box(4),
            black_box(true),
            black_box(bleuscore::RefLenMethod::Shortest),
        ))
    });
}

#[divan::bench(args = [100, 1000], sample_count = 50, sample_size = 5)]
fn bleu_unique_corpus(bencher: Bencher, n: usize) {
    let (references, predictions) = unique_pairs(n);

    bencher.bench_local(|| {
        black_box(bleuscore::compute_score(
            black_box(&references),
            black_box(&predictions),
            black_box(4),
            black_box(false),
            black_box(bleuscore::RefLenMethod::Shortest),
        ))
    });
}

#[divan::bench(args = [1, 2, 3, 4, 5, 6], sample_count = 500, sample_size = 50)]
fn bleu_max_order(bencher: Bencher, max_order: usize) {
    let references = vec![vec!["Hello, World!".to_string()]];
    let predictions = vec!["Yellow, World!".to_string()];

    bencher.bench_local(|| {
        black_box(bleuscore::compute_score(
            black_box(&references),
            black_box(&predictions),
            black_box(max_order),
            black_box(true),
            black_box(bleuscore::RefLenMethod::Shortest),
        ))
    });
}

#[divan::bench(args = [true, false], sample_count = 500, sample_size = 50)]
fn bleu_smoothing(bencher: Bencher, smooth: bool) {
    let references = vec![vec!["Hello, World!".to_string()]];
    let predictions = vec!["Yellow, World!".to_string()];

    bencher.bench_local(|| {
        black_box(bleuscore::compute_score(
            black_box(&references),
            black_box(&predictions),
            black_box(4),
            black_box(smooth),
            black_box(bleuscore::RefLenMethod::Shortest),
        ))
    });
}

#[divan::bench(sample_count = 500, sample_size = 50)]
fn bleu_long_text(bencher: Bencher) {
    let references = vec![vec![
        "The quick brown fox jumps over the lazy dog. This is a sample sentence for testing BLEU score calculation with longer text sequences.".to_string()
    ]];
    let predictions = vec![
        "The quick brown fox leaps over the lazy dog. This is a test sentence for evaluating BLEU score computation with longer text sequences.".to_string()
    ];

    bencher.bench_local(|| {
        black_box(bleuscore::compute_score(
            black_box(&references),
            black_box(&predictions),
            black_box(4),
            black_box(true),
            black_box(bleuscore::RefLenMethod::Shortest),
        ))
    });
}
