#!/usr/bin/env bash
# Link shared skills into a Claude Code configuration directory.
set -euo pipefail

repo=$(cd "$(dirname "$0")" && pwd)
agent_home=${AGENT_HOME:-"$HOME/.claude"}
skills_dir="$agent_home/skills"
refused=0

link_skill() {
  local source=$1 destination=$2
  if [[ -L $destination ]]; then
    if [[ $(readlink "$destination") == "$source" ]]; then
      printf 'ok       %s\n' "$destination"
      return 0
    fi
    printf 'REFUSED  %s is a different symlink\n' "$destination" >&2
    refused=1
  elif [[ -e $destination ]]; then
    printf 'REFUSED  %s exists and is not a symlink\n' "$destination" >&2
    refused=1
  else
    ln -s "$source" "$destination"
    printf 'linked   %s -> %s\n' "$destination" "$source"
  fi
}

mkdir -p "$skills_dir"
shopt -s nullglob
for skill in "$repo"/skills/*/ "$repo"/t/skills/*/; do
  [[ -f ${skill}SKILL.md ]] || continue
  name=$(basename "$skill")
  link_skill "${skill%/}" "$skills_dir/$name"
done

exit "$refused"
