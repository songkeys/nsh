#!/bin/bash
# count.sh <rust|js|nshs> <commit of main> [<i> <n>]: on the runner, from the repository's top. Instructions of every scene on main and with the change,
# x86-64, release without LTO, by callgrind; with i and n only every nth scene, from the ith (0…), with ONLY those it matches.
set -e
kind=$1 sha=$2 part=${3:-0} parts=${4:-1} top=$PWD
git fetch -q https://github.com/longbridge/nsh "$sha"; git worktree add -q --detach /tmp/base FETCH_HEAD
sudo apt-get install -qy valgrind > /dev/null
features=(); [ "$kind" = rust ] || features=(--features "$kind")
for side in base new; do
  root=$top; [ $side = new ] || root=/tmp/base
  # Valgrind does not know an instruction of what nshs compiles to.
  [ "$kind" != nshs ] || perl -pi -e 's/^(\s*)(max_heap: budget\.max_heap\(\),)$/$1$2\n$1exec_mode: nshs::ExecMode::Interpreter,/' $root/crates/nsh-nshs/src/vm.rs
  d=/tmp/keys-$side; mkdir -p $d/src; cp "$top/probe-keys/main.rs" $d/src/; cp $root/Cargo.lock $d/
  cat > $d/Cargo.toml <<END
[package]
name = "keys-changes"
version = "0.0.0"
edition = "2024"
[workspace]
[dependencies]
nsh-core = { path = "$root/crates/nsh-core" }
nsh-js = { path = "$root/crates/nsh-js", optional = true }
nsh-nshs = { path = "$root/crates/nsh-nshs", optional = true }
[features]
js = ["dep:nsh-js"]
nshs = ["dep:nsh-nshs"]
[profile.release]
codegen-units = 1
END
  (cd $d && CARGO_TARGET_DIR=/tmp/target-$side cargo build --release "${features[@]}" 2>&1 | grep -E "^error|Finished" -A9)
done
one() {
  for side in base new; do
    said=$(COST="=$1" valgrind --tool=callgrind --toggle-collect=keys_measured --callgrind-out-file=/dev/null /tmp/target-$side/release/keys-changes 2> "/tmp/$side-$$")
    n=$(grep -a "Collected" "/tmp/$side-$$" | awk '{print $NF}'); echo $(( ${n:-0} / ${said##*| } ))
  done | paste - - | awk -v name="$1" '{printf "case-%-58s | %9d | %9d | %+.2f%%\n", name, $1, $2, ($2 / $1 - 1) * 100}'
}
export -f one
COST_LIST=1 /tmp/target-new/release/keys-changes | grep "^$kind" | grep -E "${ONLY:-.}" | awk -v i="$part" -v n="$parts" 'NR % n == i' | tr '\n' '\0' | xargs -0 -P 4 -I{} bash -c 'one "$1"' _ {}
exit 0
