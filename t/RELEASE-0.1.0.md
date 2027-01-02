# t 0.1.0

The first release of `t`, a beta. The rules and the CLI share one version: `cli/Cargo.toml`, `skills/t/main.hmn` and `skills/t/full.hmn` all say 0.1.0, and `cli/tests/version.rs` fails when they differ. `t --version` prints `t 0.1.0`.

t 0.1.0 is built and its tests pass. The tag has not been made.

## What is in it

- The rules: 15 core files and 14 library files, all in Human. `t check` fails on any rule file that is not `.hmn`.
- Learning from use. 3 corrections of one kind in 30 days switch on a rule, and `t undo` drops it for good. Each hit records whether it came from `hook` or `note`. Old `events.tsv` files still read.
- Bare `t` on a terminal shows LEARNED, COUNTING, MUTED, TOOLS and NEEDS YOU in 24 rows or fewer. It uses rex's glyphs and the dotfiles theme colors, with rex's defaults when the theme has none.
- New commands: `t signals <name>`, `t log [n]`, `t find <words>`, `t check [folder]`, `t refine` (with `import`, `export` and `report`), and `t config` (with `get`, `set` and `unset`).
- `--format hmn|md|english` on `t doc` and `t prompt`. md and English are views only.
- `--json` on `t`, `t signals`, `t learned`, `t log`, `t find`, `t lint` and `t refine`. Errors come as JSON on stderr.
- Settings in `~/.config/t/`: `config.toml`, written by `t config set`, and `config.lua`, written by hand and run in a sandbox.
- Output switches: `NO_COLOR`, `CLICOLOR_FORCE`, `TERM=dumb`, `T_ASCII` and `COLUMNS`.

Piped output of every command from before matches the old bytes, with three exceptions:

- `--help` lists the new commands.
- `--version` prints 0.1.0.
- `t prompt` prints `version = "0.1.0"` and one more line, the hmn-only rule in `authority.hmn`.

`cli/README.md` documents every command, setting, env var and exit code. `CHECKLIST.md` is the terminal check, run in a pty.

## Before the tag

1. Review the worktree diff and commit the t paths in the main agents checkout, signed.
2. Run `bash t/test.sh` from the agents repo root.
3. Tick the 0.1.0 rows at the end of `CHECKLIST.md` that need a person: Ghostty with the theme, macOS Terminal.app or iTerm2, tmux, and SSH from a phone at 40 to 60 columns.

kitty, WezTerm, Alacritty, the Linux console and Windows Terminal are not verified for 0.1.0.

## Install

From the main checkout, never a worktree. `t link` points the skill folders at the checkout `t` was built from.

```sh
cargo install --path t/cli
t link
```

## Tag

Run in the main agents checkout once the commit is in. The tag is signed (`tag.gpgsign` is on), and the `t-` prefix keeps it apart from the repo's other projects.

```sh
git tag -s t-v0.1.0 -m "t 0.1.0"
```

Push it only when he says so.
