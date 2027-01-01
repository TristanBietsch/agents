# t documentation

`t` is a working-copy skill and a small Rust CLI that serves its rules and learns from corrections.

**Source of truth:** Human files define the rules; Rust source and tests define CLI behavior. This guide describes those sources. For the complete command reference, see [`../cli/README.md`](../cli/README.md).

| Audience | Start here |
|---|---|
| New user | [Quickstart](quickstart.md) |
| Agent author | [Agent guide](agent.md) |
| Operator | [Configuration](configuration.md), [Privacy](privacy.md), [Troubleshooting](troubleshooting.md) |
| Contributor | [Architecture](architecture.md), then the [CLI reference](../cli/README.md) |

## Guides

| Guide | Purpose |
|---|---|
| [Quickstart](quickstart.md) | Build `t`, link the skill, and try read-only commands. |
| [Agent guide](agent.md) | Load the Human rules and read rendered views without changing their source. |
| [Configuration](configuration.md) | Settings, environment variables, and precedence. |
| [Privacy](privacy.md) | Local state, prompt handling, and reset implications. |
| [Architecture](architecture.md) | How the skill, CLI, event log, and compiled rules fit together. |
| [Integrations](integrations.md) | Agent skill links and current integration boundaries. |
| [Troubleshooting](troubleshooting.md) | Verified symptoms and next actions. |

## References

- [CLI command reference](../cli/README.md)
- [Skill overview](../skills/t/README.md)
- [Agent instructions](../skills/t/SKILL.md)
- [Human source rules](../skills/t/main.hmn)
