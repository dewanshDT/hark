#!/usr/bin/env bash
# Usage: ./measure.sh <slint|appkit> <path/to/App.app> [app args...]
# Slint args: --renderer software|femtovg, --keep-window.  AppKit args: --keep-window.
set -euo pipefail

impl=${1:?usage: measure.sh <slint|appkit> <App.app> [app args...]}
app=${2:?usage: measure.sh <slint|appkit> <App.app> [app args...]}
shift 2

case $impl in
slint) exe=HarkSlint ;;
appkit) exe=HarkAppKit ;;
*) echo "impl must be slint or appkit" >&2; exit 1 ;;
esac

log=$HOME/Library/Logs/HarkPrototype/$impl.log
out=$PWD/results/$impl-$(date +%Y%m%d-%H%M%S)
mkdir -p "$out"

pkill -x "$exe" 2>/dev/null || true
sleep 1
: >"$log" 2>/dev/null || true

open -n "$app" --args "$@"
pid=
for _ in $(seq 1 20); do
    pid=$(pgrep -nx "$exe" || true)
    [ -n "$pid" ] && break
    sleep 0.5
done
[ -n "$pid" ] || { echo "could not find the $exe process" >&2; exit 1; }
echo "launched $exe pid=$pid args: $*"

kb() {
    awk '/^Footprint:|phys_footprint/ {
        for (i = 1; i <= NF; i++) if ($i ~ /^[0-9.]+$/) {
            v = $i; u = $(i + 1)
            if (u ~ /^GB/) v *= 1048576; else if (u ~ /^MB/) v *= 1024; else if (u !~ /^KB/) v /= 1024
            printf "%d\n", v; exit
        }
    }' "$1"
}

sample() {
    local phase=$1
    footprint -p "$pid" >"$out/footprint-$phase.txt" 2>&1 || true
    vmmap -summary "$pid" >"$out/vmmap-$phase.txt" 2>&1 || true
    ps -o rss= -p "$pid" | tr -d ' ' >"$out/rss-$phase.txt"
    echo "$(kb "$out/footprint-$phase.txt")" >"$out/footprint-kb-$phase.txt"
    echo "  $phase: footprint $(cat "$out/footprint-kb-$phase.txt") KB, rss $(cat "$out/rss-$phase.txt") KB"
}

count_shows() { grep -c "first frame" "$log" 2>/dev/null || true; }

echo "Idle for 10 s, do not touch anything..."
sleep 10
sample idle

before=$(count_shows)
echo
echo ">>> Press and HOLD the fn key for about 5 seconds now (release when told)."
until [ "$(count_shows)" -gt "$before" ]; do sleep 0.2; done
sleep 3
sample showing
echo ">>> Release fn now. Waiting 10 s..."
sleep 10
sample after_release

grep -E "first (frame|word)" "$log" >"$out/latency.txt" || true

{
    echo "{"
    echo "  \"impl\": \"$impl\","
    echo "  \"args\": \"$*\","
    echo "  \"macos\": \"$(sw_vers -productVersion)\","
    echo "  \"machine\": \"$(sysctl -n machdep.cpu.brand_string)\","
    for phase in idle showing after_release; do
        echo "  \"$phase\": {\"footprint_kb\": $(cat "$out/footprint-kb-$phase.txt"), \"rss_kb\": $(cat "$out/rss-$phase.txt")},"
    done
    echo "  \"latency_ms\": ["
    sed -E 's/.*: ([0-9.]+) ms.*/    \1/' "$out/latency.txt" | paste -sd, -
    echo "  ]"
    echo "}"
} >"$out/summary.json"

{
    echo "# $impl ($*)"
    echo
    echo "| phase | footprint (KB) | RSS (KB) |"
    echo "|---|---|---|"
    for phase in idle showing after_release; do
        echo "| $phase | $(cat "$out/footprint-kb-$phase.txt") | $(cat "$out/rss-$phase.txt") |"
    done
    echo
    echo '```'
    cat "$out/latency.txt"
    echo '```'
} >"$out/summary.md"

cp "$log" "$out/app.log" 2>/dev/null || true
pkill -x "$exe" || true
echo
cat "$out/summary.md"
echo
echo "Results in $out"
