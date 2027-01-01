# t CLI: next plan

Plan, revised 2026-12-29 with his answers, and 2026-12-30 with phase 8 (formats and config). Moved from the dotfiles to the agents repo: paths changed, decisions did not. Nothing here is built. The file name says v2 for history only: t is a v0 beta, and the next release is 0.1.0.

t is an agent with a CLI. It is not an app for a person to sit in. This plan has no frontend, no full-screen terminal UI and no interactive prompt, and none is planned. `t/skills/t/refine.html` is a static review artifact. It is not t's frontend.

Each item carries one tag:

| Tag | Means |
|---|---|
| **agreed** | decided: a rule in `t/skills/t/`, one of his answers, or current behavior that must not change |
| **proposed** | this plan's recommendation. It ships only after he approves the plan |
| **open** | waits on him. Listed under [decisions](#decisions); none is open now |

When this page and the rules disagree, the rules win.

## Contents

1. [Problem](#problem)
2. [Outcomes](#outcomes)
3. [Non-goals](#non-goals)
4. [Who runs it](#who-runs-it)
5. [Agreed constraints](#agreed-constraints)
6. [Current baseline](#current-baseline)
7. [Product shape](#product-shape)
8. [Command compatibility](#command-compatibility)
9. [Output design](#output-design)
10. [Colors: theme first, rex fallback](#colors-theme-first-rex-fallback)
11. [Rule browsing](#rule-browsing)
12. [Signals and learning](#signals-and-learning)
13. [Formats and config](#formats-and-config)
14. [Hook behavior](#hook-behavior)
15. [Refinement answers](#refinement-answers)
16. [Data, state and migration](#data-state-and-migration)
17. [Privacy and safety](#privacy-and-safety)
18. [Errors and exit codes](#errors-and-exit-codes)
19. [Terminal compatibility](#terminal-compatibility)
20. [Architecture](#architecture)
21. [Release, install and migration](#release-install-and-migration)
22. [Tests](#tests)
23. [Acceptance criteria](#acceptance-criteria)
24. [Phases](#phases)
25. [Risks](#risks)
26. [Decisions](#decisions)

## Problem

Agents use t well today: `t prompt`, `t quote`, `t note`, `t hook`, `t lint`. The gaps are in what the CLI tells him and his agents.

- **The learning is half hidden.** `t` lists the rules that are on. It does not show signals one hit away, when a rule switched on, which hits did it, or what is muted. The only history is `events.tsv`, read by hand.
- **Finding a rule needs its file name.** `t doc biz price` works only if you know `price` lives in `biz`. Nothing searches all 29 files at once.
- **Refinement answers go nowhere.** `t/skills/t/refine.html` saves `t-refine-answers.json` to the downloads folder. Nothing reads it back or turns it into proposed rule edits.
- **Output is unstyled and has no machine form.** Three glyphs, no color, no JSON. rex, the other CLI on his desk, has a worked-out output style. t should read the same way.

## Outcomes

| # | Outcome | Measure |
|---|---|---|
| O1 | Bare `t` shows the whole learning state in one glance | on, counting, muted, tools, refine and build state in 24 rows or fewer for the shipped 16 signals |
| O2 | Any rule or signal is one command away | `t find <words>` and `t signals <name>` |
| O3 | Agents see no change they did not ask for | every current command, piped, prints byte-identical output |
| O4 | Output reads like rex and colors follow the dotfiles theme | checklist under [acceptance criteria](#acceptance-criteria) |
| O5 | Refinement answers come back into t, and only as proposals | import, export and report, with no rule written |
| O6 | It stays small | hook under 20 ms; no new runtime files needed; at most one new dependency |

## Non-goals

**agreed**:

- No frontend, no full-screen terminal UI, no pages, no mouse handling, no screen that waits for keys. (his answer)
- No interactive prompts or confirmations. Every command does what it says and exits. A mistake is undone with the opposite command (`t undo` and `t redo`).
- No config file until phase 8. Then one settings file written by `t config`, plus an optional `config.lua` he writes by hand for what needs logic. Env vars, as v1's `T_STATE`, still win. (his answers, 2026-12-30)
- No rule written from usage text or from imported answers. Rules change in `.hmn` files, then a reinstall.
- No network. `t` never serves, fetches or reports anything.
- No mill integration beyond the readiness line. mill stays off until its v1.0.0.

**proposed**:

- No change to how learning works: 3 hits in 30 days, opposites, mute. v2 shows the learning and leaves the math alone.
- No pager, spinner or progress output. t has nothing slow.

## Who runs it

| Who | Where | Needs |
|---|---|---|
| An agent | Claude Code, Codex, pi, any shell; sometimes inside a PTY | stable text, `--json` when it parses, nothing that waits for input |
| He, at a terminal | often inside tmux | the glance, then one command to inspect or fix a signal or find a rule |
| He, on a phone | SSH at 40 to 60 columns | the same output, cut to width without wrapping |
| Him on another machine | a fresh checkout of the agents repo | the same tool on the same rules, with no surprises |

Use cases:

1. An agent opens a chat with `t quote` and `t prompt`.
2. He corrects an agent. The hook or `t note` counts it.
3. Replies got short. `t` shows `shorter` on; `t signals shorter` shows since when and which hits.
4. A rule is wrong for him. `t undo shorter`.
5. An agent needs the pricing rules. `t find price`.
6. He edited a rule file. `t` says the installed copy is older than the source and prints the install command.
7. He filled the refine page. `t refine import <file>`, then `t refine report` for an agent to propose edits he approves.

## Agreed constraints

- The name is `t`: skill, folder, command and Cargo package. CLI source is `t/cli/` in the agents repo. [handoff]
- t is a v0 beta, still in development. The next release is 0.1.0. Version strings still read 1.0.0 and this plan changes none of them. [his answer]
- Rust only, one binary. `t/test.sh` fails on any other file in `t/cli/`. [handoff, `t/test.sh`]
- Rules are Human, compiled in. A rule edit needs a reinstall. [README]
- No prompt is stored: a time and a signal name only. Rule text lives in `signals.rs`, so pasted text can't write a rule. Prompts over 2000 characters are ignored. [README, `signals.rs`]
- Style only: nothing learned changes what needs his approval. [`authority.hmn`]
- Files are the truth: `learned.hmn` is rebuilt from `events.tsv`. [README]
- `t hook` prints nothing and never fails the prompt. [`main.rs`]
- Exit codes: 0 fine, 1 found something or failed, 2 wrong command. [README]
- Output hierarchy, compactness, state glyphs and restraint follow the rex CLI. The rex CLI is the canonical styling source. [`taste.hmn` cli_look]
- t's CLI colors follow the active dotfiles theme in `~/dotfiles/theme/`. When the theme has no usable color for a state, t uses rex's default color for it; for "needs you" that is rex's default green. No invented palette, and no change to Hackfast. [his answers, `taste.hmn` look]
- Color means state, and glyph and weight mark it too. In t's CLI output "needs you" is green and "done" a calmer green. Decks, pages and quick apps keep amber for "needs you". [his answers, `taste.hmn` look]
- Software names as short as possible. Company names shorter is better, not required. Book titles need not be short. [his answer to refine question 88, `taste.hmn` look]
- Local pages are served on 2814 first, then 2815 and on up one at a time until one is free. The full localhost URL is given. This binds agents that preview `refine.html` or any artifact. t itself serves nothing. [`tools.hmn` localhost]
- Commands given to him work in fish. [`tools.hmn`]
- t lives in the private agents repo. Still no people from his life or work in it. [handoff]

## Current baseline

From `t/cli/src/`:

| Module | Lines | Does |
|---|---|---|
| `main.rs` | 223 | argument match, help, status glance, hook, lint report |
| `store.rs` | 289 | `events.tsv` append, replay, render `learned.hmn`, atomic rename |
| `signals.rs` | 278 | 16 signals: phrases, opposite, rule text; `hear()` |
| `docs.rs` | 205 | rules compiled in, `prompt()`, `search()`, quotes; Human parser tests |
| `lint.rs` | 137 | banned words, contrast phrases, dashes, emoji, long sentences |
| `link.rs` | 79 | links into `~/.agents/skills` and `~/.claude/skills`; never overwrites |
| `tools.rs` | 79 | `rex --version`, `mill --version`, readiness |

One dependency (`serde_json`), 26 tests, `panic = "abort"`, `unsafe_code = "forbid"`.

Bare `t` today:

```
t  1 on · 0 muted · 5 heard

  ● shorter   MUST cut the reply to half of what you planned, and stop after the answer

  ✓ rex       rex 2.3.0
  ○ mill      not on PATH; do the work without it
```

## Product shape

**proposed**. One CLI, three output modes, picked in rex's order:

1. `--json` on a query command: one document, `{"v":1,"cmd":"status","data":{...}}`.
2. `text` when stdout is a terminal: glyphs, weight, theme colors, cut to the terminal width.
3. `txt` otherwise: today's bytes, exactly.

Agents mostly see `txt`. An agent inside a PTY sees `text`, which carries the same words plus color codes and never waits for input, so nothing can hang it.

New commands and arguments, kept to the fewest that close the gaps:

| Command | Does |
|---|---|
| `t signals <name>` | one signal in full: state, count in the window, when it switched on and which hits did it, phrases, opposite, rule |
| `t log [n]` | last n events, default 20: time, kind, signal, source |
| `t find <words>` | every line in every rule file that has all the words, as `file:line text` |
| `t refine` | answered count per section and where the answers are stored |
| `t refine import <file>` | check and store a `t-refine-answers.json` from the page |
| `t refine export` | stored answers, as the same JSON the page writes |
| `t refine report` | answers by section with the rule file each maps to, for an agent to read |
| `--json` | on `t`, `t signals`, `t learned`, `t log`, `t find`, `t lint`, `t refine` |

Names follow the naming rule for software: as short as possible, one word each.

## Command compatibility

**agreed**: every current command keeps its name, arguments, exit codes and piped output.

| Command | Today | Next |
|---|---|---|
| `t` | status glance | same bytes piped. On a terminal: color, a COUNTING section, and BUILD and REFINE lines when they need him |
| `t quote` | one quote | unchanged, never colored (agents paste it) |
| `t prompt` | core rules and learned | unchanged, never colored |
| `t learned` | learned rules | unchanged, never colored (it is Human) |
| `t doc`, `t doc <name>`, `t doc <name> <word>` | list, print, search | unchanged. `t doc` gets dim titles on a terminal |
| `t lint [file]` | findings, exit 1 when any | unchanged; `file:line` dim on a terminal |
| `t note <signal>` | count; `on: x` when it switches | unchanged |
| `t undo`, `t redo <signal>` | mute, unmute | unchanged words; the signal name colored by state on a terminal |
| `t signals` | name and phrases | unchanged piped. On a terminal adds the state glyph and `n/3` |
| `t link` | make links | unchanged words; `linked` and `ok` colored done |
| `t hook` | silent count | unchanged. No output code runs on this path |
| `t --help`, `t --version` | text | help lists the new commands |

`t --version` keeps printing the version string from `Cargo.toml`. That string moves only with the 0.1.0 release step.

## Output design

**proposed**. What t takes from the rex CLI, and how.

| From rex | In t |
|---|---|
| A header line of counts joined by `·` | `t  2 on · 1 counting · 1 muted · 14 heard` (today's line, one count added) |
| Section titles in capitals with a count, only when the section has rows | `LEARNED  2`, `COUNTING  1`, `MUTED  1`, `TOOLS`, `NEEDS YOU` |
| One row per item: marker, name in a fixed column, detail | as today: 2 spaces, marker, 1 space, name padded to 9, detail |
| Every state has a glyph and words, never color alone | same; glyph table below |
| Fixed column widths; text cut on a word with `…` at the terminal width; rows never wrap | same, `COLUMNS` read when piped through `less -R` |
| A next-command hint after an action | `off: shorter. t redo shorter lets it learn again` (v1 already does this) |
| `NO_COLOR`, `CLICOLOR_FORCE`, `TERM=dumb`, an ASCII switch | same, with `T_ASCII=1` |
| Errors on stderr: `t: what happened. what to do` | v1 already does this |
| Restraint: no banners, no boxes, no animation, no prompts | same |

What stays t: its name, lowercase short sentences, the next step in the same line, one job.

### State glyphs

Glyphs are rex's where the meaning matches. Colors are theme keys with rex fallbacks (next section). Every state keeps its glyph and weight with color off.

| t state | Glyph | ASCII | Theme key, weight | rex meaning |
|---|---|---|---|---|
| rule on | `●` | `o` | `blue` | rex has no still "on" glyph; v1's `●` stays, blue per the look rule |
| counting: 1 or 2 of 3 hits in 30 days | `◌` | `.` | `blue`, faint | queued: may start |
| muted | `⊘` | `-` | `fg_dim` | stopped dead |
| needs you: source newer than the build, link taken, refine answers stale | `⚑` | `!` | `bright_green`, bold | READY: your turn |
| done: tool ready, link ok, import done | `✓` | `v` | `green` | done |
| failed | `✗` | `x` | `red`, bold | failed |
| waiting on something outside: mill before v1.0.0 | `◷` | `w` | `blue` | waiting on a tool |
| not there: tool missing | `○` | `_` | `fg_dim` | none; v1's `○` |
| warning: a value t ignored, a stale answer | text only | | `yellow` | rex's `warn` |

Every glyph is one cell, East Asian narrow or neutral, with no emoji form, as rex requires.

### Examples

Bare `t` on a terminal:

```
t  2 on · 1 counting · 1 muted · 14 heard

  LEARNED  2
  ● shorter   MUST cut the reply to half of what you planned, and stop after…
  ● pick      MUST lead with one pick. options only when he asks

  COUNTING  1
  ◌ why       2/3 · one more in 30 days switches it on

  MUTED  1
  ⊘ human     t redo human lets it learn again

  TOOLS
  ✓ rex       rex 2.3.0
  ◷ mill      mill 0.4.2; wait for v1.0.0

  NEEDS YOU
  ⚑ build     rules changed since this build. cargo install --path t/cli
```

The same command piped prints today's bytes. Empty sections are left out.

`t signals shorter`:

```
● shorter   on since Dec 26 · 3/3 in 30 days
  rule      MUST cut the reply to half of what you planned, and stop after the answer
  hits      Dec 20 hook · Dec 23 note · Dec 26 hook
  hears     shorter, too long, tldr, tl;dr, condense, less words, +4
  opposite  longer. it switches this one off
  stays on  until longer switches on, or t undo shorter
```

`t find price`:

```
business:10  MUST price on what it is worth, never on what it cost
biz:52       MUST price on what it's worth, never on what it cost
playbook:20  SHOULD raise it until about one in five complains about price, then hold
...
```

`t refine`:

```
refine  38 of 100 · 2 stale · stored in ~/.local/state/t/refine

  identity     10/10  ✓
  voice         9/14
  humor         0/12
  ...
```

Counts, dates and tool versions in these examples are made up. Rule lines are real.

## Colors: theme first, rex fallback

**agreed** (his answers):

- t's CLI colors follow the active dotfiles theme. For each state t uses the theme's matching color when the theme has a usable one.
- When it has none, t uses rex's default color for that state. For "needs you" that is rex's default green, `#4BE37F` ([rex themes](https://github.com/TristanBietsch/rex/blob/master/docs/themes.md)).
- Glyph and weight mark every state too. Color is never the only cue.
- Hackfast's palette stays as it is. This plan proposes no change to any theme file.
- Outside t's CLI, "needs you" stays amber in decks, pages and quick apps.

**proposed**: how t finds the theme.

1. The theme folder is `~/dotfiles/theme/`, found from the home folder at run time. t is built from the agents repo, so the build folder `link.rs` knows is not the dotfiles.
2. t reads `theme/active` (one theme name), then `theme/themes/<name>/colors.env`.
3. It takes lines of the form `key=#rrggbb` and `key=$other` (one level of reference) and skips the rest.
4. A state's color is usable when its key is present and resolves to `#rrggbb`. Otherwise that state alone falls back to rex's default.
5. t reads the theme only in `text` mode. The hook, piped output and `--json` never touch it. A missing folder, file or key falls back silently.
6. The theme is read on each run, so switching the dotfiles theme changes t's colors with no reinstall.

| State | Theme key | Rex fallback (its `default` token) | Weight |
|---|---|---|---|
| on, waiting | `blue` | `working` | normal |
| needs you | `bright_green` | `needs`, `#4BE37F` | bold |
| done | `green` | `done`, `#4E9E6E` | normal |
| failed | `red` | `failed` | bold |
| warning | `yellow` | `warn` | normal |
| muted, missing, `file:line`, titles | `fg_dim` | `fg_dim` | normal |
| text | terminal default | terminal default | normal |

Rex's fallback values are copied once into `out.rs` from rex's `default` palette, with a test that pins them. With Hackfast active today, needs-you is `bright_green` and done is `green`. Those two greens are close, so the glyphs (`⚑`, `✓`) and the weight (bold, normal) keep them apart.

How t prints a color, **proposed**: 24-bit SGR (`38;2;r;g;b`) when `COLORTERM` is `truecolor` or `24bit`. Otherwise it uses the nearest of the 256 colors (`38;5;n`). On a 16-color terminal (`TERM=linux` or `*-16color`) it uses the named slot for the state (`34`, `92`, `32`, `31`, `33`, `90`).

## Rule browsing

**proposed**.

- `t find <words>` searches every core and library file in the compiled copy, so it works on any machine. A line matches when it holds every word, case-insensitive, with no regex (rex's search rule, and v1's `docs::search`). Output is `file:line text`, names as `t doc` lists them, so `t doc <file>` follows naturally.
- `t doc` and `t doc <name> <word>` keep working as today.
- Build check: when the linked source folder exists, t compares each `.hmn` file on disk with the compiled text, byte for byte. Any difference puts `⚑ build` under NEEDS YOU in bare `t` on a terminal, with the install command. Piped output is unchanged. No parse, no network.
- `t find` with no hit prints `t: no line has "x y". Try fewer words` and exits 1, like `t doc <name> <word>`.

## Signals and learning

**proposed** views over learning that stays as it is.

- COUNTING in bare `t`: signals with 1 or 2 hits inside the window, not muted, not on.
- `t signals <name>`: the facts in the example above, all from `signals.rs` and `events.tsv`.
- `t log [n]`: newest first, `Dec 26 14:02  hit  shorter  hook`.
- `t signals` on a terminal: the glyph and `n/3` before each name.

Two facts of the current learning to state plainly, because they surprise people:

- A rule that is on stays on until its opposite switches on or he mutes it. Old hits leave the count, not the rule.
- A hook hit and a `t note` within 120 seconds count once.

**proposed**: a fourth field in `events.tsv` records where a hit came from: `hook` or `note`. The current parser reads three fields and ignores the rest, so older binaries keep working on newer files.

## Formats and config

**agreed** (his answers, 2026-12-30):

- Rules are `.hmn` only, and that is a rule t enforces, not just a test. Markdown and plain English are views t renders from the `.hmn`. They are never sources, and nothing is stored in them.
- Which view each file gets is a setting, per file, set from the CLI.
- The settings command and its output look like rex's `rex config`.
- Settings that need logic go in Lua, where it makes sense. Plain values stay plain.
- It is built as phase 8, after phase 1 merges, under its own issue.

### One source, enforced

- A new rule in `rules/authority.hmn`: `MUST keep every t rule in a .hmn file. md and plain English are views t renders, never sources`.
- `t check`: walks the linked source folder and fails (exit 1) on any rule file that is not `.hmn`. Allowed besides `.hmn`: `SKILL.md`, `README.md`, `refine.html` and `starter/`. Output is one row per offender, `✗ rules/voice.md  not .hmn. Move the rule into a .hmn file`, then `t: 1 file is not .hmn`.
- `t/test.sh` keeps its own check, so the gate holds even without a built `t`.

### Views

| View | What t prints |
|---|---|
| `hmn` | the file as is. The default, so every piped output stays today's bytes until he changes a setting |
| `md` | each block as a `##` heading, each rule as `- **MUST** cut the reply...`, FLOW steps as a numbered list, comments as plain lines |
| `english` | each block as a heading, each rule as a sentence: MUST as "Always", NEVER as "Never", SHOULD as "Prefer to", AVOID as "Avoid", MAY as "May"; FLOW as numbered steps |

- The views apply to `t doc <name>`, `t doc <name> <word>` and `t prompt`. `t learned` stays Human, because agents load it as a program.
- `--format hmn|md|english` on those commands overrides the setting for one run.
- **proposed**: the renderer is `render.rs`, line based, about 100 lines, with no new dependency. It reads the shapes the rule files use (AGENT, CONSTRAINTS, FLOW, comments). A test renders every core and library file in both views and fails on a leftover keyword line.

### Settings

**proposed**, modeled on rex (`rex config` and `config.lua`):

```
t config                       every setting: name, value, where it came from
t config get format.voice      one value and its source
t config set format.voice md   write it
t config set format md         the default view for every file
t config unset format.voice    back to the default
```

`t config` on a terminal:

```
format          hmn      default
format.voice    md       config.toml
format.biz      english  config.lua
ascii           off      default
```

The source column is dim. A value `config.lua` overrides gets a yellow `config.lua sets this` after `t config set`. Piped, the same rows without color.

Where they live, first that is set wins:

| Order | Source | Holds |
|---|---|---|
| 1 | flags, then env (`T_ASCII`, `NO_COLOR`, `T_STATE`, ...) | one run |
| 2 | `~/.config/t/config.lua` | anything that needs logic, written by hand |
| 3 | `~/.config/t/config.toml` | plain values, written only by `t config set` |
| 4 | defaults | `hmn`, ASCII off |

`config.toml` is a flat `key = "value"` file that t parses itself, so it needs no crate.

Where Lua makes sense:

| Setting | Why Lua |
|---|---|
| `format` as a function of file and command | `function(file, cmd) if cmd == "prompt" then return "hmn" end return "md" end` |
| `link.folders` | extra agent skill folders per machine or OS, beyond `~/.agents/skills` and `~/.claude/skills` |
| `tools` | extra readiness checks: name and minimum major version, like rex and mill |

Where Lua does not go:

- Signals, phrases and rule text. They stay in `signals.rs` and the `.hmn` files, so nothing outside them can write a rule.
- The learning math (3 hits in 30 days). It stays a non-goal to change it.
- Colors. They follow the dotfiles theme with rex's fallbacks, as above.

Safety:

- `config.lua` runs sandboxed: base, string, table and math only. No `io`, `os`, `require` or `load`. It cannot read files, run commands or reach the network.
- A broken `config.lua` is ignored with one yellow warning on stderr, and the defaults hold. It never breaks a command.
- The hook never reads either file.
- Other tools' settings (rex, mill) stay in their own repos. rex already has `config.lua`.

**open**: the Lua engine. See [decisions](#decisions).

## Hook behavior

**agreed**, and kept exactly:

- `t hook` reads at most 1 MiB of JSON from stdin, takes the `prompt` field, counts signals, prints nothing, exits 0 on any error.
- Prompts over 2000 characters count nothing.
- No prompt text is stored.

**proposed**:

- `main.rs` returns from the hook path before any output-mode, color or width code runs.
- A timing test keeps the hook under 20 ms.
- The hook writes the `hook` source field; `t note` writes `note`.

## Refinement answers

**agreed**: `t/skills/t/refine.html` is a static review artifact with 100 questions. Its 9 sections: identity 10, voice 14, humor 12, decisions 12, evidence 10, engineering 12, boundaries 10, taste 10, workflow 10. Submit downloads JSON. `t/test.sh` checks for 100 distinct questions with yes/no or labeled 1 to 5 controls. It also checks for local JSON and a CSP that blocks all network. t does not serve it. An agent previewing it on localhost uses 2814, then 2815 and up.

**proposed**: t reads the answers back, as plain commands.

### One source for the questions

`t` reads `refine.html` at compile time with `include_str!`, the way it reads the rules, and parses each `<fieldset>`: section, kind, question, scale labels. A test asserts 100 parsed. The page stays the only copy.

### Answer file

The page's shape, unchanged:

```json
{
  "created": "2026-12-29T10:00:00.000Z",
  "answers": [
    { "id": 11, "section": "voice", "kind": "1-5", "question": "How short should a default answer be?", "answer": "4" }
  ]
}
```

`answer` is `"yes"`, `"no"`, `"1"` to `"5"`, or `null`. t stores it at `<state>/refine/answers.json` in the same shape, so `t refine export` can be imported again.

### Import

- At most 256 KB, valid JSON, the shape above.
- An answer applies when its `id` and exact `question` text match a current question. A reworded question puts the answer under `stale`, reported, never applied.
- An answer must fit its kind; otherwise the import fails and names the id.
- Control characters are dropped from every string before it is printed.
- Merge: newest `created` wins per question. `null` never clears an answer.
- It prints `imported 38 · 2 stale · 60 open`.

### What answers do

Nothing by themselves. `t refine report` prints each section's answers with the rule file it maps to. An agent reads that, proposes `.hmn` edits, and he approves them. The rule that nothing pasted or imported writes a rule holds.

## Data, state and migration

**agreed**: state lives in `$T_STATE`, else `~/.local/state/t`.

| File | Now | Next |
|---|---|---|
| `events.tsv` | `at \t kind \t signal`, append-only | the same, plus an optional 4th field `source` (**proposed**) |
| `learned.hmn` | rebuilt from events, atomic rename | unchanged, byte for byte |
| `refine/answers.json` | none | **proposed**, see above |

Migration: none. The next release reads current state as is. The current binary also reads the next release's state: it ignores a 4th field and skips unknown kinds and signals. A test runs a fixed `events.tsv` through both paths and expects the same `learned.hmn`.

Concurrency: the hook and `t note` can write at once. One short line per append with `O_APPEND` is atomic on a local disk, and `learned.hmn` goes through a temp file and a rename. No lock file.

**proposed**: leave `XDG_STATE_HOME` alone. Honoring it would move the folder for people who set it.

## Privacy and safety

- **agreed**: no prompt text stored or printed.
- **agreed**: rule text only from `signals.rs` and the compiled `.hmn` files; learned rules are style only.
- No network, no server, no telemetry, no update check.
- Subprocesses: only today's `rex --version` and `mill --version`.
- Files read: in `text` mode, `~/dotfiles/theme/active` and one `colors.env` from that folder. Only `#rrggbb` values are used, so a theme file can't send text to the terminal.
- Untrusted input is imported JSON and lines in `events.tsv`. Both are checked, and control characters are dropped before printing, so a crafted file can't send escape codes to the terminal.
- `text` mode only adds SGR color codes. No cursor movement, no clearing, no title changes, no alternate screen.
- Test fixtures use made-up times and the shipped signal names.

## Errors and exit codes

**agreed**: 0, 1 and 2 keep their meaning. **proposed**: no new codes.

| Case | Message | Exit |
|---|---|---|
| unknown command | `t: unknown command "x". Run: t --help` | 2 |
| unknown signal | `t: no signal "x". List them: t signals` | 2 |
| `--json` on a command without it | `t: t quote has no --json. Run: t --help` | 2 |
| `t find` with no hit | `t: no line has "x". Try fewer words` | 1 |
| state folder unwritable | `t: <path>: permission denied. Set T_STATE to a folder you own` | 1 |
| bad import file | `t: answers.json: answer 12 is "maybe". Use yes or no` | 1 |
| `t lint` finds something | the findings | 1 |
| `t hook` fails | nothing | 0 |

With `--json`, an error is `{"v":1,"error":{"code":2,"msg":"..."}}` on stderr and nothing on stdout, as rex does.

## Terminal compatibility

**proposed**, checked by hand before release:

| Where | Checks |
|---|---|
| Ghostty with the dotfiles theme | 24-bit colors match `colors.env` |
| a build with no `theme/` folder, or a theme missing a key | rex fallback for that state only |
| macOS Terminal.app, iTerm2, kitty, WezTerm, Alacritty | 24-bit or 256 colors, width cut |
| `TERM=linux` | 16 named slots |
| tmux | colors pass through, width from the pane |
| SSH from a phone at 40 to 60 columns | cut on words, no wrapping |
| Linux console | `T_ASCII=1` reads well |
| a pipe, `less -R`, `NO_COLOR=1`, `TERM=dumb` | the right mode each time |
| Windows Terminal | builds and runs; `link.rs` already handles Windows |

Accessibility: every state has a glyph and words. `T_ASCII=1` serves fonts without the glyphs and screen readers that read symbols badly. Nothing moves or blinks. `--json` serves any tool that reads output for him.

## Architecture

**proposed**. Existing modules keep their jobs; two small modules are added.

```
t/cli/src/
  main.rs      arguments; hook fast path first; dispatch
  out.rs       mode (text, txt, json), color and ASCII switches, width, the glyph table,
               theme read and rex fallbacks
  refine.rs    parse refine.html, import, merge, export, report
  render.rs    phase 8: md and english views of a .hmn file
  config.rs    phase 8: t config, config.toml, sandboxed config.lua, precedence
  docs.rs      as now, plus find() across every file
  store.rs     as now, plus counting(), hits_for(), the optional source field
  signals.rs   as now
  lint.rs      as now
  link.rs      as now, plus drift() for the build check
  tools.rs     as now
```

Boundaries:

- `out.rs` holds every glyph and every SGR code. A test fails on an escape code anywhere else.
- `txt` output for current commands comes from today's code paths, unchanged, so the compatibility test watches one thing.
- The hook path returns before `out.rs` is touched.
- New dependencies: none expected. `serde_json` covers JSON, std covers TTY checks (`IsTerminal`) and width (`COLUMNS`). Reading the terminal width without `COLUMNS` needs one `ioctl`, which `unsafe_code = "forbid"` blocks. So width comes from `COLUMNS` and falls back to 80, with no new crate. If that proves too weak, the one allowed new dependency is a terminal-size crate.

## Release, install and migration

- **agreed**: install stays `cargo install --path t/cli`, then `t link` once per machine. No brew, no release binaries, no self-update.
- **agreed**: t is a v0 beta. The version strings (`Cargo.toml`, `main.hmn`, `full.hmn`) and the "v1" lines in both READMEs stay as they are in this task.
- **agreed**: the next release is 0.1.0. Setting it is one release step. It moves the three version strings together, and a test checks they match. It also updates the "v1" lines in `t/skills/t/README.md` and `t/cli/README.md` and the version table, which today starts at 1.0.0.
- State needs no migration (see above).
- `bash t/test.sh` keeps running `cargo test --locked`.

## Tests

Keep all 26. Add, **proposed**:

| Test | Checks |
|---|---|
| pipe output | every current command piped matches strings captured from today's build, byte for byte |
| hook | silent, exit 0 on good, bad and huge input; under 20 ms |
| state | a fixed `events.tsv` gives the same `learned.hmn`; a 4-field file parses |
| text mode | bare `t`, `t signals`, `t signals <name>`, `t refine` at `COLUMNS` 120, 80 and 50, with and without `T_ASCII` and `NO_COLOR` |
| escapes | no SGR code outside `out.rs`; nothing but SGR in `text` output |
| glyphs | each glyph one cell, narrow or neutral, no emoji form |
| theme | a fixture `colors.env` gives its colors; `$key` references resolve; a missing key or bad value falls back to rex for that state; a missing folder falls back for all |
| fallback | rex fallback values pinned, needs-you `#4BE37F` |
| cues | with `NO_COLOR`, every state still shows its glyph, and needs-you and failed stay bold |
| mode | `--json`, terminal and pipe pick the right mode; `CLICOLOR_FORCE` forces color |
| json | each `--json` command gives `v`, `cmd`, `data`; errors on stderr only |
| find | all words must match; no hit exits 1 |
| build check | an edited file on disk shows `⚑ build` on a terminal only |
| refine parse | 100 questions; sections and kinds match `t/test.sh` |
| refine import | good file, bad answer, stale question, `null` never clears, control characters dropped, 256 KB cap |
| views | every core and library file renders as md and english with no leftover keyword line; `hmn` is byte for byte |
| config | set, get, unset, list; precedence flag, env, lua, toml, default; a broken `config.lua` warns and falls back; the sandbox has no `io` or `os` |
| check | a stray `.md` or `.txt` rule file fails `t check` with exit 1; the allowed files pass |

`t/test.sh` allows only `.rs`, `Cargo.toml`, `Cargo.lock` and `README.md` in `t/cli/`, so expected output lives in `.rs` files as raw strings.

## Acceptance criteria

1. Every current command, piped, matches today's output byte for byte.
2. `t hook` stays silent, exits 0 and runs under 20 ms.
3. No command opens a full-screen view, moves the cursor or waits for a key.
4. Bare `t` on a terminal shows learned, counting, muted, tools and needs-you in 24 rows or fewer.
5. `t signals <name>`, `t log`, `t find` and the `t refine` commands work as specified, with `--json` where listed.
6. Glyphs, ASCII forms and weights match the state table. Needs-you is a bold `⚑`, done a plain `✓`, so neither rests on color.
7. Colors come from the active dotfiles theme, with rex's default per state when the theme has none. Needs-you falls back to `#4BE37F`. All of it lives in `out.rs`.
8. `NO_COLOR`, `CLICOLOR_FORCE`, `TERM=dumb` and `T_ASCII=1` each behave as specified.
9. Refinement import, export and report share one store, and nothing writes a rule.
10. `hmn validate t/skills/t/main.hmn`, `hmn validate t/skills/t/full.hmn`, `cargo test` and `bash t/test.sh` pass.
11. READMEs, the handoff and `SKILL.md` describe the new commands.
12. With no settings, every command prints what it printed before phase 8. `t check` fails on any rule file that is not `.hmn`.

## Phases

Each phase is one rex worker with a brief: objective, files owned, boundaries, proof, report. Count, time and spend are capped before it starts, and someone other than its author reviews it, per `tools.hmn`.

| Phase | Builds | Needs | Proof |
|---|---|---|---|
| 0 | his yes on this plan | this page | noted in the handoff |
| 1 | `out.rs`: modes, glyphs, weights, theme colors with rex fallbacks, width; current commands styled on a terminal | 0 | pipe, escape, glyph, mode, theme and fallback tests |
| 2 | COUNTING and NEEDS YOU in bare `t`; `t signals <name>`; `t log`; source field | 1 | state and text-mode tests |
| 3 | `t find`; build check | 1 | find and build-check tests |
| 4 | `refine.rs`: parse, import, export, report | 1 | refine tests |
| 5 | `--json` on the listed commands | 2, 3, 4 | json tests |
| 6 | docs: READMEs, handoff, `SKILL.md` | 1 to 5 | full gate, terminal checklist |
| 7 | release 0.1.0 | 6 | version test, `bash t/test.sh` |
| 8 | `t check` and the hmn-only rule; `render.rs` views; `config.rs`: `t config`, `config.toml`, `config.lua` | 1 merged, own issue | views, config and check tests |

Phases 2, 3, 4 and 8 can run in parallel after 1. When 8 lands before 6, phase 6 documents it too.

## Risks

| Risk | Effect | Guard |
|---|---|---|
| Piped output changes by accident | agents misread | byte-for-byte test on every command |
| An agent in a PTY gets color codes | noise in its context | same words as `txt`; SGR only; `NO_COLOR=1` in agent settings if it matters |
| The hook slows down | slower prompts | hook returns before output code; timing test |
| A theme's needs-you and done colors look alike | needs-you missed | different glyphs, and needs-you is bold |
| The theme folder moves or a key is renamed | colors fall back to rex | per-state fallback, theme test with a fixture |
| A theme meant for dark terminals shown on a light one | weak colors | glyph, weight and words carry the state |
| Questions fork between the page and t | answers that don't match | parse the page at compile time; count test |
| Scope grows back toward an app | weight, and against his answer | the non-goals and the `cli_look` rule |
| `t` shadowed by an alias | wrong program | known trap, in the README |

## Decisions

### Decided

| Decision | Answer |
|---|---|
| Frontend or full-screen UI | none. t is an agent with a CLI |
| Version | v0 beta; next release 0.1.0; no version change in this task |
| "Needs you" in CLI output | rex's green semantic: `⚑` bright green, done a calmer green |
| Where CLI colors come from | the active dotfiles theme when it has a usable color for the state; rex's default otherwise, `#4BE37F` for needs-you. Hackfast's palette is not changed |
| State cues | glyph and weight on every state; color is never the only cue |
| "Needs you" outside the CLI | amber stays in decks, pages and quick apps. Only t's CLI uses green for it |
| Source of look | rex for hierarchy, compactness, state glyphs and restraint; the dotfiles theme for colors, rex's default as fallback |
| Naming | software names as short as possible; company names shorter is better, not required; book titles need not be short |
| Rule format | `.hmn` only, enforced by a rule and `t check`; md and plain English are rendered views |
| Per-file view | a setting per file, set with `t config`, rex style |
| Settings | `~/.config/t/config.toml` written by `t config`; logic in `config.lua` where it makes sense |
| Plain English | a small renderer in t, no new dependency |
| When | phase 8, after phase 1 merges, own issue |

### Open

One, for phase 8: the Lua engine. Both keep t's own code Rust only.

| Option | Upside | Cost |
|---|---|---|
| **recommended**: `mlua` with vendored Lua 5.4 | mature, real Lua, sandbox is built in | compiles Lua's C source at build time; the first new dependency besides `serde_json` |
| `piccolo`, a Lua VM in pure Rust | nothing but Rust in the build | young, incomplete standard library, API still moving |
| no Lua: `config.toml` only | no dependency | `format` cannot be a function; extra link folders and tools become lists in TOML |
