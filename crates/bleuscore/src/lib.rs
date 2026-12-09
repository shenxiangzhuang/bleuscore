/*!
bleuscore is a [BLEU](https://en.wikipedia.org/wiki/BLEU) score calculator written in pure rust.

# Install:

The crate is called `bleuscore` and you can depend on it via cargo:

```ini
[dependencies]
bleuscore = "*"
```

# Features:

- Tokenized BLEU score calculation compatible with [huggingface evaluate](https://github.com/huggingface/evaluate/blob/main/metrics/bleu/bleu.py) and SacreBLEU.

# Basic usage:

```rust
use bleuscore::{compute_score, RefLenMethod};

let references: Vec<Vec<String>> = vec![vec!["Hello, World!".to_string()]];
let predictions: Vec<String> = vec!["Yellow, World!".to_string()];

let res = compute_score(
    &references,
    &predictions,
    4,
    true,
    RefLenMethod::Shortest,
);
assert!((res.bleu - 0.668740304976422).abs() < 1e-10);
```
!*/

pub mod bleu;
pub mod ngram;
pub mod tokenizer;
pub use bleu::{compute_score, try_compute_score, BleuError, BleuScore, RefLenMethod, MAX_ORDER};
