#!/usr/bin/env python3
"""Sums up runs of `grandmath-cli ai eval … --write <file>`.
usage: local_evals.py research/data/local-evals/*.jsonl"""
import json, pathlib, statistics, sys

for name in sys.argv[1:]:
    rows = [row for row in map(json.loads, open(name)) if "id" in row]
    good = [row for row in rows if row["outcome"]["good"]]
    by_code = sum(row["used"]["output"] == 0 for row in good)  # no model wrote a word
    missed = [row["id"] for row in rows if not row["outcome"]["good"]]
    print(f"{pathlib.Path(name).stem}: {len(good)} of {len(rows)}, {by_code} by code alone, median {statistics.median(row['seconds'] for row in rows):.0f} s. Missed: {', '.join(missed) or 'none'}")
