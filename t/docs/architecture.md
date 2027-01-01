# Architecture

`t` has two parts: Human rule files in `skills/t/` and a Rust CLI in `cli/`. The CLI compiles the rule files into the binary, so changing a rule requires rebuilding and reinstalling `t`.

```mermaid
flowchart LR
  prompt[Agent prompt] --> hook[t hook]
  hook --> events[events.tsv]
  note[t note] --> events
  events --> learned[learned.hmn]
  learned --> read[t prompt]
  source[skills/t/*.hmn] --> build[Cargo build]
  build --> binary[t CLI]
  binary --> read
```

The event log is the source for learned state. `store.rs` appends and replays events, then rebuilds the learned view. `signals.rs` defines the known correction signals and how prompt text maps to them. `docs.rs` serves the compiled Human rules and `render.rs` turns them into Markdown or English views. The `refine` module validates and stores answers without writing rules. `link.rs` creates skill links; `config.rs` handles display settings.

Useful entry points in `cli/src/`:

| Module | Responsibility |
|---|---|
| `main.rs` | Command dispatch and top-level behavior |
| `signals.rs` | Signal names, phrases, and matching |
| `store.rs` | Event log, replay, and learned-state view |
| `docs.rs` | Compiled rules and prompt output |
| `render.rs` | Markdown and English views, and the `.hmn`-only check |
| `browse.rs` | `t find`, and the build check in bare `t` |
| `config.rs` | Config files and precedence |
| `refine.rs` | Refinement import, export, and report |
| `link.rs` | Safe skill symlink creation |
| `lint.rs` | Voice-rule checks for `t lint` |
| `tools.rs` | Readiness of optional tools |
| `out.rs` | Plain, terminal, and color output |
| `json.rs` | `--json` documents and errors |

Rust source and tests define behavior. Human files define the agent rules. The [CLI reference](../cli/README.md) remains the detailed command reference.
