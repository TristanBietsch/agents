# t: terminal checklist

The release check from `PLAN-cli-v2.md` (Terminal compatibility, Tests), run for real. Run on 2026-12-30, macOS, against the release build of this tree (`cli/target/release/t`), on branch `overnight`. Nothing was installed.

How: a Python script opened a real pty (`os.openpty`) for stdout and stderr and ran each command in it, with a scratch `HOME` and `T_STATE` (3 `shorter` hits, 1 `why` hit, `human` muted). TERM was `xterm-256color` and COLUMNS was 80 unless a row says otherwise. SGR codes were stripped before a first line was recorded. A long first line is cut at 110 characters with `…`. A pipe means stdout was not a pty. Run it again before each release; a row that changes is a finding.

## Every documented command

| command | first line | exit |
|---|---|---|
| `t --help` | `t: the t skill's memory for how you like things` | 0 |
| `t --version` | `t 0.1.0` | 0 |
| `t` | `t  1 on · 1 counting · 1 muted · 4 heard` | 0 |
| `t learned` | `# written by t from usage. do not edit. to drop a rule: t undo <signal>` | 0 |
| `t signals` | `● shorter   shorter, too long, tldr, tl;dr, condense, less words, fewer words,…` | 0 |
| `t signals why` | `◌ why       counting · 1/3 in 30 days` | 0 |
| `t log` | `Dec 30 17:43  mute    human` | 0 |
| `t log 2` | `Dec 30 17:43  mute    human` | 0 |
| `t quote` | `"Do nothing which is of no use." - Miyamoto Musashi, The Book of Five Rings` | 0 |
| `t prompt` | `# t, v1` | 0 |
| `t prompt --format english` | `t, v1` | 0 |
| `t doc` | `core     identity opening voice humor opinions stoic judgment business engineering taste admires tools authori…` | 0 |
| `t doc voice` | `# how he talks` | 0 |
| `t doc biz price` | `# one hundred, same as engineering. t doc biz price searches.` | 0 |
| `t doc voice --format md` | `how he talks` | 0 |
| `t doc voice --format english` | `how he talks` | 0 |
| `t find price worth` | `business:10  MUST price on what it is worth, never on what it cost` | 0 |
| `t check` | `✓ 31 rule files are .hmn` | 0 |
| `t check <scratch>/stray` | `✗ notes.md  not .hmn. Move the rule into a .hmn file` | 1 |
| `t config` | `format          hmn      default` | 0 |
| `t config set format.voice md` | `format.voice    md       config.toml` | 0 |
| `t config get format.voice` | `md       config.toml` | 0 |
| `t config unset format.voice` | `format.voice    hmn      default` | 0 |
| `t lint draft.txt` | `draft.txt:1: "robust". say what it does, with a number if you have one` | 1 |
| `t lint (stdin)` | `stdin:1: "robust". say what it does, with a number if you have one` | 1 |
| `t lint (a terminal, no file)` | `t: t lint needs a file, or text on stdin. Try: t lint draft.txt` | 2 |
| `t note shorter` | `(no output)` | 0 |
| `t undo why` | `off: why. 't redo why' lets it learn again` | 0 |
| `t redo why` | `listening: why` | 0 |
| `t hook (stdin)` | `(no output)` | 0 |
| `t link` | `linked   <scratch>/main/home/.agents/skills/t` | 0 |
| `t refine` | `refine  0 of 100 · 0 stale · stored in…` | 0 |
| `t refine export > answers.json` | `(no output)` | 0 |
| `t refine import answers.json` | `✓ imported 0 · 0 stale · 100 open` | 0 |
| `t refine report` | `# t refine report. answers only: nothing here changes a rule.` | 0 |
| `t --json` | `{"v":1,"cmd":"status","data":{"counting":[],"heard":5,"muted":["human"],"needs":[],"on":[{"name":"shorter","ru…` | 0 |
| `t signals --json` | `{"v":1,"cmd":"signals","data":[{"name":"shorter","opposite":"longer","phrases":["shorter","too long","tldr","t…` | 0 |
| `t signals why --json` | `{"v":1,"cmd":"signals","data":{"hits":[],"name":"why","needed":3,"opposite":null,"phrases":["explain why","but…` | 0 |
| `t learned --json` | `{"v":1,"cmd":"learned","data":[{"name":"shorter","rule":"MUST cut the reply to half of what you planned, and s…` | 0 |
| `t log --json` | `{"v":1,"cmd":"log","data":[{"at":1798654400,"kind":"unmute","signal":"why","source":null},{"at":1798654400,"ki…` | 0 |
| `t find price --json` | `{"v":1,"cmd":"find","data":[{"file":"business","line":5,"text":"MUST give every build question a price, a buye…` | 0 |
| `t lint draft.txt --json` | `{"v":1,"cmd":"lint","data":{"file":"draft.txt","findings":[{"fix":"say what it does, with a number if you have…` | 1 |
| `t refine --json` | `{"v":1,"cmd":"refine","data":{"answered":0,"sections":[{"answered":0,"name":"identity","total":10},{"answered"…` | 0 |
| `t quote --json` | `{"v":1,"error":{"code":2,"msg":"t quote has no --json. Run: t --help"}}` | 2 |
| `t nope` | `t: unknown command "nope". Run: t --help` | 2 |
| `t signals nope` | `t: no signal "nope". List them: t signals` | 2 |
| `t find zzqx` | `t: no line has "zzqx". Try fewer words` | 1 |

