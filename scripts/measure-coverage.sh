#!/usr/bin/env bash
set -euo pipefail
tree=$(realpath "$1")
out=$(realpath -m "$2")
smoke=$(realpath "$3")
mkdir "$out"
cd "$tree"
export CARGO_TARGET_DIR="$out/target"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
export LLVM_PROFILE_FILE="$out/%c%m-%p.profraw"

host=$(rustc -vV | sed -n 's/^host: //p')
llvm="$(rustc --print sysroot)/lib/rustlib/$host/bin"
"$llvm/llvm-cov" --version
flags=(-C instrument-coverage -C llvm-args=-runtime-counter-relocation)
# Only this crate is instrumented. Dependencies cannot enter the coverage denominator.
cargo --config 'profile.dev.package."*".opt-level=0' rustc --locked --bin food_fight -- "${flags[@]}"
cp "$CARGO_TARGET_DIR/debug/food_fight" "$out/food-fight-default"
bash "$smoke" "$out/food-fight-default" "$out/native-default.log"

cargo --config 'profile.dev.package."*".opt-level=0' rustc --locked --bin food_fight --profile test --message-format=json -- "${flags[@]}" > "$out/tests.jsonl"
python3 - "$out/tests.jsonl" > "$out/tests.txt" <<'PY'
import json
import sys
with open(sys.argv[1], encoding="utf-8") as stream:
    for line in stream:
        message = json.loads(line)
        if (message.get("reason") == "compiler-artifact"
                and message.get("profile", {}).get("test")
                and message.get("executable")):
            print(message["executable"])
PY
mapfile -t tests < "$out/tests.txt"
test "${#tests[@]}" -gt 0
objects=()
for bin in "${tests[@]}"; do
    "$bin"
    objects+=("-object=$bin")
done
profiles=("$out"/*.profraw)
"$llvm/llvm-profdata" merge -sparse "${profiles[@]}" -o "$out/coverage.profdata"
"$llvm/llvm-cov" export -format=lcov -instr-profile="$out/coverage.profdata" \
    "$out/food-fight-default" "${objects[@]}" > "$out/coverage.lcov"
