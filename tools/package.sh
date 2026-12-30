#!/bin/bash
# Pack what `cargo build --release` made into one archive per program:
#   tools/package.sh linux-x86_64 dist hexfront hexfront-cli hexfront-server
# The graphical client gets its assets too, and what AI players need: the command
# line client, its guide and the example bot. On macOS it becomes an app, zipped.
# Windows gets the graphical client alone: hexfront-cli runs in WSL there.
set -euo pipefail
cd "$(dirname "$0")/.."
platform=$1 out=$2
shift 2
mkdir -p "$out"
out=$(cd "$out" && pwd)
built=${CARGO_TARGET_DIR:-target}/release
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export COPYFILE_DISABLE=1 # no ._ files from macOS

app() {
    local app=$work/Hexfront.app/Contents icons=$work/Hexfront.iconset version size
    version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)
    mkdir -p "$app/MacOS" "$app/Resources" "$icons"
    cp "$built/hexfront" "$built/hexfront-cli" "$app/MacOS/"
    cp -R assets LICENSE docs/PLAYING.md bots/bot.py "$app/Resources/"
    sed "s/VERSION/$version/" packaging/macos/Info.plist > "$app/Info.plist"
    for size in 16 32 128 256 512; do
        sips -z $size $size packaging/macos/icon.png --out "$icons/icon_${size}x$size.png" > /dev/null
        sips -z $((size * 2)) $((size * 2)) packaging/macos/icon.png --out "$icons/icon_${size}x$size@2x.png" > /dev/null
    done
    iconutil -c icns "$icons" -o "$app/Resources/Hexfront.icns"
    # Not a certificate, but Apple chips run nothing without a signature, and a
    # bundle whose signature doesn't fit its contents counts as damaged.
    codesign --force --sign - "$app/MacOS/hexfront-cli"
    codesign --force --sign - "$work/Hexfront.app"
    ditto -c -k --keepParent "$work/Hexfront.app" "$out/hexfront-$platform.zip"
}

for program in "$@"; do
    if [[ $program = hexfront && $platform = macos-* ]]; then
        app
        continue
    fi
    name=$program-$platform
    mkdir "$work/$name"
    if [[ $platform = windows-* ]]; then
        cp -R "$built/$program.exe" assets README.md LICENSE "$work/$name/"
        (cd "$work" && 7z a -tzip -bso0 "$(cygpath -w "$out")\\$name.zip" "$name")
        continue
    fi
    cp "$built/$program" README.md LICENSE "$work/$name/"
    case $program in
    hexfront) cp -R assets "$built/hexfront-cli" docs/PLAYING.md bots/bot.py "$work/$name/" ;;
    hexfront-cli) cp docs/PLAYING.md bots/bot.py "$work/$name/" ;;
    esac
    tar -czf "$out/$name.tar.gz" -C "$work" "$name"
done
ls -lh "$out"
