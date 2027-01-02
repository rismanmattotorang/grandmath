#!/usr/bin/env python3
"""Sums up runs of `grandmath-cli ai eval … --write <file>`.
usage: local_evals.py research/data/local-evals/*.jsonl"""
import collections, json, pathlib, statistics, sys

for name in sys.argv[1:]:
    rows = [row for row in map(json.loads, open(name)) if "id" in row]
    good = [row for row in rows if row["outcome"]["good"]]
    by_code = sum(row["used"]["output"] == 0 for row in good)  # no model wrote a word
    missed = [row["id"] for row in rows if row["outcome"]["good"] is False]
    unjudged = sum(row["outcome"]["good"] is None for row in rows)  # for a person to read
    print(f"{pathlib.Path(name).stem}: {len(good)} of {len(rows)} good, {unjudged} to read, {by_code} by code alone, median {statistics.median(row['seconds'] for row in rows):.0f} s. Missed: {', '.join(missed) or 'none'}")
    print("  outcomes:", ", ".join(f"{count} {kind}" for kind, count in collections.Counter(row["outcome"]["outcome"] for row in rows).most_common()))
