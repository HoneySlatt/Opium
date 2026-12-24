#!/usr/bin/env bash
# Cuts fill() and its helpers out of the player's output.rs as they are now, and builds and runs
# the harness in a temporary folder. Run inside the development shell. It links the rtrb the player
# uses, built in Cargo's target folder if need be, and asks Cargo where that library is: the folders
# Cargo keeps its intermediate builds in are its own, and moved in 1.100.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(git -C "$here" rev-parse --show-toplevel)
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
cp "$here/main.rs" "$out/"
# From the gain's ramp to the Output that uses it.
source=$root/crates/player/src/output.rs
first='/// How long a change of gain takes' last='pub(crate) struct Output {'
for text in "$first" "$last"; do
    [ "$(grep -c "^$text" "$source")" = 1 ] || {
        echo "output.rs has no single line starting with \"$text\": mend the cut in $0" >&2
        exit 1
    }
done
awk -v first="$first" -v last="$last" \
    'index($0, last) == 1 { exit } index($0, first) == 1 { cut = 1 } cut' "$source" >"$out/output_fill.rs"
rtrb=$(cd "$root" && cargo build -p rtrb --locked --message-format=json |
    python3 -Ic '
import json, sys
for line in sys.stdin:
    message = json.loads(line)
    if message["reason"] == "compiler-artifact" and message["target"]["name"] == "rtrb":
        print(next(f for f in message["filenames"] if f.endswith(".rlib")))
')
rustc --edition 2024 -O "$out/main.rs" -L "dependency=$(dirname "$rtrb")" --extern "rtrb=$rtrb" \
    -o "$out/harness"
"$out/harness"
