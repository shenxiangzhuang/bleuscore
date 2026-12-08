# Tokenizer13a source:
#   https://github.com/mjpost/sacrebleu/blob/master/sacrebleu/tokenizers/tokenizer_13a.py
#   Copyright 2020 SacreBLEU Authors (Apache-2.0)
# BLEU source:
#   https://github.com/tensorflow/nmt/blob/master/nmt/scripts/bleu.py
#   https://github.com/huggingface/evaluate/blob/main/metrics/bleu/bleu.py
#   Copyright 2017 Google Inc. (Apache-2.0)

"""Pure-Python reference implementation matching HuggingFace evaluate's BLEU metric."""

from __future__ import annotations

import collections
import math
import re
from functools import lru_cache


class TokenizerRegexp:
    def __init__(self) -> None:
        self._re = [
            (re.compile(r"([\{-\~\[-\` -\&\(-\+\:-\@\/])"), r" \1 "),
            (re.compile(r"([^0-9])([\.,])"), r"\1 \2 "),
            (re.compile(r"([\.,])([^0-9])"), r" \1 \2"),
            (re.compile(r"([0-9])(-)"), r"\1 \2 "),
        ]

    @lru_cache(maxsize=2**16)
    def __call__(self, line: str) -> list[str]:
        for pattern, repl in self._re:
            line = pattern.sub(repl, line)
        return line.split()


class Tokenizer13a:
    def __init__(self) -> None:
        self._post_tokenizer = TokenizerRegexp()

    @lru_cache(maxsize=2**16)
    def __call__(self, line: str) -> list[str]:
        line = line.replace("<skipped>", "")
        line = line.replace("-\n", "")
        line = line.replace("\n", " ")

        if "&" in line:
            line = line.replace("&quot;", '"')
            line = line.replace("&amp;", "&")
            line = line.replace("&lt;", "<")
            line = line.replace("&gt;", ">")

        return self._post_tokenizer(f" {line} ")


def _get_ngrams(segment: list[str], max_order: int) -> collections.Counter[tuple[str, ...]]:
    ngram_counts: collections.Counter[tuple[str, ...]] = collections.Counter()
    for order in range(1, max_order + 1):
        for i in range(0, len(segment) - order + 1):
            ngram_counts[tuple(segment[i : i + order])] += 1
    return ngram_counts


def compute_bleu(
    reference_corpus: list[list[str]],
    translation_corpus: list[str],
    max_order: int = 4,
    smooth: bool = False,
) -> tuple[float, list[float], float, float, int, int]:
    matches_by_order = [0] * max_order
    possible_matches_by_order = [0] * max_order
    reference_length = 0
    translation_length = 0

    tokenizer = Tokenizer13a()
    tokenized_refs = [[tokenizer(r) for r in ref] for ref in reference_corpus]
    tokenized_preds = [tokenizer(p) for p in translation_corpus]

    for references, translation in zip(tokenized_refs, tokenized_preds):
        reference_length += min(len(r) for r in references)
        translation_length += len(translation)

        merged_ref_ngram_counts: collections.Counter[tuple[str, ...]] = collections.Counter()
        for reference in references:
            merged_ref_ngram_counts |= _get_ngrams(reference, max_order)
        translation_ngram_counts = _get_ngrams(translation, max_order)
        overlap = translation_ngram_counts & merged_ref_ngram_counts
        for ngram, count in overlap.items():
            matches_by_order[len(ngram) - 1] += count
        for order in range(1, max_order + 1):
            possible_matches = len(translation) - order + 1
            if possible_matches > 0:
                possible_matches_by_order[order - 1] += possible_matches

    precisions = [0.0] * max_order
    for i in range(max_order):
        if smooth:
            precisions[i] = (matches_by_order[i] + 1.0) / (possible_matches_by_order[i] + 1.0)
        elif possible_matches_by_order[i] > 0:
            precisions[i] = float(matches_by_order[i]) / possible_matches_by_order[i]
        else:
            precisions[i] = 0.0

    if min(precisions) > 0:
        p_log_sum = sum((1.0 / max_order) * math.log(p) for p in precisions)
        geo_mean = math.exp(p_log_sum)
    else:
        geo_mean = 0.0

    ratio = float(translation_length) / reference_length if reference_length > 0 else 0.0
    if ratio > 1.0:
        bp = 1.0
    elif ratio == 0.0:
        bp = 0.0
    else:
        bp = math.exp(1.0 - 1.0 / ratio)

    bleu = geo_mean * bp
    return bleu, precisions, bp, ratio, translation_length, reference_length
