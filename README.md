# bleuscore

[![Crates.io](https://img.shields.io/crates/v/bleuscore)](https://crates.io/crates/bleuscore)
[![PyPI - Version](https://img.shields.io/pypi/v/bleuscore)](https://pypi.org/project/bleuscore/)
[![npm version](https://img.shields.io/npm/v/bleuscore-js)](https://www.npmjs.com/package/bleuscore-js)
[![docs.rs](https://img.shields.io/docsrs/bleuscore)](https://docs.rs/bleuscore)
[![codecov](https://codecov.io/gh/shenxiangzhuang/bleuscore/graph/badge.svg?token=ckgU5oGbxf)](https://codecov.io/gh/shenxiangzhuang/bleuscore)
[![MIT licensed](https://img.shields.io/badge/license-MIT-blue.svg)](./LICENSE)

An extremely fast BLEU score calculator written in Rust — up to **142× faster** than Hugging Face `evaluate` and **137× faster** than `sacrebleu`, with a [live WebAssembly demo](https://shenxiangzhuang.github.io/bleuscore/).

<p align="center">
  <img src="./benchmark/bench.png" alt="BLEU Computation Performance on Real WMT Corpus" width="760">
</p>

<p align="center">
  <sub>In-process BLEU scoring on 1K–1M real WMT sentence pairs (<a href="https://huggingface.co/datasets/RicardoRei/wmt-da-human-evaluation"><code>RicardoRei/wmt-da-human-evaluation</code></a>, Apple M4 Pro 14 cores). Full table &amp; methodology in <a href="./benchmark/README.md">benchmark/README.md</a>; per-PR runs in <a href=".github/workflows/benchmark.yml">Benchmark CI</a>.</sub>
</p>

## Highlights

- ⚡ **142× faster than HF `evaluate`, 137× faster than `sacrebleu`**: Scores 1,000,000 real WMT sentence pairs in **417 ms** (~2.4M sentences/sec).
- 🎯 **Bit-exact parity (`< 1.2e-16`)**: Supports both `ref_len_method="shortest"` (Hugging Face `evaluate`) and `"closest"` (`sacrebleu`) with exact 13a tokenization.
- 🦀 **Zero-allocation Rust engine**: Single-pass LUT + SWAR 13a tokenizer, register-bitset n-gram matching (`u64` bitmasks, zero hash tables for `max_order ≤ 4`), and chunked Rayon parallelism with Python GIL release.
- 📦 **Multi-platform**: Available for Python (`bleuscore`), Rust (`bleuscore`), and JavaScript/WebAssembly (`bleuscore-js`).

## Installation

- **Python**: `uv add bleuscore` or `pip install bleuscore`
- **Rust**: `cargo add bleuscore`
- **JavaScript (WASM)**: `npm install bleuscore-js`

## Quick Start

Drop-in replacement for [Hugging Face `evaluate`](https://huggingface.co/spaces/evaluate-metric/bleu):

```diff
- import evaluate
+ import bleuscore

predictions = ["hello there general kenobi", "foo bar foobar"]
references = [
    ["hello there general kenobi", "hello there !"],
    ["foo bar foobar"],
]

- bleu = evaluate.load("bleu")
- results = bleu.compute(predictions=predictions, references=references)
+ results = bleuscore.compute(predictions=predictions, references=references)

print(results)
# {'bleu': 1.0, 'precisions': [1.0, 1.0, 1.0, 1.0], 'brevity_penalty': 1.0,
#  'length_ratio': 1.1666666666666667, 'translation_length': 7, 'reference_length': 6}
```
