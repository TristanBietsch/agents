#!/usr/bin/env bash
set -euo pipefail

repo=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

make_fixture() {
  local path=$1
  mkdir -p "$path/skills/demo"
  cp "$repo/install.sh" "$path/install.sh"
  printf '# demo skill\n' > "$path/skills/demo/SKILL.md"
}

source="$tmp/source"
make_fixture "$source"
target="$tmp/target"
AGENT_HOME="$target" bash "$source/install.sh" >/dev/null
[[ -L "$target/skills/demo" ]]
[[ $(readlink "$target/skills/demo") == "$source/skills/demo" ]]
AGENT_HOME="$target" bash "$source/install.sh" >/dev/null

conflict_source="$tmp/conflict-source"
make_fixture "$conflict_source"
conflict_target="$tmp/conflict-target"
mkdir -p "$conflict_target/skills/demo"
printf 'keep this file\n' > "$conflict_target/skills/demo/user-file"
if AGENT_HOME="$conflict_target" bash "$conflict_source/install.sh" >/dev/null 2>&1; then
  printf 'FAIL installer replaced or accepted a real directory\n' >&2
  exit 1
fi
[[ $(<"$conflict_target/skills/demo/user-file") == 'keep this file' ]]

printf 'install tests passed\n'
