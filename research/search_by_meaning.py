#!/usr/bin/env python3
"""Would a small model that turns texts into vectors find declarations better than the graph?

usage: search_by_meaning.py <llama-server> <Qwen3-Embedding-0.6B-Q8_0.gguf> <lean library, .../src/lean/Init> <candidates.jsonl> <out.json>
The candidates come from: cargo run --release -p gm_graph --example candidates -- <lean library> research/data/search-questions.json
It sorts the 30 first answers of the graph anew. Questions that were used while the graph was tuned are left out.
"""
import json, pathlib, socket, subprocess, sys, time, urllib.request

def main():
    program, model, library, candidates, out = sys.argv[1:]; library = pathlib.Path(library)
    with socket.socket() as free: free.bind(("127.0.0.1", 0)); port = free.getsockname()[1]
    server = subprocess.Popen([program, "-m", model, "--embedding", "--pooling", "last", "--host", "127.0.0.1", "--port", str(port), "-c", "8192", "-ub", "2048", "-np", "4"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({})); base = f"http://127.0.0.1:{port}"
    def vectors(texts):
        request = urllib.request.Request(base + "/v1/embeddings", json.dumps({"input": texts}).encode(), {"content-type": "application/json"})
        return [item["embedding"] for item in json.load(opener.open(request))["data"]]
    def shown(name, module, line):
        for folder in (library, library.parent):
            if (folder / module).exists(): return f"{name}: " + " ".join((folder / module).read_text().split("\n")[line - 1:line + 3])[:200]
        return name
    try:
        for _ in range(300):
            try: opener.open(base + "/health"); break
            except OSError: time.sleep(1)
        rows = [row for row in map(json.loads, open(candidates)) if row["set"] != "tuned"]; right = {}; start = time.monotonic()
        for row in rows:
            found = row["found"]; places = range(len(found))
            asked = vectors(["Instruct: Given a question about mathematics, retrieve the Lean declaration that answers it\nQuery:" + row["question"]])[0]
            like = [sum(a * b for a, b in zip(asked, vector)) for vector in vectors([shown(*item) for item in found])]
            meaning = sorted(places, key=lambda place: -like[place]); rank = {place: at for at, place in enumerate(meaning)}
            both = sorted(places, key=lambda place: -(1 / (10 + place) + 1 / (10 + rank[place])))
            for name, order in (("graph", places), ("meaning", meaning), ("both", both)):
                for most in (5, 10):
                    key = f"{name}, right answer in the first {most}"
                    right[key] = right.get(key, 0) + any(found[place][0] in row["answers"] for place in list(order)[:most])
        result = {"questions": len(rows), **right, "seconds for each question": round((time.monotonic() - start) / len(rows), 1)}
        pathlib.Path(out).write_text(json.dumps(result, indent=1) + "\n"); print(result)
    finally: server.terminate()

if __name__ == "__main__": main()
