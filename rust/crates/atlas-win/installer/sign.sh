#!/usr/bin/env bash
# Signs a release description for Atlas Native's updater: <file>.sig = base64(signature over
# "atlas-pc-update-v1\n" + the file's exact bytes), SHA-256, with the private key in <key.pem> (RSA, EC P-256 or
# Ed25519). The app checks it against the public key built into it (src/platform/verify.rs).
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
base64 < "$tmp.sig" | tr -d '\n' > "$file.sig"
echo "signed $(basename "$file") ($(wc -c < "$file.sig") bytes of signature)"
