#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
name="kiba-$version"
arch="$(uname -m)"
dest="$name-linux-$arch"
mkdir -p dist
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/$dest"
cp README.md LICENSE packaging/install.sh packaging/kiba.desktop packaging/kiba.svg target/release/kiba "$tmp/$dest/"
python3 packaging/notices.py > "$tmp/$dest/THIRD-PARTY-NOTICES.txt"
if grep -aFq "$HOME/" "$tmp/$dest/kiba"; then echo 'Recompile com packaging/build.sh' >&2; exit 1; fi
tar --owner=0 --group=0 --numeric-owner -C "$tmp" -czf "dist/$dest.tar.gz" "$dest"
tar --owner=0 --group=0 --numeric-owner --transform="s,^,$name/," -czf "dist/$name-source.tar.gz" README.md CHANGELOG.md LICENSE Cargo.toml Cargo.lock crates packaging docs .gitignore
cd dist
sha256sum "$dest.tar.gz" "$name-source.tar.gz" >SHA256SUMS
