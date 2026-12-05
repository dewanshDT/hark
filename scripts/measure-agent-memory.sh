#!/usr/bin/env bash
# Measures the installed agent's physical footprint (Activity Monitor's number) on macOS:
# idle, then after one overlay show/hide. Usage: measure-agent-memory.sh Hark.app OUTDIR
# HARK_BUDGET_MB (default 30, decision D36): exit 1 when the idle footprint is above it.
set -euo pipefail
app=$1
out=$2
budget=${HARK_BUDGET_MB:-30}
mkdir -p "$out"
bin="$app/Contents/MacOS/hark-agent"
trigger="$out/trigger"

otool -L "$bin" >"$out/otool-L.txt"
size -m "$bin" >"$out/size-m.txt" || true
ls -l "$bin" >"$out/binary-size.txt"
if grep -Ei 'sherpa|onnx|llama' "$out/otool-L.txt"; then echo "agent links an engine library"; exit 1; fi

HARK_DEBUG_OVERLAY_TRIGGER="$trigger" "$bin" >"$out/agent.log" 2>&1 &
pid=$!
trap 'kill $pid 2>/dev/null || true' EXIT
sleep 20
kill -0 $pid

mb() { awk '/Footprint:/ { for (i = 1; i < NF; i++) if ($i == "Footprint:") { v = $(i+1); u = $(i+2) } if (u ~ /^K/) v /= 1024; else if (u ~ /^G/) v *= 1024; printf "%.1f", v; exit }'; }
snap() {
  local tag=$1
  ps -o rss= -p $pid | awk '{printf "%.1f\n", $1/1024}' >"$out/$tag.rss-mb"
  footprint -p $pid >"$out/$tag.footprint.txt" 2>&1 || true
  footprint -v -p $pid >"$out/$tag.footprint-v.txt" 2>&1 || true
  vmmap --summary $pid >"$out/$tag.vmmap.txt" 2>&1 || true
  heap $pid >"$out/$tag.heap.txt" 2>&1 || true
  mb <"$out/$tag.footprint.txt" >"$out/$tag.footprint-mb"
  echo "$tag: footprint $(cat "$out/$tag.footprint-mb") MB, rss $(cat "$out/$tag.rss-mb") MB"
}

snap idle
touch "$trigger"
sleep 3
snap shown
sleep 15
snap after-hide

{
  echo "idle footprint $(cat "$out/idle.footprint-mb") MB, rss $(cat "$out/idle.rss-mb") MB"
  echo "shown footprint $(cat "$out/shown.footprint-mb") MB, rss $(cat "$out/shown.rss-mb") MB"
  echo "after hide footprint $(cat "$out/after-hide.footprint-mb") MB, rss $(cat "$out/after-hide.rss-mb") MB"
} | tee "$out/summary.txt"

idle=$(cat "$out/idle.footprint-mb")
if awk -v a="$idle" -v b="$budget" 'BEGIN{exit !(a>b)}'; then
  echo "idle footprint $idle MB is above the $budget MB budget"
  cat "$out/idle.footprint.txt" "$out/idle.vmmap.txt"
  exit 1
fi
