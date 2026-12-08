"""In-process BLEU benchmark on the real WMT DA corpus."""

from __future__ import annotations

import argparse
import importlib.metadata
import json
import os
import platform
import statistics
import subprocess
import sys
import time
from datetime import datetime, timezone
from pathlib import Path
from typing import Any, Callable

import bleuscore
from sacrebleu.metrics import BLEU

from corpus import DATASET_ID, load_wmt_corpus
from local_hf_bleu import compute_bleu as hf_compute_bleu


def detect_cpu() -> str:
    if platform.system() == "Darwin":
        try:
            out = subprocess.check_output(
                ["sysctl", "-n", "machdep.cpu.brand_string"], text=True
            ).strip()
            if out:
                return out
        except Exception:
            pass
    if platform.system() == "Linux":
        try:
            with open("/proc/cpuinfo", encoding="utf-8") as fh:
                for line in fh:
                    if line.startswith("model name"):
                        return line.split(":", 1)[1].strip()
        except Exception:
            pass
    return platform.processor() or platform.machine()


def time_fn(fn: Callable[[], Any], runs: int, warmup: int) -> dict[str, Any]:
    for _ in range(warmup):
        fn()
    samples: list[float] = []
    for _ in range(runs):
        t0 = time.perf_counter()
        fn()
        samples.append(time.perf_counter() - t0)
    return {
        "mean_s": statistics.mean(samples),
        "stddev_s": statistics.stdev(samples) if len(samples) > 1 else 0.0,
        "min_s": min(samples),
        "max_s": max(samples),
        "samples_s": samples,
    }


def format_duration(seconds: float) -> str:
    if seconds < 1.0:
        return f"{seconds * 1000:.2f} ms"
    return f"{seconds:.3f} s"


def format_markdown(report: dict[str, Any]) -> str:
    lines: list[str] = []
    env = report["environment"]
    lines.append(
        f"Dataset: [`{report['dataset']}`](https://huggingface.co/datasets/{report['dataset']}) "
        f"(real WMT machine-translation outputs vs. human references, 13a tokenizer, `max_order=4`, `smooth=False`)"
    )
    lines.append("")
    lines.append(
        f"Environment: `{env['cpu']}` ({env['cpu_count']} cores, {env['os']}) · "
        f"Python `{env['python']}` · `bleuscore {env['bleuscore']}` · `sacrebleu {env['sacrebleu']}`"
    )
    lines.append("")
    lines.append(
        "| Corpus Size (N) | `bleuscore` | `sacrebleu` | `local_hf_bleu` | Speedup vs `sacrebleu` | Speedup vs `local_hf_bleu` | Throughput (`bleuscore`) |"
    )
    lines.append("|:---|---:|---:|---:|---:|---:|---:|")
    for entry in report["results"]:
        n = entry["n"]
        rs = entry["bleuscore"]
        sb = entry["sacrebleu"]
        hf = entry["local_hf_bleu"]
        throughput = n / rs["mean_s"]
        lines.append(
            f"| **{n:,}** | **{format_duration(rs['mean_s'])}** ± {rs['stddev_s'] * 1000:.2f} ms "
            f"| {format_duration(sb['mean_s'])} "
            f"| {format_duration(hf['mean_s'])} "
            f"| **{entry['speedup_vs_sacrebleu']:.1f}x** "
            f"| **{entry['speedup_vs_hf']:.1f}x** "
            f"| {throughput:,.0f} sent/s |"
        )
    return "\n".join(lines) + "\n"


def default_runs_for(n: int) -> tuple[int, int]:
    if n <= 10_000:
        return 5, 1
    if n <= 100_000:
        return 3, 1
    return 3, 1


