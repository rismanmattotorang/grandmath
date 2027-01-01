#!/usr/bin/env python3
"""Prints the heights of the first zeros of the zeta function in millionths, for
crates/gm_explore/src/zeros.rs. Needs mpmath.

usage: zeta_zeros.py [count] > data/zeta_zeros.csv
"""
import sys
import mpmath

for n in range(1, int(sys.argv[1] if len(sys.argv) > 1 else 100) + 1):
    print(n, int(mpmath.nint(mpmath.zetazero(n).imag * 10**6)), sep=",")
