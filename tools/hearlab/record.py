"""Record the fifty lines in your own voice, one at a time, so hearing engines can be compared on it.

  python tools/hearlab/record.py            opens the recorder in your browser; Ctrl+C here closes it
  python tools/hearlab/record.py --out DIR  saves somewhere else (never inside a git repository)

Standard library only. The page is served from this laptop to this laptop (127.0.0.1, a random port, a random token in
the address) and the recordings go nowhere but the folder: <id>.wav, 16 kHz mono 16-bit, the format Atlas sends.
"""
import argparse, array, hmac, io, json, os, re, secrets, sys, threading, time, wave, webbrowser
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

HERE = Path(__file__).resolve().parent
FONT = HERE.parents[1] / "desktop" / "renderer" / "fonts" / "onest.ttf"
RATE = 16000
LONGEST_S = 60
MAX_BODY = LONGEST_S * RATE * 2 + 4096
FRAME = RATE // 50      # 20 ms, as Atlas's own endpointer uses


def read_lines(path):
    out = {}
    for n, row in enumerate(Path(path).read_text(encoding="utf-8").splitlines(), 1):
        if not row.strip():
            continue
        i, tab, text = row.partition("\t")
        if not tab or not text.strip() or not re.fullmatch(r"[a-z0-9][a-z0-9_-]{0,39}", i):
            raise ValueError(f"{path} line {n}: expected id<TAB>text, the id in small letters, digits, _ or -")
        if i in out:
            raise ValueError(f"{path} line {n}: {i} is there twice")
        out[i] = text.strip()
    if not out:
        raise ValueError(f"{path} has no lines")
    return out


def inside_repo(folder):
    folder = Path(folder).resolve()
    return any((p / ".git").exists() for p in (folder, *folder.parents))


def pcm_of(data):
    """The samples of a 16 kHz mono 16-bit WAV, or ValueError."""
    try:
        with wave.open(io.BytesIO(data), "rb") as w:
            shape = (w.getframerate(), w.getnchannels(), w.getsampwidth(), w.getcomptype())
            frames, pcm = w.getnframes(), w.readframes(w.getnframes())
    except Exception as e:
        raise ValueError("not a WAV recording") from e
    if shape != (RATE, 1, 2, "NONE"):
        raise ValueError("not 16 kHz mono 16-bit")
    if len(pcm) != frames * 2 or not RATE // 10 <= frames <= LONGEST_S * RATE:
        raise ValueError("empty, incomplete or too long")
    return pcm


