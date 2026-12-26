#!/bin/sh
# Pack what `cargo build --release` made into one archive per program:
#   tools/package.sh linux-x86_64 dist hexfront hexfront-cli hexfront-server
# The graphical client looks for its assets beside itself, so it gets them too.
set -eu
cd "$(dirname "$0")/.."
platform=$1 out=$2
shift 2
mkdir -p "$out"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export COPYFILE_DISABLE=1 # no ._ files from macOS
for program in "$@"; do
    name=$program-$platform
    mkdir "$work/$name"
    cp "${CARGO_TARGET_DIR:-target}/release/$program" README.md LICENSE "$work/$name/"
    case $program in
    hexfront) cp -R assets "$work/$name/" ;;
    hexfront-cli) cp docs/PLAYING.md "$work/$name/" ;;
    esac
    tar -czf "$out/$name.tar.gz" -C "$work" "$name"
done
ls -lh "$out"
