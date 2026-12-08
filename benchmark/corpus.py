"""Real WMT machine-translation corpus loader for bleuscore benchmarks."""

from __future__ import annotations

import json
import os
from pathlib import Path

DATASET_ID = "RicardoRei/wmt-da-human-evaluation"
DEFAULT_CACHE_DIR = Path(
    os.environ.get("BLEUSCORE_BENCH_CACHE", Path.home() / ".cache" / "bleuscore-bench")
)


def load_wmt_corpus(
    max_pairs: int,
    *,
    streaming: bool = False,
    cache_dir: Path = DEFAULT_CACHE_DIR,
) -> tuple[list[str], list[list[str]], list[str]]:
    """Load `max_pairs` real WMT (mt, ref) sentence pairs.

    Returns:
        predictions: list[str] of length `max_pairs`
        references_hf: list[list[str]] formatted for bleuscore / HF evaluate
        references_flat: list[str] formatted for sacrebleu ([references_flat])
    """
    cache_file = cache_dir / f"wmt_da_{max_pairs}.jsonl"
    if cache_file.exists():
        predictions: list[str] = []
        references_hf: list[list[str]] = []
        references_flat: list[str] = []
        with cache_file.open("r", encoding="utf-8") as fh:
            for line in fh:
                mt, ref = json.loads(line)
                predictions.append(mt)
                references_hf.append([ref])
                references_flat.append(ref)
        if len(predictions) == max_pairs:
            return predictions, references_hf, references_flat

    from datasets import load_dataset

    ds = load_dataset(DATASET_ID, split="train", streaming=streaming)

    predictions = []
    references_hf = []
    references_flat = []

    if streaming:
        for row in ds:
            mt = row.get("mt")
            ref = row.get("ref")
            if isinstance(mt, str) and isinstance(ref, str) and mt.strip() and ref.strip():
                predictions.append(mt)
                references_hf.append([ref])
                references_flat.append(ref)
                if len(predictions) >= max_pairs:
                    break
    else:
        for mt, ref in zip(ds["mt"], ds["ref"]):
            if isinstance(mt, str) and isinstance(ref, str) and mt.strip() and ref.strip():
                predictions.append(mt)
                references_hf.append([ref])
                references_flat.append(ref)
                if len(predictions) >= max_pairs:
                    break

    if len(predictions) < max_pairs:
        raise RuntimeError(
            f"Requested {max_pairs} pairs from {DATASET_ID}, but only found {len(predictions)} valid pairs."
        )

    try:
        cache_dir.mkdir(parents=True, exist_ok=True)
        with cache_file.open("w", encoding="utf-8") as fh:
            for mt, ref in zip(predictions, references_flat):
                fh.write(json.dumps([mt, ref], ensure_ascii=False) + "\n")
    except OSError:
        pass

    return predictions, references_hf, references_flat
