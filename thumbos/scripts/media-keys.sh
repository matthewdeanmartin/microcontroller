#!/usr/bin/env bash
# Local to this build tree. No machine trust store changes.
set -euo pipefail
umask 077
mkdir -p ../.local/media
cd ../.local/media
if [[ ! -f ready ]]; then
    export MSYS2_ARG_CONV_EXCL='*'
    openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 3650 \
      -subj /CN=thumbOS-Local-CA -addext basicConstraints=critical,CA:TRUE \
      -keyout ca.key -out ca.pem
    openssl req -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes \
      -subj /CN=chonkster.local -keyout server.key -out server.csr
    printf '%s\n' 'subjectAltName=DNS:chonkster.local' 'extendedKeyUsage=serverAuth' 'basicConstraints=CA:FALSE' > server.ext
    openssl x509 -req -days 825 -in server.csr -CA ca.pem -CAkey ca.key \
      -CAcreateserial -extfile server.ext -out server.pem
    openssl x509 -in server.pem -outform DER -out cert.der
    openssl ec -in server.key -outform DER -out key.der
    openssl rand -hex 32 > write.token
    openssl rand -hex 24 > read.token
    rm -f ca.key server.key server.csr
    touch ready
fi
# Independent per-volume file grants and a separate privileged native display.
for grant in direct owner sd sd-edit flash flash-edit shoji matt matt-write; do
    if [[ ! -s "$grant.token" ]]; then
        openssl rand -hex 24 > "$grant.token"
    fi
done
openssl verify -CAfile ca.pem server.pem >/dev/null