## Terminal behavior

| check | result | what was seen |
|---|---|---|
| COLUMNS=120 t | pass | widest 87 cells, 11 rows |
| COLUMNS=120 t signals | pass | widest 116 cells, 16 rows |
| COLUMNS=120 t signals why | pass | widest 72 cells, 3 rows |
| COLUMNS=120 t refine | pass | widest 39 cells, 11 rows |
| COLUMNS=80 t | pass | widest 77 cells, 11 rows |
| COLUMNS=80 t signals | pass | widest 80 cells, 16 rows |
| COLUMNS=80 t signals why | pass | widest 72 cells, 3 rows |
| COLUMNS=80 t refine | pass | widest 39 cells, 11 rows |
| COLUMNS=50 t | pass | widest 49 cells, 11 rows |
| COLUMNS=50 t signals | pass | widest 49 cells, 16 rows |
| COLUMNS=50 t signals why | pass | widest 49 cells, 3 rows |
| COLUMNS=50 t refine | pass | widest 39 cells, 11 rows |
| COLUMNS=40 t | pass | widest 40 cells, 11 rows |
| COLUMNS=40 t signals | pass | widest 39 cells, 16 rows |
| COLUMNS=40 t signals why | pass | widest 39 cells, 3 rows |
| COLUMNS=40 t refine | pass | widest 39 cells, 11 rows |
| NO_COLOR=1 t | pass | SGR used: none; glyphs kept |
| TERM=dumb t | pass | no escape at all, glyphs kept |
| T_ASCII=1 t | pass | ASCII glyphs o . - ! v x w _ |
| TERM=linux t | pass | 16 named color slots only |
| only SGR in text mode | pass | no cursor moves, no clears |
| theme colors, 24-bit | pass | blue #7A99AC on the on row; needs-you from a $key reference #C2E189 |
| no theme folder: rex fallback | pass | blue #6EA8FE; needs-you bold #4BE37F |
| NO_COLOR=1 with a NEEDS YOU row | pass | no color code; ⚑ link row still bold (SGR 1) |
| theme missing or bad key | pass | blue from the theme, needs-you falls back to #4BE37F |
| 256-color terminal | pass | TERM=xterm-256color, no COLORTERM: 38;5 codes |
| pipe: t \| cat | pass | no escape; today's bytes |
| pipe with NO_COLOR and CLICOLOR_FORCE | pass | NO_COLOR wins: piped bytes |
| CLICOLOR_FORCE=1 t \| less -R | pass | color through a pipe |
| --json on a terminal | pass | same bytes as piped, valid JSON |
| t hook speed | pass | 4.1 ms per run with spawn, release build, 8 events in the state |

