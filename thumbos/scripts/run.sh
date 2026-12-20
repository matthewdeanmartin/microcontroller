#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
mode=${1:-run}
manager_flag=--manager
if [[ $mode == desktop || $mode == native-manager ]]; then
    manager_flag="--$mode"
    mode=manager
fi
export PYTHONUTF8=1 SHOJI_PORT=${SHOJI_PORT:-3110}
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-target/desktop}
bin=$CARGO_TARGET_DIR/debug
kind=simulator
backend=thumbos-sim
args=()
features=()
if [[ -n ${EFRAME_SCREENSHOT_TO:-} ]]; then features=(--features eframe/__screenshot); fi

# Network permissions are associated with the executable path on Windows.
# Use one stable pair for the desktop and native tools, even after rebuilds.
if [[ $mode =~ ^(manager|storage|metrics|sre|devices|transfers|monitor|temperature|settings|notepad|shell|cleanup|inspector|town|bots|mail|party|map|find|album|signal|neighborhood|clock|thermograph|doctor|timer|power)$ ]]; then
    binaries=(--bin shoji-server)
    flag="--$mode"
    if [[ $mode == manager ]]; then
        binaries+=(--bin shoji-bridge)
        flag=$manager_flag
    fi
    cargo build --locked "${binaries[@]}" "${features[@]}"
    exec "$bin/shoji-server.exe" "$flag"
fi
if [[ $mode == wifi ]]; then
    export SHOJI_PORT=${WIFI_PORT:-3113}
    kind=bridge
    backend=shoji-bridge
    args=(--wifi)
elif [[ $mode == board ]]; then
    export SHOJI_PORT=${BOARD_PORT:-3111}
    kind=bridge
    backend=shoji-bridge
    args=("${SERIAL:-COM4}")
fi
url="http://127.0.0.1:$SHOJI_PORT/"
ready() {
    local page
    page=$(curl --noproxy '*' --max-time 2 -fsS "$url" 2>/dev/null) || return 1
    [[ $page == *"Shoji Web"* ]] || return 1
    if [[ $kind == bridge ]]; then [[ $page == *'data-device="p4"'* ]]
    else [[ $page != *'data-device="p4"'* ]]; fi
}
echo "Shoji Web $url"
# Keep Cargo outputs replaceable while the Windows loader holds executable handles.
mkdir -p .local
session=$(mktemp -d .local/shoji.XXXXXXXX)
pid=
cleanup(){
    if [[ -n $pid ]]; then
        kill "$pid" 2>/dev/null || true
        wait "$pid" 2>/dev/null || true
    fi
    # Windows may retain the binaries while independent displays are open.
    rm -f "$session/shoji-server.exe" "$session/$backend.exe" 2>/dev/null || return 0
    rmdir "$session"
}
trap cleanup EXIT
if ready; then
    echo "Reusing the running $kind. Its original launcher owns its lifetime."
    [[ $mode != web ]] || exit 0
    cargo build --locked --bin shoji-server "${features[@]}"
else
    if [[ $mode == web ]]; then
        cargo build --locked --no-default-features --bin thumbos-sim
        cp "$bin/$backend.exe" "$session/"
        "$session/$backend.exe"
        exit
    fi
    cargo build --locked --bin "$backend" --bin shoji-server "${features[@]}"
    cp "$bin/$backend.exe" "$session/"
    "$session/$backend.exe" "${args[@]}" &
    pid=$!
    for _ in {1..300}; do
        kill -0 "$pid" 2>/dev/null || { echo "Cannot start $kind on $url" >&2; exit 1; }
        if ready; then break; fi
        sleep 0.1
    done
    ready || { echo "$kind did not become ready" >&2; exit 1; }
fi
cp "$bin/shoji-server.exe" "$session/"
"$session/shoji-server.exe"
