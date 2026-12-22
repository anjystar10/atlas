#!/usr/bin/env python3
"""Generates tools/brain-stub-fixtures.json directly from tools/deep/stub.py's own tables and helpers (P3-R5).

Usage:
    python3 tools/make-brain-stub-fixtures.py
    python3 tools/make-brain-stub-fixtures.py --check
"""
import importlib.util
import json
import os
import sys
import types

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
STUB_PATH = os.path.join(ROOT, "tools", "deep", "stub.py")
OUT_PATH = os.path.join(ROOT, "tools", "brain-stub-fixtures.json")


def load_stub_module():
    # stub.py parses sys.argv[1:3] and calls serve_forever() at import time, so extract everything before ThreadingHTTPServer.
    with open(STUB_PATH, "r", encoding="utf-8") as f:
        src = f.read()
    # Replace startup lines and serve_forever without modifying stub.py.
    src = src.replace("PORT, OUT = int(sys.argv[1]), sys.argv[2]", "PORT, OUT = 0, ''")
    src = src.replace("os.makedirs(OUT, exist_ok=True)", "")
    marker = "ThreadingHTTPServer("
    idx = src.rfind(marker)
    if idx != -1:
        src = src[:idx]
    mod = types.ModuleType("atlas_deep_stub")
    mod.__file__ = STUB_PATH
    exec(compile(src, STUB_PATH, "exec"), mod.__dict__)
    return mod


def build_fixtures():
    stub = load_stub_module()
    styles = ["gemini", "openai", "anthropic"]
    err_tables = {
        "gemini": stub.GEMINI_ERR,
        "openai": stub.OPENAI_ERR,
        "anthropic": stub.ANTHROPIC_ERR,
    }
    cases = {}
    for style in styles:
        style_cases = {}
        # Text modes
        ok_body = stub.text_answer(style, "Stub reply: all good. Привет 👋")
        md_body = stub.text_answer(style, stub.MD)
        long_body = stub.text_answer(style, stub.LONG)
        # Stabilize timestamp in OpenAI responses for deterministic fixture diffs
        for b in (ok_body, md_body, long_body):
            if style == "openai":
                b["created"] = 1700000000
        style_cases["ok"] = {"status": 200, "content_type": "application/json", "body": json.dumps(ok_body, ensure_ascii=False)}
        style_cases["md"] = {"status": 200, "content_type": "application/json", "body": json.dumps(md_body, ensure_ascii=False)}
        style_cases["long"] = {"status": 200, "content_type": "application/json", "body": json.dumps(long_body, ensure_ascii=False)}
        # Error modes directly from stub.py tables
        for mode in ("429", "500", "503", "400key", "403"):
            code, body = err_tables[style][mode]
            style_cases[mode] = {"status": code, "content_type": "application/json", "body": json.dumps(body, ensure_ascii=False)}
        # HTML 502, malformed, empty, maxtokens, tool
        style_cases["html502"] = {
            "status": 502,
            "content_type": "text/html",
            "body": "<html><head><title>502 Bad Gateway</title></head><body><center><h1>502 Bad Gateway</h1></center><hr><center>nginx</center></body></html>",
        }
        style_cases["malformed"] = {
            "status": 200,
            "content_type": "application/json",
            "body": '{"candidates": [{"content": {"role": "model", "parts": [{"text": "cut of',
        }
        if style == "gemini":
            empty = {"promptFeedback": {"blockReason": "SAFETY", "safetyRatings": []}}
            maxtokens = {"candidates": [{"content": {"role": "model"}, "finishReason": "MAX_TOKENS", "index": 0}]}
        elif style == "openai":
            empty = {"id": "x", "object": "chat.completion", "choices": []}
            maxtokens = {"id": "x", "object": "chat.completion", "choices": [{"index": 0, "message": {"role": "assistant", "content": ""}, "finish_reason": "length"}]}
        else:
            empty = {"type": "message", "role": "assistant", "content": [], "stop_reason": "refusal"}
            maxtokens = {"type": "message", "role": "assistant", "content": [], "stop_reason": "max_tokens"}
        style_cases["empty"] = {"status": 200, "content_type": "application/json", "body": json.dumps(empty, ensure_ascii=False)}
        style_cases["maxtokens"] = {"status": 200, "content_type": "application/json", "body": json.dumps(maxtokens, ensure_ascii=False)}
        tool_body = stub.tool_answer(style, "open_app", {"name": "Settings"})
        if style == "openai":
            tool_body["created"] = 1700000000
        style_cases["tool"] = {"status": 200, "content_type": "application/json", "body": json.dumps(tool_body, ensure_ascii=False)}
        cases[style] = style_cases
    return {"source": "tools/deep/stub.py", "styles": cases}


def main():
    check = "--check" in sys.argv[1:]
    data = build_fixtures()
    rendered = json.dumps(data, ensure_ascii=False, indent=2) + "\n"
    if check:
        if not os.path.exists(OUT_PATH):
            print(f"MISSING {OUT_PATH}", file=sys.stderr)
            return 1
        with open(OUT_PATH, "r", encoding="utf-8", newline="") as f:
            existing = f.read().replace("\r\n", "\n")
        if existing != rendered:
            print(f"STALE {OUT_PATH}; run python3 tools/make-brain-stub-fixtures.py", file=sys.stderr)
            return 1
        print("brain-stub-fixtures.json is current")
        return 0
    with open(OUT_PATH, "w", encoding="utf-8", newline="\n") as f:
        f.write(rendered)
    print(f"Wrote {OUT_PATH} ({len(rendered)} bytes)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
