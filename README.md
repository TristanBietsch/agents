# Agent skills

Reusable, portable skills for agent workflows. This starter repository contains UI mockup and standup skills plus a small installer for Claude Code.

## Contents

- `skills/mockup/` — plan, build, and verify responsive UI mockups from synthetic or approved data.
- `skills/standup/` — assemble a fact-based standup from sources explicitly in scope.
- `install.sh` — link repository skills into an agent home directory without replacing real files.

## Install

```sh
./install.sh
```

By default, skills are linked under `~/.claude/skills`. Set `AGENT_HOME` to use another Claude Code configuration directory:

```sh
AGENT_HOME="$HOME/.claude" ./install.sh
```

The installer is idempotent. It refuses to replace existing files or directories.

## Related public projects

- [Rex](https://github.com/TristanBietsch/rex) — agent session orchestration.
- [dotfiles](https://github.com/TristanBietsch/dotfiles) — development environment configuration.

## License

MIT. See [LICENSE](LICENSE).
