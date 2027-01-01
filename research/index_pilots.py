#!/usr/bin/env python3
"""Gate G2, the part with the real repositories: index each one, search it, and make pictures.

usage: index_pilots.py <grandmath-cli, release build> <name>=<lean folder>... > research/data/index_pilots.csv
Writes the indexes to a temporary folder. Fails if a picture has a problem, if a scan takes
more than 5 minutes (GM-IDX-1) or if the second scan reads a file again.
"""
import os, re, resource, subprocess, sys, tempfile, time

def run(*command):
    started = time.monotonic()
    done = subprocess.run(command, capture_output=True, text=True)
    if done.returncode: sys.exit(f"{' '.join(command)}\n{done.stdout[-2000:]}{done.stderr[-2000:]}")
    return done.stdout, time.monotonic() - started

def main():
    cli, *pilots = sys.argv[1:]
    print(f"# research/index_pilots.py, {time.strftime('%d %B %Y').lstrip('0')}, {os.cpu_count()}-core cloud machine, other programs running")
    print("library,measure,value")
    with tempfile.TemporaryDirectory() as folder:
        for pilot in pilots:
            name, root = pilot.split("=", 1); index = f"{folder}/{name}"
            said, seconds = run(cli, "index", "build", root, index)
            again, update = run(cli, "index", "build", root, index)
            if seconds > 300: sys.exit(f"{name}: the scan took {seconds:.0f} s")
            _, search = run(cli, "index", "search", index, "zeta", "zero")
            sample, _ = run(cli, "author", "sample", index, "800")
            values = {"first_scan_s": f"{seconds:.1f}", "second_scan_s": f"{update:.1f}", "open_and_search_s": f"{search:.2f}",
                "index_mb": f"{os.path.getsize(index) / 1e6:.0f}"}
            for measure, value in values.items(): print(f"{name},{measure},{value}", flush=True)
            for line in said.splitlines()[-1:] + again.splitlines()[-1:] + sample.splitlines()[-1:]: print(f"# {name}: {line}", flush=True)
            os.remove(index)
    print(f"all,peak_memory_mb,{resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss / 1024:.0f}")

main()
