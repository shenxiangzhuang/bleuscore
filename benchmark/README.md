# Benchmark Results

<p align="center">
  <img src="./bench.png" alt="BLEU Computation Performance on Real WMT Corpus" width="760">
</p>

## Setup

- **Corpus**: [`RicardoRei/wmt-da-human-evaluation`](https://huggingface.co/datasets/RicardoRei/wmt-da-human-evaluation) — real WMT17–WMT22 machine-translation system outputs (`mt`) paired with human reference translations (`ref`). At `N = 1,000,000`, the slice contains **842,752 unique predictions** and **116,762 unique references** (no synthetic repetition).
- **Metric configuration**: 13a tokenizer, `max_order = 4`, `smooth = False`.
- **Parity check**: Verified before every timed run against both `local_hf_bleu` (`ref_len_method="shortest"`, max diff `5.6e-17`) and `sacrebleu` (`ref_len_method="closest"`, max diff `1.1e-16`).
- **Environment**: `Apple M4 Pro` (14 cores, macOS arm64) · Python `3.12.13` · `bleuscore 0.2.0` · `sacrebleu 2.6.0`.
- **Methodology**: In-process wall-clock timing (`time.perf_counter`) after loading the corpus into memory so process startup and dataset I/O are excluded; fresh tokenizer instances are used per run.

## Results (Real WMT Corpus, `N = 1K` to `1M`)

| Corpus Size (N) | `bleuscore` (Rust) | `sacrebleu` (Python) | `local_hf_bleu` (Python) | Speedup vs `sacrebleu` | Speedup vs `local_hf_bleu` | Throughput (`bleuscore`) |
|:---|---:|---:|---:|---:|---:|---:|
| **1,000** | **0.59 ms** ± 0.05 ms | 38.04 ms | 68.44 ms | **64.2x** | **115.5x** | 1,687,907 sent/s |
| **10,000** | **4.78 ms** ± 0.34 ms | 368.58 ms | 507.23 ms | **77.1x** | **106.1x** | 2,091,205 sent/s |
| **100,000** | **39.32 ms** ± 0.49 ms | 3.822 s | 4.987 s | **97.2x** | **126.8x** | 2,543,092 sent/s |
| **1,000,000** | **417.19 ms** ± 21.22 ms | 57.207 s | 59.242 s | **137.1x** | **142.0x** | 2,396,991 sent/s |

Raw timing data is saved in [result.json](./result.json).

## Reproduce

```bash
pip install bleuscore sacrebleu datasets matplotlib

# Run full real-corpus benchmark (1K–1M pairs)
python benchmark/run_bench.py \
  --sizes 1000 10000 100000 1000000 \
  --json benchmark/result.json

# Regenerate chart
python benchmark/bench_plot.py
```

For quick runs (or CI) without downloading the full dataset file, pass `--streaming`:

```bash
python benchmark/run_bench.py --sizes 1000 10000 100000 --streaming
```
