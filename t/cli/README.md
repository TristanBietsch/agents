# t

the t skill's memory, and its front door. one Rust binary. settings are optional.

**0.1.0**, a beta. same version as the [t skill](../skills/t/README.md) it ships with. `t --version` prints it.

built from the [CLI plan](../PLAN-cli-v2.md), phases 1 to 6 and 8. t is an agent with a CLI: no frontend, no full-screen view, nothing that waits for a key. output reads like rex. the release, 0.1.0, is phase 7. the [checklist](../CHECKLIST.md) is the terminal check, run and recorded.

```sh
cargo install --locked --path t/cli
t link
t
```

`t link` points `~/.agents/skills/t` and `~/.claude/skills/t` at `t/skills/t` in the checkout it was built from. run it once per machine. install from the main checkout, not a worktree: a removed worktree leaves the links dangling.

## commands

| command | does |
|---|---|
| `t` | the header count, then LEARNED, COUNTING, MUTED, TOOLS (rex, mill) and NEEDS YOU. on a terminal it fits in 24 rows; piped it prints what it always did |
| `t learned` | the learned rules, as the agent reads them |
| `t undo shorter` | drop a learned rule for good. `t redo shorter` lets it learn again |
| `t signals` | the 16 things it listens for. `t signals why` shows one |
| `t signals why` | one signal in full: state, count in 30 days, the hits behind it, phrases, opposite |
| `t log 20` | the last n events (20 without n), newest first: time (UTC), kind, signal, source |
| `t quote` | one line to open a chat with |
| `t link` | connect Codex, pi, Claude Code and anything that reads `~/.agents/skills` |
| `t lint draft.txt` | find dashes, emoji, hype words and long sentences. stdin without a file; with no file on a terminal it says so and exits 2. exit 1 when it finds one, or on a file that is not UTF-8 text |
| `t prompt` | every core rule in Human, learned ones included |
| `t doc` | list the rule files |
| `t doc biz price` | print one, or only its lines with the word |
| `t doc voice --format md` | a rule file as Markdown or plain English (`hmn`, `md`, `english`). `t prompt` takes it too |
| `t find price worth` | every rule line, in every file, with all the words, as `file:line text`. exit 1 on no hit |
| `t check` | exit 1 on any rule file in the skill that is not `.hmn`. `t check <folder>` checks another one |
| `t note shorter` | count a correction by hand (agents use this) |
| `t hook` | count one prompt from an agent's hook. json with a `prompt` field on stdin, 1 MiB at most. prints nothing, always exits 0, and returns at once on a terminal |
| `t refine` | refine answers per section, stale count, where they are stored |
| `t refine import t-refine-answers.json` | check and store the file `skills/t/refine.html` saves. 256 KB max, newest answer wins, `null` never clears one |
| `t refine export` | the stored answers, as the same JSON the page writes |
| `t refine report` | answers by section with the rule file each maps to, for an agent to read. it never writes a rule |
| `t config` | every setting, its value and where it came from. `get`, `set`, `unset` change one |
| `t --help`, `t --version` | the command list, the version |

exit codes:

| code | when |
|---|---|
| 0 | fine. `t hook` always exits 0 |
| 1 | found something or failed: a lint finding, no `t find` hit, no `t doc` hit, a stray file for `t check`, a taken link, a bad import file, an unreadable file, a state folder t can't write (`t: <path>: permission denied. Set T_STATE to a folder you own`) |
| 2 | wrong command: unknown command or signal, a bad count, an unknown setting, `--format` or `--json` where a command has none, `t lint` with no file on a terminal |

errors go to stderr as `t: what happened. what to do`.

## output

three modes, picked in this order:

1. `--json`, anywhere in the line: one document, `{"v":1,"cmd":"signals","data":...}`, on `t`, `t signals`, `t learned`, `t log`, `t find`, `t lint` and `t refine`. times are Unix seconds. an error is `{"v":1,"error":{"code":2,"msg":"..."}}` on stderr, with nothing on stdout. no terminal, color or setting changes it.
2. a terminal: state glyphs, weight and theme colors. status and list rows are cut on a word to the width, ending in `…`. rule text from `t doc` and `t prompt` prints whole.
3. a pipe: plain text, the same bytes as before the terminal look existed. never cut.

| glyph | ascii | state |
|---|---|---|
| `●` | `o` | rule on |
| `◌` | `.` | counting: 1 or 2 of 3 hits in 30 days (faint) |
| `⊘` | `-` | muted |
| `⚑` | `!` | needs you (bold): rules newer than the build, stale refine answers, a link something else holds |
| `✓` | `v` | done: tool ready, link ok, import done |
| `✗` | `x` | failed (bold) |
| `◷` | `w` | waiting on a tool |
| `○` | `_` | not there |

