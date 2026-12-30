#!/bin/bash
# Try the packages in a folder the way someone who downloaded them would:
#   tools/smoke.sh dist linux-x86_64 shot.png
# Starts each program there is; the graphical client leaves a screenshot. That
# works without a graphics card if there is a software Vulkan driver.
set -euo pipefail
packages=$(cd "$1" && pwd) platform=$2 shot=$3
case $shot in /*) ;; *) shot=$PWD/$shot ;; esac
work=$(mktemp -d)
started=()
finish() {
    for p in ${started[@]+"${started[@]}"}; do kill "$p" 2>/dev/null || true; done
    rm -rf "$work"
}
trap finish EXIT
cd "$work"
if [[ $platform = windows-* ]]; then
    7z x -bso0 "$(cygpath -w "$packages/hexfront-$platform.zip")"
    echo "== hexfront: a screenshot"
    "./hexfront-$platform/hexfront.exe" --screenshot "$(cygpath -w "$shot")" --quick --seed 11 --time 0.4 > client.txt 2>&1 || { cat client.txt; exit 1; }
    grep -E 'AdapterInfo|entered match' client.txt
    if grep -E 'ERROR|panicked' client.txt; then exit 1; fi
    test -s "$shot" || { cat client.txt; exit 1; }
    echo "All there and working"
    exit 0
fi
for f in "$packages"/*-"$platform".tar.gz; do tar -xzf "$f"; done
app=$packages/hexfront-$platform.zip
run() { local p=$1; shift; "./$p-$platform/$p" "$@"; }
expect() { grep -q -- "$1" "$2" || { echo "Expected \"$1\" in:"; cat "$2"; exit 1; }; }

echo "== hexfront-cli: a practice match"
printf '%s\n' 'practice --seed 7' ready 'speed 4' deploy 'wait 20' status quit | run hexfront-cli play > cli.txt
expect 'Command Hub' cli.txt

echo "== hexfront-cli: a match kept in the background"
run hexfront-cli practice --seed 7 --session smoke > background.txt
run hexfront-cli leave --session smoke >> background.txt
expect 'seed "7"' background.txt

echo "== JSON for scripts, and the example bot"
printf '%s\n' 'practice --seed 7' ready menu quit | run hexfront-cli play --json > json.txt
python3 -c 'import json, sys; lines = [json.loads(l) for l in open("json.txt")]; assert lines[2]["items"], lines' || { cat json.txt; exit 1; }
python3 "hexfront-cli-$platform/bot.py" --help > bot.txt
expect 'computer opponent' bot.txt

if [ -d "hexfront-server-$platform" ]; then
    echo "== hexfront-index and hexfront-server"
    HEXFRONT_INDEX_PORT=17770 HEXFRONT_ALLOW_PRIVATE=1 "./hexfront-index-$platform/hexfront-index" > index.txt 2>&1 &
    started+=($!)
    sleep 1
    HEXFRONT_PORT=17777 HEXFRONT_NAME='Smoke test' HEXFRONT_INDEX=http://127.0.0.1:17770 HEXFRONT_URL=ws://127.0.0.1:17777/ws \
        "./hexfront-server-$platform/hexfront-server" > server.txt 2>&1 &
    started+=($!)
    sleep 3
    run hexfront-cli servers --index http://127.0.0.1:17770 --session smoke > servers.txt || { cat servers.txt index.txt server.txt; exit 1; }
    expect 'Smoke test' servers.txt
    printf '%s\n' 'create --server 127.0.0.1:17777 --name Smoke' status leave quit | run hexfront-cli play > online.txt
    expect 'Smoke' online.txt
fi

echo "== hexfront: a screenshot"
options=(--screenshot "$shot" --quick --seed 11 --time 0.4)
if [ -f "$app" ]; then
    ditto -x -k "$app" .
    codesign --verify --deep --strict --verbose=2 Hexfront.app
    test -s Hexfront.app/Contents/Resources/Hexfront.icns
    # What AI players use comes along.
    Hexfront.app/Contents/MacOS/hexfront-cli help > help.txt
    expect 'Getting into a match' help.txt
    test -s Hexfront.app/Contents/Resources/PLAYING.md
    python3 Hexfront.app/Contents/Resources/bot.py --help > bot.txt
    # The way Finder does it, but for the options.
    open -W -n --stdout "$PWD/client.txt" --stderr "$PWD/client.txt" Hexfront.app --args "${options[@]}" || { cat client.txt; exit 1; }
else
    test -x "hexfront-$platform/hexfront-cli" && test -s "hexfront-$platform/bot.py"
    run hexfront "${options[@]}" > client.txt 2>&1 || { cat client.txt; exit 1; }
fi
grep -E 'AdapterInfo|entered match' client.txt
if grep -E 'ERROR|panicked' client.txt; then exit 1; fi
test -s "$shot" || { cat client.txt; exit 1; }
echo "All there and working"
