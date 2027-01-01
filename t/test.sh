#!/usr/bin/env bash
# test.sh: the t folder gate. cli/: Rust only. skills/t/: rules in Human only.
# Then the cargo tests, which run the t skill through the real Human parser.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
echo "  t"
files() { git ls-files --cached --others --exclude-standard "$1" | while IFS= read -r f; do [[ -f $f ]] && echo "$f"; done; }
other=$(files cli | grep -vE '\.rs$|/Cargo\.(toml|lock)$|/README\.md$')
[[ -z $other ]] || { echo "    FAIL  t/cli/ is Rust only: $other"; exit 1; }
prose=$(files skills/t | grep -E '\.(md|txt)$' | grep -vE '^skills/t/(SKILL|README)\.md$')
[[ -z $prose ]] || { echo "    FAIL  t/skills/t/ rules are .hmn only: $prose"; exit 1; }
# refine.html: 100 distinct questions, each with yes/no or 1-5 radios; Submit saves local JSON; CSP blocks all network.
r=skills/t/refine.html
[[ $(grep -c '<fieldset' $r) == 100 ]] || { echo "    FAIL  $r needs exactly 100 questions"; exit 1; }
[[ $(grep -o '<legend>[0-9]*\. [^<]*' $r | sed 's/^<legend>[0-9]*\. //' | sort -u | wc -l | tr -d ' ') == 100 ]] || { echo "    FAIL  $r questions are not distinct"; exit 1; }
bad=$(grep '<fieldset' $r | awk '{ n = gsub(/type="radio"/, "&"); if (!(n == 2 && /value="yes"/ && /value="no"/) && !(n == 5 && /1 = .*, 5 = /)) print NR }')
[[ -z $bad ]] || { echo "    FAIL  $r question without yes/no or labeled 1-5 controls: $bad"; exit 1; }
if ! grep -q '<button type="submit">Submit</button>' $r || ! grep -q 'new Blob' $r || ! grep -q 'a.download = "t-refine-answers.json"' $r; then
	echo "    FAIL  $r Submit must save local JSON"; exit 1
fi
if ! grep -q "default-src 'none'.*form-action 'none'" $r || grep -qiE 'fetch\(|XMLHttpRequest|sendBeacon|WebSocket|EventSource|https?:|src=|<link' $r; then
	echo "    FAIL  $r must not use the network"; exit 1
fi
command -v cargo >/dev/null || { echo "    skip  cargo test (no cargo)"; exit 0; }
cargo test --quiet --locked --manifest-path cli/Cargo.toml >/dev/null || { echo "    FAIL  cargo test"; exit 1; }