colors come from the active dotfiles theme: `~/dotfiles/theme/active` names it, `theme/themes/<name>/colors.env` holds `key=#rrggbb` lines (one `$key` reference deep). a state the theme has no usable color for gets rex's default for it; needs-you falls back to `#4BE37F`. color is never the only cue: every state keeps its glyph and weight.

| env | does |
|---|---|
| `T_STATE` | where the state lives. default `~/.local/state/t` |
| `T_ASCII=1` | ASCII glyphs on a terminal. `T_ASCII=0` turns the `ascii` setting off |
| `NO_COLOR` | no color. glyphs and bold stay. it beats `CLICOLOR_FORCE` |
| `CLICOLOR_FORCE=1` | the terminal look through a pipe, for `less -R` |
| `TERM=dumb` | no escape codes, unless `CLICOLOR_FORCE` is set |
| `TERM=linux`, `*-16color` | 16 named colors |
| `COLORTERM=truecolor` | 24-bit color. without it, 256 |
| `COLUMNS` | the width to cut at on a terminal. default 80 |

## how it learns

```mermaid
flowchart LR
  you["your prompt"] --> hook["t hook"]
  agent["any agent"] -- "t note" --> log
  hook -- "signal, time" --> log["events.tsv"]
  log -- "3 in 30 days" --> rules["learned.hmn"]
  rules -- "t prompt" --> next["next chat"]
  undo["t undo"] --> log
```

say "way shorter" on three occasions in a month and a rule switches on by itself. say "go deeper" three times later and it switches back.

- **no prompt is stored.** a time and a signal name, nothing else.
- **pasted text can't write a rule.** every rule is a line in `src/signals.rs`. prompts over 2000 characters are ignored.
- **style only.** nothing it learns changes what needs approval.
- **where a hit came from.** each hit line in `events.tsv` ends with `hook` or `note`. older lines have three fields, and older builds ignore the fourth.
- **files are the truth.** `learned.hmn` is rebuilt from `events.tsv` in `~/.local/state/t` (or `$T_STATE`). delete the folder to start over. refine answers live in `refine/answers.json` there. a broken or cut line in `events.tsv` is skipped, and the rest holds. the whole file counts, since a rule switched on or muted long ago stays that way. `t note` and the hook keep that replay in `replay.json` next to it and read only the lines added since. when the log was edited, cut, or is older than the save, they replay it all again. it is a cache: deleting it costs one slow run.

## settings

rules are `.hmn` only. md and English are views t renders; nothing is stored in them. with no settings, every command prints what it always did.

```sh
t config set format.voice md   # t doc voice prints Markdown
t config set format english    # the default view for every file
t config set ascii on          # ASCII glyphs on a terminal
t config unset format.voice
```

the keys: `format`, `format.<file>` for any file `t doc` lists, and `ascii` (`on` or `off`). an unknown key exits 2.

first that is set wins: `--format`, then env (`T_ASCII`), then `~/.config/t/config.lua`, then `~/.config/t/config.toml` (written by `t config set`), then the default (`hmn`, ascii off). `t learned` stays Human, and the hook reads no settings.

`config.lua` is for logic, written by hand. it returns a table; `format` may be a function of the file (`t doc` names it; `t prompt` passes `main`) and the command (`doc` or `prompt`). returning nothing falls through to `config.toml`:

```lua
return {
  format = function(file, cmd)
    if cmd == "prompt" then return "hmn" end
    return "md"
  end,
  ["format.biz"] = "english",
}
```

it runs sandboxed: base, string, table and math only. no `io`, `os`, `require` or `load`, and memory and run time are capped. `string.find` matches plain text only, and `string.match`, `gmatch` and `gsub` are removed: a pattern runs inside one C call, where the run-time cap can't stop it. a broken one is skipped with one yellow line on stderr, and the rest holds.

## hear every prompt

without a hook, the agent counts corrections itself with `t note`. to count them all in Claude Code, add this under `UserPromptSubmit` in its settings:

```json
{ "hooks": [{ "type": "command", "command": "t hook", "timeout": 5 }] }
```

## change something

| want | do |
|---|---|
| a new rule | edit a `.hmn` file in `t/skills/t/`, then `cargo install --locked --path t/cli` |
| a new signal | one entry in `src/signals.rs`, then the same |
| to check your work | `bash t/test.sh` from the agents repo, or `cargo test` here |

the tests run the t skill through the real [Human](https://human-lang.org) parser, keep both principle lists at exactly 100, and refuse the same book twice.

**rust only.** `t/test.sh` fails if anything else shows up in this folder.

## when it's stuck

| you see | do |
|---|---|
| `t: command not found` | put `~/.cargo/bin` on your PATH |
| `... is something else` from `t link` | move that file or folder aside, run it again |
| old rules after an edit | the rules are compiled in. install again. bare `t` on a terminal shows `⚑ build` under NEEDS YOU when the linked rule files differ from the build |
| `t` runs something else | an alias has the name. `type t` tells you which |
