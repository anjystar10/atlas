"""The voices' files for the check on an emulator that has no network: fetched on the CI machine, each held to the size and SHA-256 of tools/voices.json, and handed to the phone
at 127.0.0.1 (adb reverse), slowly enough that a download can be stopped halfway, and from the middle when asked to go on.
  voice-shelf.py fetch DIR          voice-shelf.py serve DIR PORT"""
import hashlib, http.server, json, pathlib, sys, time, urllib.parse, urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[2]
SPEED = 4_000_000  # bytes a second


def files():
    """Every file of every voice and part a phone uses, by its address."""
    d = json.loads((ROOT / "tools/voices.json").read_text(encoding="utf-8"))
    lists = [v["files"] for v in d["voices"]] + [p["files"] for k, p in d["parts"].items() if not k.startswith("engine-win")]
    return {f["url"]: f for l in lists for f in l}


def good(path, f):
    return path.exists() and path.stat().st_size == f["size"] and hashlib.sha256(path.read_bytes()).hexdigest() == f["sha256"]


def fetch(shelf):
    shelf.mkdir(parents=True, exist_ok=True)
    for url, f in files().items():
        at = shelf / f["sha256"]
        for wait in (0, 3, 10, 30):
            if good(at, f):
                break
            time.sleep(wait)
            try:
                with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "Atlas"}), timeout=120) as r:
                    at.write_bytes(r.read())
            except OSError as e:
                print(f"{f['path']}: {e}")
        if not good(at, f):
            sys.exit(f"{f['path']} could not be fetched, or isn't the file on the list")
    print(f"{len(files())} files, all as on the list")


def serve(shelf, port):
    known = files()

    class Shelf(http.server.BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def do_GET(self):
            f = known.get(urllib.parse.parse_qs(urllib.parse.urlsplit(self.path).query).get("u", [""])[0])
            if not f:
                return self.send_error(404)
            data, want = (shelf / f["sha256"]).read_bytes(), self.headers.get("Range", "")
            start = int(want[6:].split("-")[0]) if want.startswith("bytes=") else 0
            if want and start >= len(data):
                return self.send_error(416)
            self.send_response(206 if want else 200)
            self.send_header("Content-Length", str(len(data) - start))
            if want:
                self.send_header("Content-Range", f"bytes {start}-{len(data) - 1}/{len(data)}")
            self.end_headers()
            try:
                for i in range(start, len(data), 1 << 16):
                    self.wfile.write(data[i : i + (1 << 16)])
                    time.sleep((1 << 16) / SPEED)
            except OSError:
                self.close_connection = True  # (stopped on the phone)

        def log_message(self, *_):
            pass

    http.server.ThreadingHTTPServer(("127.0.0.1", port), Shelf).serve_forever()


if __name__ == "__main__":
    fetch(pathlib.Path(sys.argv[2])) if sys.argv[1] == "fetch" else serve(pathlib.Path(sys.argv[2]), int(sys.argv[3]))
