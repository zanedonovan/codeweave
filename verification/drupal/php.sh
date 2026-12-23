#!/usr/bin/env bash
# Optional Debian amd64 verifier dependency, extracted in a fresh scratch directory.
set -euo pipefail
out=${1:?supply an empty scratch directory}; mkdir -p "$out"; cd "$out"; test ! -e unpacked
base=https://deb.debian.org/debian
mkdir -p gnupg; chmod 700 gnupg
curl -fsSL "$base/dists/trixie/InRelease" -o InRelease
gpg --no-options --homedir "$PWD/gnupg" --no-default-keyring --keyring /usr/share/keyrings/debian-archive-keyring.gpg --batch --status-fd 1 --verify InRelease >signed.txt
curl -fsSL "$base/dists/trixie/main/binary-amd64/Packages.xz" -o Packages.xz
awk '$3=="main/binary-amd64/Packages.xz" && length($1)==64 {print $1"  Packages.xz"}' InRelease | sha256sum --check
for tuple in 'php8.4-cli php 111191e9eec53db65198f9a38a15dcbd498935be88e2fa83336ba142fd5ae152' 'libargon2-1 argon a54a6640be69c29c1e43b14ee464484a6f20e33fe73200c02949cfeb03228547'; do
  read -r pkg label pinned <<< "$tuple"
  xz -dc Packages.xz | sed -n "/^Package: ${pkg//./\\.}\$/,/^\$/p" > "$label.stanza"
  path=$(sed -n 's/^Filename: //p' "$label.stanza")
  test "$(sed -n 's/^SHA256: //p' "$label.stanza")" = "$pinned"
  curl -fsSL "$base/$path" -o "$label.deb"
  printf '%s  %s.deb\n' "$pinned" "$label" | sha256sum --check
  dpkg-deb -x "$label.deb" unpacked
done