## Acceptance criteria

The 12 criteria in `PLAN-cli-v2.md`, checked on 2026-12-30. All tests are under `cli/`.

| # | criterion | result | evidence |
|---|---|---|---|
| 1 | every current command, piped, matches today's bytes | pass | `tests/pipe.rs:236` `piped_output_is_todays_bytes`. A HEAD-vs-tree comparison of 18 commands in 3 states differs only where the plan says: `--help` (new lines), `--version` (0.1.0) and `t prompt` (version line and the hmn-only rule) |
| 2 | `t hook` silent, exit 0, under 20 ms | pass | `tests/harden.rs:151` `the_hook_takes_any_input_quietly` (3 MiB, binary, 200k-deep JSON), `tests/harden.rs:180` `the_hook_runs_under_20_ms` (median of 15). Release: 4.0 ms median. With 100k events in the state, 60 ms (see the note below) |
| 3 | no full-screen view, no cursor moves, nothing waits for a key | pass | `tests/harden.rs:369` `the_switches_behave_as_specified` (SGR only), `tests/harden.rs:457` `nothing_waits_on_a_terminal` (`t lint` and `t hook` on a tty), the "only SGR in text mode" row above |
| 4 | bare `t` shows learned, counting, muted, tools, needs-you in 24 rows or fewer | pass | `tests/pipe.rs:583` `bare_t_fits_in_24_rows`, `src/main.rs` `every_needs_row_still_fits_in_24_rows` |
| 5 | `t signals <name>`, `t log`, `t find`, `t refine` as specified, `--json` where listed | pass | `tests/pipe.rs:631`, `tests/pipe.rs:725`, `tests/browse.rs:88`, `tests/refine.rs:86`, `tests/json.rs` (10 tests) |
| 6 | glyphs, ASCII forms and weights match; needs-you bold `⚑`, done plain `✓` | pass | `src/out.rs:474` `glyphs_are_one_cell_and_never_emoji`, `src/main.rs` `no_color_keeps_glyphs_and_weight`, the NO_COLOR and T_ASCII rows above |
| 7 | theme colors, rex default per state, needs-you `#4BE37F`, all in `out.rs` | pass | `src/out.rs:416` `rex_fallbacks_are_pinned`, `src/out.rs:435` `theme_colors_win_per_state`, `tests/harden.rs:343` `a_missing_or_broken_theme_falls_back_to_rex`, `src/out.rs:606` `no_escape_code_outside_out_rs` |
| 8 | `NO_COLOR`, `CLICOLOR_FORCE`, `TERM=dumb`, `T_ASCII=1` | pass | `tests/harden.rs:369` `the_switches_behave_as_specified`, and the terminal rows above |
| 9 | refine import, export and report share one store; nothing writes a rule | pass | `tests/refine.rs:86` `export_is_the_pages_shape_and_imports_again`, `tests/refine.rs:295`. The only file refine writes is `<state>/refine/answers.json` (`src/refine.rs` `save`). Rules are compiled in with `include_str!` |
| 10 | `hmn validate` main and full, `cargo test`, `bash t/test.sh` pass | pass | all four exit 0 on this tree |
| 11 | READMEs, the handoff and `SKILL.md` describe the new commands | pass | phase 6: every command a doc names was run in the table above |
| 12 | no settings: output as before phase 8; `t check` fails on a non-`.hmn` rule file | pass | `tests/formats.rs:597` `settings_leave_piped_commands_alone`, `tests/formats.rs:212` `a_stray_rule_file_fails_check`, the `t check <scratch>/stray` row above (exit 1) |

## Hardening

Generated inputs, with no new crate (xorshift64, the same every run):

