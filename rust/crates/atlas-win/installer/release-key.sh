#!/usr/bin/env bash
# The release key for Atlas Native's updates: the key CI already holds for the APK (signing/atlas.jks.enc, decrypted
# with the ATLAS_KEYSTORE_PASSWORD secret, alias "atlas"; app/build.gradle.kts). ROADMAP §2 rule 5: it exists only as
# CI's encrypted copy; this script runs only inside the release workflow and prints nothing secret.
#
#   release-key.sh public          prints update_key=<base64 DER SubjectPublicKeyInfo> (public: built into the app)
#   release-key.sh private <file>  writes the private key as PEM to <file>, readable by this user only (for sign.sh;
#                                  the workflow deletes it right after signing)
set -euo pipefail
: "${ATLAS_KEYSTORE_PASSWORD:?the release workflow passes the ATLAS_KEYSTORE_PASSWORD secret}"
repo="$(cd "$(dirname "$0")/../../../.." && pwd)"
work="$(mktemp -d)"; chmod 700 "$work"; trap 'rm -rf "$work"' EXIT
openssl enc -d -aes-256-cbc -pbkdf2 -iter 200000 -pass env:ATLAS_KEYSTORE_PASSWORD \
  -in "$repo/signing/atlas.jks.enc" -out "$work/atlas.jks"
keytool -importkeystore -noprompt -srckeystore "$work/atlas.jks" -srcalias atlas \
  -srcstorepass:env ATLAS_KEYSTORE_PASSWORD -srckeypass:env ATLAS_KEYSTORE_PASSWORD \
  -destkeystore "$work/k.p12" -deststoretype PKCS12 \
  -deststorepass:env ATLAS_KEYSTORE_PASSWORD -destkeypass:env ATLAS_KEYSTORE_PASSWORD > /dev/null 2>&1
case "${1:-}" in
  public)
    spki="$(openssl pkcs12 -in "$work/k.p12" -nokeys -clcerts -passin env:ATLAS_KEYSTORE_PASSWORD \
      | openssl x509 -pubkey -noout | openssl pkey -pubin -outform DER | base64 | tr -d '\n')"
    [ -n "$spki" ] || { echo "no public key found" >&2; exit 1; }
    echo "update_key=$spki"
    # its fingerprint, for the release notes and anyone checking (public information)
    echo "fingerprint: $(printf '%s' "$spki" | base64 -d | openssl dgst -sha256 | sed 's/.*= //')" >&2
    ;;
  private)
    out="${2:?where to write the key}"
    (umask 077; openssl pkcs12 -in "$work/k.p12" -nocerts -nodes -passin env:ATLAS_KEYSTORE_PASSWORD \
      | openssl pkey -out "$out")
    ;;
  *) echo "usage: release-key.sh public | private <file>" >&2; exit 2 ;;
esac
