#!/usr/bin/env bash
# Signs a release description for Atlas Native's updater, in place: <file> becomes
# {"description": "<its exact text>", "sig": "<base64>"}, where sig is over "atlas-pc-update-v1\n" + that text,
# SHA-256, with the private key in <key.pem> (RSA, EC P-256 or Ed25519). One file, so publishing a release can't
# leave a new description beside an old signature. The app checks it against the public key built into it (src/platform/verify.rs).
#
# The key file is read and nothing about it is printed. In the release workflow it is the release key, decrypted
# from signing/atlas.jks.enc for this one step and deleted after; in the end-to-end test, a key made for the run.
set -euo pipefail
key="$1"; file="$2"
tmp="$(mktemp)"; trap 'rm -f "$tmp" "$tmp.sig"' EXIT
{ printf 'atlas-pc-update-v1\n'; cat "$file"; } > "$tmp"
if openssl pkey -in "$key" -noout -text_pub 2>/dev/null | grep -q '^ED25519'; then
  openssl pkeyutl -sign -inkey "$key" -rawin -in "$tmp" -out "$tmp.sig"
else
  openssl dgst -sha256 -sign "$key" -out "$tmp.sig" "$tmp"
fi
py="$(command -v python3 || command -v python)"
"$py" - "$file" "$tmp.sig" <<'PY'
import base64, json, sys
text = open(sys.argv[1], "rb").read().decode("utf-8")
sig = base64.b64encode(open(sys.argv[2], "rb").read()).decode("ascii")
with open(sys.argv[1], "w", encoding="utf-8", newline="\n") as f:
    json.dump({"description": text, "sig": sig}, f, ensure_ascii=False)
PY
echo "signed $(basename "$file")"
