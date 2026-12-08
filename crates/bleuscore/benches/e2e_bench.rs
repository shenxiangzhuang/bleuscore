use divan::{black_box, Bencher};

fn main() {
    divan::main();
}

#[divan::bench(sample_count = 500, sample_size = 50)]
fn e2e_single_sentence(bencher: Bencher) {
    let references = vec![vec![
        "The quick brown fox jumps over the lazy dog".to_string()
    ]];
    let predictions = vec!["The fast brown fox leaps over the lazy dog".to_string()];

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

#[divan::bench(sample_count = 500, sample_size = 50)]
fn e2e_multiple_references(bencher: Bencher) {
    let references = vec![vec![
        "The quick brown fox jumps over the lazy dog".to_string(),
        "A fast brown fox leaps over a sleeping dog".to_string(),
        "The brown fox quickly jumps over the dog".to_string(),
    ]];
    let predictions = vec!["The fast brown fox leaps over the lazy dog".to_string()];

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

#[divan::bench(args = [10, 50, 100], sample_count = 100, sample_size = 10)]
fn e2e_batch_realistic(bencher: Bencher, batch_size: usize) {
    let templates_ref = [
        "The quick brown fox jumps over the lazy dog",
        "Machine learning is transforming natural language processing",
        "Artificial intelligence enables computers to understand human language",
        "Deep learning models achieve state-of-the-art results in NLP tasks",
        "Neural networks can learn complex patterns from data",
    ];
    let templates_pred = [
        "The fast brown fox leaps over the lazy dog",
        "Machine learning transforms natural language processing",
        "AI enables computers to understand human languages",
        "Deep learning achieves great results in NLP",
        "Neural nets learn complex patterns from data",
    ];

    let references: Vec<Vec<String>> = (0..batch_size)
        .map(|i| vec![format!("{} ({i})", templates_ref[i % templates_ref.len()])])
        .collect();
    let predictions: Vec<String> = (0..batch_size)
        .map(|i| format!("{} ({i})", templates_pred[i % templates_pred.len()]))
        .collect();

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

#[divan::bench(sample_count = 1000, sample_size = 100)]
fn e2e_short_texts(bencher: Bencher) {
    let references = vec![vec!["Hi".to_string()]];
    let predictions = vec!["Hello".to_string()];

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

#[divan::bench(sample_count = 200, sample_size = 20)]
fn e2e_long_texts(bencher: Bencher) {
    let references = vec![vec![
        "In the field of natural language processing, the Bilingual Evaluation Understudy (BLEU) score is a widely used metric for evaluating the quality of machine-translated text. \
        It works by comparing a candidate translation to one or more reference translations, computing precision scores for n-grams of various lengths. \
        The BLEU score ranges from 0 to 1, where 1 indicates a perfect match with the reference translations. \
        Despite its widespread adoption, BLEU has known limitations, including its inability to capture semantic meaning and its bias towards shorter translations.".to_string()
    ]];
    let predictions = vec![
        "In natural language processing, BLEU is a common metric for evaluating machine translation quality. \
        It compares candidate translations to reference translations by computing precision scores for n-grams. \
        BLEU scores range from 0 to 1, with 1 being perfect. \
        Though widely used, BLEU has limitations like not capturing semantics and favoring shorter outputs.".to_string()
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

#[divan::bench(sample_count = 500, sample_size = 50)]
fn e2e_html_entities(bencher: Bencher) {
    let references = vec![vec![r#"&quot;Hello&quot; &amp; &lt;World&gt;"#.to_string()]];
    let predictions = vec![r#"&quot;Hello&quot; and &lt;World&gt;"#.to_string()];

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
