"""Generate benchmark/bench.png from benchmark/result.json."""

from __future__ import annotations

import json
from pathlib import Path

import matplotlib.pyplot as plt
from matplotlib.colors import to_rgba
import numpy as np


def fmt_label(seconds: float) -> str:
    if seconds < 0.01:
        return f"{seconds * 1000:.2f}ms"
    if seconds < 0.1:
        return f"{seconds * 1000:.1f}ms"
    if seconds < 1.0:
        return f"{seconds * 1000:.0f}ms"
    if seconds < 10.0:
        return f"{seconds:.2f}s"
    return f"{seconds:.1f}s"


def fmt_n(n: int) -> str:
    if n >= 1_000_000:
        return f"{n // 1_000_000}M"
    if n >= 1_000:
        return f"{n // 1_000}K"
    return str(n)


def main() -> None:
    bench_dir = Path(__file__).resolve().parent
    report = json.loads((bench_dir / "result.json").read_text(encoding="utf-8"))
    results = report["results"]

    labels = [fmt_n(r["n"]) for r in results]
    rs_times = [r["bleuscore"]["mean_s"] for r in results]
    sb_times = [r["sacrebleu"]["mean_s"] for r in results]
    hf_times = [r["local_hf_bleu"]["mean_s"] for r in results]
    speedup_hf = [r["speedup_vs_hf"] for r in results]
    speedup_sb = [r["speedup_vs_sacrebleu"] for r in results]

    plt.rcParams.update(
        {
            "font.family": "sans-serif",
            "axes.edgecolor": "#cbd5e1",
            "axes.linewidth": 0.9,
        }
    )

    fig, ax = plt.subplots(figsize=(10.2, 5.6), dpi=300)
    x = np.arange(len(labels))
    width = 0.26

    bars_rs = ax.bar(
        x - width,
        rs_times,
        width,
        label="bleuscore (Rust)",
        facecolor=to_rgba("#f59e0b", 0.78),
        edgecolor="#d97706",
        linewidth=1.1,
        zorder=3,
    )
    bars_sb = ax.bar(
        x,
        sb_times,
        width,
        label="sacrebleu (Python)",
        facecolor=to_rgba("#14b8a6", 0.74),
        edgecolor="#0d9488",
        linewidth=1.1,
        zorder=3,
    )
    bars_hf = ax.bar(
        x + width,
        hf_times,
        width,
        label="HF evaluate BLEU (Python)",
        facecolor=to_rgba("#3b82f6", 0.74),
        edgecolor="#2563eb",
        linewidth=1.1,
        zorder=3,
    )

    ax.set_yscale("log")
    ax.set_ylim(min(rs_times) * 0.45, max(max(hf_times), max(sb_times)) * 12.0)
    ax.grid(axis="y", which="major", linestyle="--", alpha=0.35, color="#94a3b8", zorder=0)
    ax.spines["top"].set_visible(False)
    ax.spines["right"].set_visible(False)

    for bars, color in [
        (bars_rs, "#92400e"),
        (bars_sb, "#115e59"),
        (bars_hf, "#1e40af"),
    ]:
        for bar in bars:
            val = bar.get_height()
            ax.annotate(
                fmt_label(val),
                xy=(bar.get_x() + bar.get_width() / 2, val),
                xytext=(0, 4),
                textcoords="offset points",
                ha="center",
                va="bottom",
                fontsize=8.2,
                fontweight="bold",
                color=color,
            )

    for i in range(len(labels)):
        top_val = max(sb_times[i], hf_times[i])
        ax.annotate(
            f"{speedup_hf[i]:.0f}x vs HF\n{speedup_sb[i]:.0f}x vs SacreBLEU",
            xy=(x[i], top_val),
            xytext=(0, 20),
            textcoords="offset points",
            ha="center",
            va="bottom",
            fontsize=8.5,
            fontweight="bold",
            color="#0f172a",
            bbox=dict(
                boxstyle="round,pad=0.3",
                facecolor=to_rgba("#fef3c7", 0.85),
                edgecolor=to_rgba("#f59e0b", 0.75),
                linewidth=0.9,
            ),
        )

    env = report["environment"]
    ax.set_xticks(x)
    ax.set_xticklabels(labels, fontsize=11, fontweight="bold")
    ax.set_xlabel("Real WMT Corpus Size (Sentence Pairs)", fontsize=11.5, labelpad=8)
    ax.set_ylabel("Mean Compute Time — Seconds (Log Scale, Lower is Better)", fontsize=11, labelpad=8)
    fig.suptitle(
        "BLEU Computation Performance on Real WMT Corpus",
        fontsize=14,
        fontweight="bold",
        y=0.965,
        color="#0f172a",
    )
    fig.text(
        0.5,
        0.905,
        f"{report['dataset']}  ·  {env['cpu']} ({env['cpu_count']} cores)  ·  13a tokenizer, max_order=4",
        ha="center",
        fontsize=9.2,
        color="#475569",
    )
    ax.legend(
        frameon=True,
        facecolor="white",
        framealpha=0.85,
        edgecolor="#e2e8f0",
        fontsize=10,
        loc="upper left",
    )

    fig.tight_layout(rect=[0, 0, 1, 0.89])
    out_path = bench_dir / "bench.png"
    fig.savefig(out_path, dpi=300)
    print(f"Saved chart to {out_path}")


if __name__ == "__main__":
    main()
