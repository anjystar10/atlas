#!/usr/bin/env bash
# Rust's HTTPS on a real Android, from the real APK (P2-R15): a public server works, a bad certificate is refused with
# nothing sent. Then a picture of Me → About, for a look at it. Usage: https_on_device.sh APK TEST_APK OUTDIR
set -u
APK=$1; T=$2; OUT=$3; PKG=com.anjy.atlas; mkdir -p "$OUT"
adb install -r -g "$APK" > /dev/null && adb install -r "$T" > /dev/null || { echo "::error::install"; exit 1; }
# a server with a certificate it made itself, on the runner (10.0.2.2 from the emulator); it writes down every request
openssl req -x509 -newkey rsa:2048 -nodes -days 2 -subj "/CN=10.0.2.2" -addext "subjectAltName=IP:10.0.2.2" -keyout "$OUT/k.pem" -out "$OUT/c.pem" 2> /dev/null
cat > "$OUT/server.py" <<'PY'
import http.server, ssl, sys
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self): open(sys.argv[3], "a").write(self.command + " " + self.path + "\n"); self.send_response(200); self.end_headers()
    do_POST = do_GET
s = http.server.ThreadingHTTPServer(("0.0.0.0", 8443), H)
c = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER); c.load_cert_chain(sys.argv[2], sys.argv[1])
s.socket = c.wrap_socket(s.socket, server_side=True, do_handshake_on_connect=False); s.serve_forever()
PY
rm -f "$OUT/requests.txt"; python3 "$OUT/server.py" "$OUT/k.pem" "$OUT/c.pem" "$OUT/requests.txt" 2> "$OUT/server.log" & SRV=$!
sleep 2
curl -sk https://127.0.0.1:8443/up > /dev/null; grep -q "GET /up" "$OUT/requests.txt" || { echo "::error::the bad server didn't start"; exit 1; }
adb shell am instrument -w -e set https -e good https://example.com -e bad https://10.0.2.2:8443 $PKG.test/$PKG.FilesOnDevice | tee "$OUT/https.txt"
kill $SRV
echo "the bad server saw: $(tr '\n' ',' < "$OUT/requests.txt")"
[ "$(wc -l < "$OUT/requests.txt")" = 1 ] || { echo "::error::a request reached a server with a bad certificate"; exit 1; }
grep -q "HTTPS ON DEVICE OK" "$OUT/https.txt" || { echo "::error::Rust's HTTPS on Android"; adb logcat -d -s AtlasCore:I | tail; exit 1; }

adb shell am instrument -w -e set touch $PKG.test/$PKG.FilesOnDevice | tee "$OUT/touch.txt"
grep -q "TOUCH ON DEVICE OK" "$OUT/touch.txt" || { echo "::error::two fingers on a swipe page"; exit 1; }

# Me → About, as the user sees it
adb shell am start -W -n $PKG/.MainActivity > /dev/null; sleep 6
tap() { adb shell uiautomator dump /sdcard/u.xml > /dev/null 2>&1; adb pull /sdcard/u.xml "$OUT/u.xml" > /dev/null 2>&1
  python3 - "$OUT/u.xml" "$1" <<'PY'
import re, sys
for n in re.findall(r"<node[^>]*>", open(sys.argv[1], encoding="utf-8").read()):
    if re.search(r'(?:text|content-desc)="' + re.escape(sys.argv[2]) + '"', n):
        a, b, c, d = map(int, re.search(r'bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', n).groups()); print((a + c) // 2, (b + d) // 2); break
PY
}
for t in "Not Now" "Skip" "Me"; do P=$(tap "$t"); [ -n "$P" ] && adb shell input tap $P && sleep 2; done
SZ=$(adb shell wm size | grep -oE "[0-9]+x[0-9]+" | tail -1); W=${SZ%x*}; H=${SZ#*x}
for _ in $(seq 40); do adb shell input swipe $((W/2)) $((H*3/4)) $((W/2)) $((H/5)) 80; done; sleep 2
adb exec-out screencap -p > "$OUT/about.png"
python3 -m pip -q install pillow 2> /dev/null; python3 -c "
from PIL import Image; import base64, io
i = Image.open('$OUT/about.png').convert('RGB'); i.thumbnail((420, 940)); b = io.BytesIO(); i.save(b, 'JPEG', quality=60)
print('ABOUT-PNG ' + base64.b64encode(b.getvalue()).decode())" || true
P=$(tap "Use the New Engine"); echo "About is on screen: ${P:-not found}"
exit 0
