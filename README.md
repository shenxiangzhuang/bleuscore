# bleuscore

[![Crates.io](https://img.shields.io/crates/v/bleuscore)](https://crates.io/crates/bleuscore)
[![PyPI - Version](https://img.shields.io/pypi/v/bleuscore)](https://pypi.org/project/bleuscore/)
[![npm version](https://img.shields.io/npm/v/bleuscore-js)](https://www.npmjs.com/package/bleuscore-js)
[![docs.rs](https://img.shields.io/docsrs/bleuscore)](https://docs.rs/bleuscore)
[![codecov](https://codecov.io/gh/shenxiangzhuang/bleuscore/graph/badge.svg?token=ckgU5oGbxf)](https://codecov.io/gh/shenxiangzhuang/bleuscore)
[![MIT licensed](https://img.shields.io/badge/license-MIT-blue.svg)](./LICENSE)
[![CodSpeed Badge](https://img.shields.io/endpoint?url=https://codspeed.io/badge.json)](https://codspeed.io/shenxiangzhuang/bleuscore)

[`bleuscore`](https://github.com/shenxiangzhuang/bleuscore)
is a fast BLEU score calculator written in rust. You can check try the web demo [here](https://shenxiangzhuang.github.io/bleuscore/) for a quick experience.


## Installation
The python package has been published to [pypi](https://pypi.org/project/bleuscore/),
so we can install it directly: 

- `uv`: `uv add bleuscore`
- `pip`: `pip install bleuscore`

## Quick Start
The usage is exactly same with [huggingface evaluate](https://huggingface.co/spaces/evaluate-metric/bleu):

```diff
- import evaluate
+ import bleuscore

predictions = ["hello there general kenobi", "foo bar foobar"]
references = [
    ["hello there general kenobi", "hello there !"],
    ["foo bar foobar"]
]

- bleu = evaluate.load("bleu")
- results = bleu.compute(predictions=predictions, references=references)
+ results = bleuscore.compute(predictions=predictions, references=references)

print(results)
# {'bleu': 1.0, 'precisions': [1.0, 1.0, 1.0, 1.0], 'brevity_penalty': 1.0, 
# 'length_ratio': 1.1666666666666667, 'translation_length': 7, 'reference_length': 6}

```

## Benchmark

**TLDR: Up to 142x faster than Hugging Face `evaluate` BLEU and 137x faster than `sacrebleu` on 1,000,000 real WMT sentence pairs (~2.4M sentences/sec on Apple M4 Pro), with exact floating-point parity (`< 1.2e-16`).**

<p align="center">
  <img src="./benchmark/bench.png" alt="BLEU Computation Performance on Real WMT Corpus" width="760">
</p>

Benchmarked in-process on real WMT17–WMT22 machine-translation outputs vs. human references ([`RicardoRei/wmt-da-human-evaluation`](https://huggingface.co/datasets/RicardoRei/wmt-da-human-evaluation)).
See [benchmark/README.md](./benchmark/README.md) for the full table and reproduction instructions; per-PR results are tracked automatically via the [Benchmark workflow](.github/workflows/benchmark.yml).
