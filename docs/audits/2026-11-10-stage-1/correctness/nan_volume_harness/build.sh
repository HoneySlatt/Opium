#!/usr/bin/env bash
# Cuts fill() and its helpers out of the player's output.rs as they are now, and builds and runs
# the harness in a temporary folder, so that nothing is written in the repository. Run inside the
# development shell. It links the rtrb the player uses, built if need be, and asks Cargo where that
# library is: the folders Cargo keeps its intermediate builds in are its own, and moved in 1.100.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(git -C "$here" rev-parse --show-toplevel)
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
cp "$here/main.rs" "$out/"
# From the gain's ramp to the Output that uses it.
sed -n '/^\/\/\/ How long a change of gain takes/,/^pub(crate) struct Output {/p' \
    "$root/crates/player/src/output.rs" | sed '$d' >"$out/output_fill.rs"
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
