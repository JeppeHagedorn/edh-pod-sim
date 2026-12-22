#!/bin/bash
# The fastest build (about 1.2 times the normal one), for long measurements: optimised from a profile of real games and for this machine's processor.
# Takes about 3 minutes; the result is target/pgo/release/podsim. Needs: rustup component add llvm-tools
set -e
cd "$(dirname "$0")/.."
D=$PWD/target/pgo; rm -rf "$D/prof"; mkdir -p "$D/prof"
RUSTFLAGS="-Cprofile-generate=$D/prof" cargo build --release --target-dir "$D"
for p in giada,ghalta,lathliss,sai gisa,sai,giada,ghalta borg,zaffai,satya,gornog hermes,satya,gornog,sai; do LLVM_PROFILE_FILE="$D/prof/%p_%m.profraw" "$D/release/podsim" run $p -n 150 --seed 900001 > /dev/null; done
"$(ls "$(rustc --print sysroot)"/lib/rustlib/*/bin/llvm-profdata)" merge -o "$D/prof/m.profdata" "$D"/prof/*.profraw
RUSTFLAGS="-Cprofile-use=$D/prof/m.profdata -Ctarget-cpu=native" cargo build --release --target-dir "$D"
echo "$D/release/podsim"
