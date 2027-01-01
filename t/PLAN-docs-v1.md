# t documentation plan

Status: implemented. The guides live in `docs/`.

## Goal

Give people and agents one short entrypoint for the t skill, its CLI, configuration, privacy model, and integrations without duplicating the command reference or the Human source rules.

## Current sources

| Source | Authority |
|---|---|
| `skills/t/main.hmn`, imported rules and library | Rule behavior and agent voice |
| `skills/t/SKILL.md` | How an agent loads and uses t |
| `cli/README.md` and `cli/src/` | CLI commands, settings, output and errors |
| `cli/tests/` and `test.sh` | Verified behavior and acceptance checks |
| `HANDOFF.md` | Development state only; kept out of this repo |

When docs disagree with code, tests, or the Human rules, those sources win. Fix the docs; do not silently change behavior to match them.

## Style

Follow Rex's docs: plain Markdown, a concise opening, audience-based entrypoints, tables for references, short task-oriented guides, relative links, tested commands, and a clear source-of-truth statement. Keep the top-level `t/README.md` short and link to the new index. No site generator or new dependency.

## Proposed sequence

1. **Inventory:** verify every documented command, setting, environment variable, state file, and link against `cli/README.md`, source, and tests.
2. **Navigation:** add `docs/index.md` with audiences and links. Keep `cli/README.md` as the command reference rather than cloning it into `docs/`.
3. **Core guides:** write quickstart, agent/skill usage, configuration, and privacy pages.
4. **Support guides:** write architecture, integrations, and troubleshooting only for behavior that exists and is verified. Exa belongs here only after the canonical Exa skill is installed and implementation is reviewed.
5. **Validation:** check links and snippets, run the t gate and Rust tests, and manually compare each reference claim to its source.

## Proposed file map

```text
t/docs/
  index.md
  quickstart.md
  agent.md
  configuration.md
  privacy.md
  architecture.md
  integrations.md
  troubleshooting.md
```

Keep this plan and its spec at the `t/` root. They are planning artifacts, not user-facing docs.

## Out of scope

- Rewriting Human rules or changing CLI behavior.
- A generated website, API, or new `t docs` command.
- Repeating the full CLI reference in a second file.
- Documenting unimplemented integrations as if they work.

## Acceptance checks

- Every page is linked from `docs/index.md` or intentionally internal.
- The index routes each audience to one starting point.
- CLI details remain in `cli/README.md`; skill rules remain in `.hmn` and `SKILL.md`.
- Commands and config examples run as written or are marked illustrative.
- No real API keys, private state, local machine paths, or personal data appear in user docs.
- `bash t/test.sh` and `cargo test --locked --manifest-path t/cli/Cargo.toml` pass after implementation.