def warnings_for(pcm, text):
    """What sounds wrong with a take, in plain words. Empty means it looks fine."""
    s = array.array("h"); s.frombytes(pcm)
    if sys.byteorder == "big":
        s.byteswap()
    rms = [(sum(v * v for v in s[o:o + FRAME]) / FRAME) ** 0.5 / 32768 for o in range(0, len(s) - FRAME + 1, FRAME)]
    order = sorted(rms)
    loud = order[-min(5, len(order))]                       # a moment louder than one click
    floor = order[len(order) // 10]
    if loud < 0.006 or (loud < 0.02 and loud < 2.5 * floor):
        return ["I couldn't hear a voice in that one. Check the microphone, move closer, then redo it."]
    out = []
    if sum(1 for v in s if abs(v) >= 32700) >= 8:
        out.append("That was too loud and got distorted. Move back a little, then redo it.")
    line = 0.25 * loud
    if sum(1 for r in rms[:6] if r > line) >= 5:
        out.append("The start may be cut off. Redo it, and wait for \"Speak now\" before you talk.")
    if sum(1 for r in rms[-6:] if r > line) >= 5:
        out.append("The end may be cut off. Redo it, and finish the line before you press Stop.")
    if sum(1 for r in rms if r > line) * 0.02 < 0.09 * len(text.split()):
        out.append("That was very short for this line. Listen back and check that every word is there.")
    return out


class Takes:
    def __init__(self, folder, lines):
        self.folder, self.lines, self.lock = Path(folder), lines, threading.Lock()
        self.seen = {}
        self.folder.mkdir(parents=True, exist_ok=True)

    def path(self, i):
        if i not in self.lines:                             # only ids from the list ever become a file name
            raise KeyError(i)
        return self.folder / f"{i}.wav"

    def save(self, i, data):
        path, pcm = self.path(i), pcm_of(data)
        buf = io.BytesIO()
        with wave.open(buf, "wb") as w:
            w.setnchannels(1); w.setsampwidth(2); w.setframerate(RATE); w.writeframes(pcm)
        tmp = self.folder / f".{i}.{secrets.token_hex(4)}.part"
        with self.lock:
            try:
                with open(tmp, "wb") as f:
                    f.write(buf.getvalue()); f.flush(); os.fsync(f.fileno())
                for go in range(5):
                    try:
                        os.replace(tmp, path); break
                    except PermissionError:                 # Windows: something is reading the old take
                        if go == 4:
                            raise
                        time.sleep(0.1)
            finally:
                tmp.unlink(missing_ok=True)
        return warnings_for(pcm, self.lines[i])

    def state(self):
        rows = []
        for i, text in self.lines.items():
            row = {"id": i, "text": text, "done": False, "warnings": []}
            try:
                path = self.path(i); st = path.stat(); mark = (st.st_mtime_ns, st.st_size)
                if self.seen.get(i, (None,))[0] != mark:
                    self.seen[i] = (mark, warnings_for(pcm_of(path.read_bytes()), text))
                row.update(done=True, warnings=self.seen[i][1])
            except (OSError, ValueError):
                pass                                        # no take, or not a usable one: still to be recorded
            rows.append(row)
        return {"folder": str(self.folder), "lines": rows, "longest": LONGEST_S}


class Handler(BaseHTTPRequestHandler):
    server_version, sys_version, timeout = "hearlab", "", 20

    def log_message(self, *a):
        pass                                                # the address holds the token

    def reply(self, code, body=b"", kind="application/json", extra=()):
        if not isinstance(body, bytes):
            body = json.dumps(body).encode()
        if code >= 400:
            self.close_connection = True
        self.send_response(code)
        for k, v in (("Content-Type", kind), ("Content-Length", str(len(body))), ("Cache-Control", "no-store"),
                     ("X-Content-Type-Options", "nosniff"), ("Referrer-Policy", "no-referrer"),
                     ("X-Frame-Options", "DENY"), ("Cross-Origin-Resource-Policy", "same-origin"), *extra):
            self.send_header(k, v)
        self.end_headers()
        self.wfile.write(body)

    def drop_body(self):
        """Read and forget a refused recording, or Windows cuts the connection before the refusal arrives."""
        size = self.headers.get("Content-Length", "")
        if self.command == "POST" and re.fullmatch(r"[0-9]{1,12}", size) and int(size) <= MAX_BODY:
            try:
                self.rfile.read(int(size))
            except OSError:
                pass

    def refuse(self, code, why):
        self.drop_body()
        self.reply(code, {"error": why})

    def route(self, writing):
        """The part of the address after the token, or None once the request has been refused."""
        here = f"127.0.0.1:{self.server.server_address[1]}"
        origin = self.headers.get("Origin")
        if self.headers.get_all("Host") != [here] or (origin != f"http://{here}" if writing or origin else False):
            return self.refuse(403, "refused")
        token, _, rest = self.path.lstrip("/").partition("/")
        if not hmac.compare_digest(token.encode("utf-8", "replace"), self.server.token.encode()):
            return self.refuse(403, "refused")
        return rest

    def do_GET(self):
        rest = self.route(False)
        if rest is None:
            return
        if rest == "":
            nonce = secrets.token_urlsafe(12)
            csp = (f"default-src 'none'; script-src 'nonce-{nonce}'; style-src 'nonce-{nonce}'; font-src 'self'; "
                   "connect-src 'self'; media-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'")
            page = (HERE / "record.html").read_text(encoding="utf-8").replace("NONCE", nonce)
            return self.reply(200, page.encode(), "text/html; charset=utf-8", [("Content-Security-Policy", csp)])
        if rest == "state":
            return self.reply(200, self.server.takes.state())
        if rest == "onest.ttf" and FONT.is_file():
            return self.reply(200, FONT.read_bytes(), "font/ttf")
        m = re.fullmatch(r"take/([a-z0-9_-]+)(?:\?v=\d+)?", rest)
        try:
            if m:
                return self.reply(200, self.server.takes.path(m[1]).read_bytes(), "audio/wav")
        except (KeyError, OSError):
            pass
        self.reply(404, {"error": "not found"})

    def do_POST(self):
        rest = self.route(True)
        if rest is None:
            return
        m = re.fullmatch(r"take/([a-z0-9_-]+)", rest)
        if not m or m[1] not in self.server.takes.lines:
            return self.refuse(404, "not found")
        size = self.headers.get("Content-Length", "")
        if self.headers.get("Transfer-Encoding") or not re.fullmatch(r"[0-9]{1,12}", size):
            return self.reply(411, {"error": "no length given"})
        if int(size) > MAX_BODY:
            return self.reply(413, {"error": "too long"})
        try:
            data = self.rfile.read(int(size))
            if len(data) != int(size):
                return self.reply(400, {"error": "the recording didn't arrive whole"})
            self.reply(200, {"warnings": self.server.takes.save(m[1], data)})
        except ValueError as e:
            self.reply(400, {"error": str(e)})
        except TimeoutError:
            self.close_connection = True
        except OSError as e:
            self.reply(500, {"error": f"couldn't save it: {e.strerror or 'disk error'}"})


class Server(ThreadingHTTPServer):
    daemon_threads = True
    allow_reuse_address = False                             # on Windows, reuse would let another program share the port

    def handle_error(self, request, client_address):
        if not isinstance(sys.exc_info()[1], (ConnectionError, TimeoutError)):
            super().handle_error(request, client_address)


def make_server(lines, out):
    if inside_repo(out):
        raise ValueError(f"{out} is inside a git repository. Your voice must not end up in one: choose another folder.")
    s = Server(("127.0.0.1", 0), Handler)
    s.token, s.takes = secrets.token_urlsafe(24), Takes(out, lines)
    s.url = f"http://127.0.0.1:{s.server_address[1]}/{s.token}/"
    return s


def main():
    ap = argparse.ArgumentParser(description="Record the hearing test lines in your own voice.")
    ap.add_argument("--out", default=str(Path.home() / "Documents" / "Atlas voice test"))
    ap.add_argument("--lines", default=str(HERE / "fifty.tsv"))
    ap.add_argument("--no-open", action="store_true", help="print the address instead of opening the browser")
    a = ap.parse_args()
    try:
        s = make_server(read_lines(a.lines), a.out)
    except (ValueError, OSError) as e:
        sys.exit(str(e))
    print(f"Recordings are saved in: {a.out}\nThe recorder is at: {s.url}\n"
          "Keep this window open while you record. Press Ctrl+C here when you're finished.", flush=True)
    if not a.no_open:
        webbrowser.open(s.url)
    try:
        s.serve_forever()
    except KeyboardInterrupt:
        print("Closed. Your recordings are safe; run the same command to carry on.")
    finally:
        s.server_close()


if __name__ == "__main__":
    main()
