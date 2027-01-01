# t documentation specification

Status: implemented as a Markdown guide set under `t/docs/`.

## Contract

- `docs/index.md` is the navigation root and lists audience entrypoints, guides, and references.
- `t/README.md` remains a short package overview and links to the index.
- `skills/t/README.md` remains the skill-specific overview and links to the agent guide.
- `cli/README.md` remains the full CLI reference. The docs index links to it; `docs/` does not fork its command, flag, exit-code, or setting tables.
- Human files remain the source for rules. Rust source and tests remain the source for CLI behavior. Docs describe those sources and never replace them.
- Markdown only. No generated site, runtime code, dependency, or `t docs` command.

## Navigation

`docs/index.md` must start with a one-sentence description and the source-of-truth rule, then use Rex-style tables:

| Audience | Start here |
|---|---|
| New user | `quickstart.md` |
| Agent author | `agent.md` |
| Operator | `configuration.md`, `privacy.md`, `troubleshooting.md` |
| Contributor | `architecture.md`, then `../cli/README.md` |

The index must also list each guide with a one-line purpose and link to the CLI reference and skill README.

## Page requirements

| Page | Required content |
|---|---|
| `quickstart.md` | Supported prerequisites; install/build from a checkout; `t link`; first safe commands; expected outcomes; next links. No command that changes global config without explaining it. |
| `agent.md` | How `SKILL.md`, `main.hmn`, imports, and on-demand library work; how to use `t prompt`, `t doc`, and `t find`; the distinction between Human source and rendered views. |
| `configuration.md` | Exact precedence, config files, keys, and environment variables from source/tests; defaults; validation errors; examples with fake values only. |
| `privacy.md` | What t stores and does not store; state paths and `T_STATE`; refine-answer handling; reset/backup implications; key and prompt-data handling. Do not claim stronger privacy than code proves. |
| `architecture.md` | Skill-to-CLI relationship, compile-time rule loading, state flow, signal/refine paths, and module pointers. One small diagram only if it clarifies a real flow. |
| `integrations.md` | Supported agent links and optional external tools. Exa details may be added only after the canonical `build-with-exa` skill has been read and the integration is implemented; `EXA_API_KEY` is documented as an environment/secret, never as a literal. |
| `troubleshooting.md` | Verified symptoms, cause, and next action for missing commands, stale compiled rules, link conflicts, invalid settings, permissions, and common CLI exit codes. |

## Link and command rules

- Use relative links within the repository.
- Link to `../cli/README.md` for the complete command matrix.
- Do not copy commands from memory when they can be checked against CLI help or tests.
- Keep example paths portable; use `$HOME` or clearly labeled placeholders, never the owner's machine path.
- Mark examples that require a real external service, credential, or network.
- No live keys, real account identifiers, personal state files, or production data in examples.

## Acceptance

1. Every link resolves from the file containing it.
2. Every command example is checked against the current CLI or explicitly labeled illustrative.
3. Every configuration key and environment variable is present in source/tests; no undocumented setting is introduced by docs.
4. The CLI README remains the sole detailed command reference.
5. The `t` gate and locked Rust test suite pass.
6. A manual pass confirms the index, audience routing, privacy claims, and source-of-truth links are coherent.