- `src/refine.rs` `fuzzed_files_never_panic`: 4000 mutations of a real file plus 1000 noise files and 100k-deep nesting.
- `src/config.rs` `fuzzed_toml_never_panics` (5000) and `fuzzed_lua_never_panics` (600).
- `src/store.rs` `fuzzed_event_lines_never_panic` (3000) and `dates_at_the_ends_of_time`.
- `src/out.rs` `fuzzed_cuts_stay_inside_the_width` (5000).

None found a panic. These bugs were found and fixed, each with a test:

| bug | fix | test |
|---|---|---|
| one invalid UTF-8 byte in `events.tsv` broke every command (`t: stream did not contain valid UTF-8`) | read bytes, keep the good lines | `tests/harden.rs:65` |
| a cut last line in `events.tsv` swallowed the next hit `t note` wrote | add a newline first when the file doesn't end in one | `tests/harden.rs:65` |
| an unwritable state folder said `t: Permission denied (os error 13)` | `t: <path>: permission denied. Set T_STATE to a folder you own`, exit 1, as the plan says | `tests/harden.rs:97`, `tests/harden.rs:125` |
| `t lint` on a binary file said `stream did not contain valid UTF-8. Check the path` | `<file>: not UTF-8 text. Lint a text file` | `tests/harden.rs:201` |
| a `config.lua` error could print escape codes to the terminal through t's warning | control characters are dropped from the warning | `tests/harden.rs:293` |
| a backtracking pattern in `config.lua` hung t for good (one C call, so the instruction cap never fired) | `string.find` matches plain text only; `match`, `gmatch`, `gsub` are gone | `src/config.rs` `a_pattern_cannot_hang_the_sandbox` |
| `t lint` with no file on a terminal waited for input, and so did `t hook` | `t lint` says what to do (exit 2); `t hook` returns at once | `tests/harden.rs:457` |

Checked and holding: the Lua sandbox has no `io`, `os`, `require`, `load`, `loadfile`, `dofile`, `package` or `debug` (`tests/harden.rs:276`, `src/config.rs` `the_sandbox_has_no_way_out`). Import files that are binary, over 256 KB, 100k deep, empty or full of escape codes fail with one `t:` line and store nothing (`tests/harden.rs:231`). Binary `config.toml` and `config.lua` fall back to the defaults (`tests/harden.rs:319`). Odd `COLUMNS` (1, 0, -3, abc, 20 digits) never fail (`tests/harden.rs:426`).

Hook speed on a big log: the hook reads all of `events.tsv` but replays only the lines added since `replay.json` was saved. That file holds the replayed state plus the length, mtime and hash of the log it came from. Release build, median of 30 runs on 2026-12-30 with 100k events: 65.6 ms before. After: 61.1 ms with no saved state (a full replay, then it saves one), 11.2 ms warm for a repeat, and 11.6 ms warm for a new hit written each run. 3.9 to 4.9 ms on an empty state. The saved state and a full replay give the same rules: `src/store.rs` `the_fold_is_the_replay`, `the_saved_state_gives_what_a_full_replay_gives` (with a log edited by hand, cut short, given a bad line, or cut mid-line), `a_corrupt_saved_state_is_ignored`, `a_state_that_cannot_be_written_never_breaks_a_record`, `old_events_outside_the_window_still_decide`.

## Not run here

These need a person at the terminal. Tick the 0.1.0 rows by hand before the 0.1.0 release. The other rows are not verified in 0.1.0.

| where | check | scope |
|---|---|---|
| Ghostty with the dotfiles theme | 24-bit colors match `~/dotfiles/theme/themes/<active>/colors.env` by eye | 0.1.0 |
| macOS Terminal.app or iTerm2 | colors show, rows cut at the window width | 0.1.0 |
| tmux | colors pass through; width comes from the pane (set `COLUMNS` if it does not) | 0.1.0 |
| SSH from a phone at 40 to 60 columns | rows cut on words, nothing wraps | 0.1.0 |
| kitty, WezTerm, Alacritty | colors show, rows cut at the window width | not verified in 0.1.0 |
| Linux console | `T_ASCII=1` reads well | not verified in 0.1.0 |
| Windows Terminal | builds and runs | not verified in 0.1.0 |