def main() -> None:
    parser = argparse.ArgumentParser(description="Benchmark bleuscore on real WMT corpus.")
    parser.add_argument(
        "--sizes",
        type=int,
        nargs="+",
        default=[1_000, 10_000, 100_000, 1_000_000],
        help="Corpus sizes (number of sentence pairs) to benchmark.",
    )
    parser.add_argument(
        "--runs",
        type=int,
        default=None,
        help="Override measured runs per corpus size.",
    )
    parser.add_argument(
        "--warmup",
        type=int,
        default=None,
        help="Override warmup runs per corpus size.",
    )
    parser.add_argument(
        "--streaming",
        action="store_true",
        help="Stream only the required rows from Hugging Face (recommended for CI).",
    )
    parser.add_argument(
        "--json",
        type=Path,
        default=None,
        help="Write structured JSON report to this path.",
    )
    parser.add_argument(
        "--markdown",
        type=Path,
        default=None,
        help="Write markdown summary table to this path.",
    )
    args = parser.parse_args()

    max_n = max(args.sizes)
    print(f"Loading {max_n:,} real WMT pairs from {DATASET_ID} (streaming={args.streaming})...")
    t_load = time.perf_counter()
    preds_all, refs_hf_all, refs_flat_all = load_wmt_corpus(max_n, streaming=args.streaming)
    print(
        f"Loaded {len(preds_all):,} pairs in {time.perf_counter() - t_load:.2f}s "
        f"({len(set(preds_all)):,} unique predictions, {len(set(refs_flat_all)):,} unique references)."
    )

    results: list[dict[str, Any]] = []
    for n in args.sizes:
        preds = preds_all[:n]
        refs_hf = refs_hf_all[:n]
        refs_flat = refs_flat_all[:n]

        # Parity check before timing
        rs_shortest = bleuscore.compute(
            predictions=preds,
            references=refs_hf,
            max_order=4,
            smooth=False,
            ref_len_method="shortest",
        )
        rs_closest = bleuscore.compute(
            predictions=preds,
            references=refs_hf,
            max_order=4,
            smooth=False,
            ref_len_method="closest",
        )
        sb_score = (
            BLEU(smooth_method="none", max_ngram_order=4, tokenize="13a", force=True)
            .corpus_score(preds, [refs_flat])
            .score
            / 100.0
        )
        hf_score = hf_compute_bleu(refs_hf, preds, max_order=4, smooth=False)[0]

        diff_hf = abs(rs_shortest["bleu"] - hf_score)
        diff_sb = abs(rs_closest["bleu"] - sb_score)
        if diff_hf > 1e-12 or diff_sb > 1e-12:
            raise AssertionError(
                f"BLEU parity check failed at N={n}: diff_hf={diff_hf:.2e}, diff_sb={diff_sb:.2e}"
            )

        runs, warmup = default_runs_for(n)
        if args.runs is not None:
            runs = args.runs
        if args.warmup is not None:
            warmup = args.warmup

        # For very large N, warmup=1 for bleuscore is cheap, while Python baselines
        # already ran once during the parity check right above.
        py_warmup = 0 if n >= 100_000 and args.warmup is None else warmup

        rs_stats = time_fn(
            lambda: bleuscore.compute(
                predictions=preds,
                references=refs_hf,
                max_order=4,
                smooth=False,
                ref_len_method="shortest",
            ),
            runs=runs,
            warmup=warmup,
        )
        sb_stats = time_fn(
            lambda: BLEU(
                smooth_method="none", max_ngram_order=4, tokenize="13a", force=True
            ).corpus_score(preds, [refs_flat]),
            runs=runs,
            warmup=py_warmup,
        )
        hf_stats = time_fn(
            lambda: hf_compute_bleu(refs_hf, preds, max_order=4, smooth=False),
            runs=runs,
            warmup=py_warmup,
        )

        speedup_sb = sb_stats["mean_s"] / rs_stats["mean_s"]
        speedup_hf = hf_stats["mean_s"] / rs_stats["mean_s"]

        entry = {
            "n": n,
            "unique_predictions": len(set(preds)),
            "unique_references": len(set(refs_flat)),
            "bleu": rs_shortest["bleu"],
            "parity_diff_hf": diff_hf,
            "parity_diff_sacrebleu": diff_sb,
            "runs": runs,
            "bleuscore": rs_stats,
            "sacrebleu": sb_stats,
            "local_hf_bleu": hf_stats,
            "speedup_vs_sacrebleu": speedup_sb,
            "speedup_vs_hf": speedup_hf,
        }
        results.append(entry)
        print(
            f"N={n:>9,d} | bleuscore={format_duration(rs_stats['mean_s']):>9s} | "
            f"sacrebleu={format_duration(sb_stats['mean_s']):>9s} ({speedup_sb:5.1f}x) | "
            f"local_hf={format_duration(hf_stats['mean_s']):>9s} ({speedup_hf:5.1f}x) | "
            f"BLEU={rs_shortest['bleu']:.4f} (diff_hf={diff_hf:.1e}, diff_sb={diff_sb:.1e})"
        )

    report = {
        "dataset": DATASET_ID,
        "generated_at": datetime.now(timezone.utc).isoformat(),
        "environment": {
            "cpu": detect_cpu(),
            "cpu_count": os.cpu_count(),
            "os": f"{platform.system()} {platform.release()} ({platform.machine()})",
            "python": platform.python_version(),
            "bleuscore": importlib.metadata.version("bleuscore"),
            "sacrebleu": importlib.metadata.version("sacrebleu"),
        },
        "results": results,
    }

    md = format_markdown(report)
    print("\n" + md)

    if args.json is not None:
        args.json.parent.mkdir(parents=True, exist_ok=True)
        args.json.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        print(f"Wrote JSON results to {args.json}")

    if args.markdown is not None:
        args.markdown.parent.mkdir(parents=True, exist_ok=True)
        args.markdown.write_text(md, encoding="utf-8")
        print(f"Wrote Markdown results to {args.markdown}")


if __name__ == "__main__":
    main()
