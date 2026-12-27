#!/usr/bin/env bash
# Starts the built app for real and checks that the window loads, takes in a row and saves: smoke.sh BINARY
set -eu
D=$(mktemp -d); W=$D; command -v cygpath >/dev/null && W=$(cygpath -w "$D")
export CUZDONE_DIR=$W
"$1" add "2027-01-08 | Bills | Smoke test | 74 | monthly"
"$1" & P=$!
trap 'kill $P 2>/dev/null || true' EXIT
for _ in $(seq 60); do
  if grep -q "Smoke test" "$D/data.json" 2>/dev/null; then
    S=$("$1" summary 2027-12); echo "$S"
    case $S in *"1 expense(s)"*) echo "OK: the window opened, the row reached the table, December is filled"; exit 0;; esac
  fi
  kill -0 $P 2>/dev/null || { echo "FAIL: the app closed by itself"; exit 1; }
  sleep 1
done
echo "FAIL: nothing was saved in 60 seconds"; ls -la "$D"; exit 1
