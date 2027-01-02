"""Sizes of what is sent, in real tokens of his model (its tokenizer is public), and the table of the run. python -I report.py before/ after/ bench.json"""
import json, pathlib, sys
before, after, bench = (pathlib.Path(a) for a in sys.argv[1:4])
try:
    from tokenizers import Tokenizer
    tok = Tokenizer.from_file("tokenizer.json"); count = lambda t: len(tok.encode(t).ids); how = "tokens of Nemotron 3 Ultra"
except Exception as e:
    count = lambda t: round(len(t) / 4); how = f"tokens, estimated as a quarter of the letters ({type(e).__name__})"
def sizes(f):
    b = json.loads(f.read_text(encoding="utf-8")); m = b["messages"]
    s, mine, rest = m[0]["content"], m[-1]["content"], m[1:-1]
    return dict(KB=round(f.stat().st_size / 1024), tools=len(b["tools"]), instructions=count(s), tool_list=count(json.dumps(b["tools"], ensure_ascii=False)), history=sum(count(x["content"]) for x in rest), his_message_and_facts=count(mine))
r = json.loads(next(l for l in bench.read_text(encoding="utf-8").splitlines() if "BENCH {" in l).split("BENCH ", 1)[1])
print(f"Sizes in {how}\n\n| question | | KB | tools | instructions | tool list | history | his message and facts | all |\n|---|---|---|---|---|---|---|---|---|")
for q in ("plain", "mail", "trade", "doubt"):
    for name, d in (("before", before), ("now", after)):
        x = sizes(d / f"{q}.json"); t = [x[k] for k in ("instructions", "tool_list", "history", "his_message_and_facts")]
        print("| " + " | ".join(map(str, (q, name, x["KB"], x["tools"], *t, sum(t)))) + " |")
print("\n| first word after, ms | before | only the line kept ready | only less sent | now |\n|---|---|---|---|---|")
for q in ("plain", "mail", "trade", "doubt"): print("| " + " | ".join(map(str, (q, *(r[q][k] for k in ("before", "lineOnly", "lessOnly", "now"))))) + " |")
print("\nThe line itself:", json.dumps(r["line"]))
print("\nA line that was gone (the question's own answer, once, on one new line):", json.dumps(r["gone"]))
