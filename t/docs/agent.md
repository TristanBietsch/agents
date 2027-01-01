# Agent guide

`t` is a skill plus a CLI that any agent can load; it brings no model or agent runtime of its own. Read [`../skills/t/SKILL.md`](../skills/t/SKILL.md) first; it tells an agent how to load the rules.

## Load the rules

1. Run `t prompt` to read the core Human rules and currently learned rules.
2. If `t` is unavailable, read [`../skills/t/main.hmn`](../skills/t/main.hmn) and every file it imports from `../skills/t/rules/`.
3. Read a library file only when a rule points to it or the task needs it. Use `t doc` to list files and `t doc <name>` to render one.
4. Open a chat with `t quote` as directed by `SKILL.md`.

The rule source is `.hmn`. Markdown and English output from `t doc` or `t prompt` are views; do not save a rendered view over a Human source file. Human keywords carry meaning: `NEVER` is a hard stop, `MUST` is required, `SHOULD` allows a reasoned exception, and `FLOW` gives ordered steps.

## Find a rule

- `t doc` lists the rule files.
- `t doc voice` prints one file.
- `t doc voice --format md` or `--format english` renders a view.
- `t find price worth` searches all rule lines that contain every supplied word.
- `t signals` lists correction signals; `t signals <name>` shows one in full.

For machine-readable output, use `--json` only on the commands that support it; the complete list is in the [CLI reference](../cli/README.md). `t` never waits for an interactive answer.

## Change rules

Edit the `.hmn` source in `skills/t/`, validate it with Human (`hmn validate t/skills/t/main.hmn` from the repository root), and rebuild `t` from the main checkout. A rendered Markdown or English view is not a source file. The [architecture guide](architecture.md) explains which files compile into the binary.
