# Integrations

`t` is a local CLI and skill. It does not need an API key, a network service, or an external search provider to run.

## Agent homes

`t link` links `~/.agents/skills/t` and `~/.claude/skills/t` to the skill folder of the checkout `t` was built from. Codex, pi, Claude Code, and other agents that read those folders can then load the skill. `t link` never replaces anything: if either path already holds a real file, a folder, a dangling link, or a link to another checkout, it prints `t: <path> is something else. Move it, then: t link` and exits `1`. It is safe to rerun once the links point at the same checkout.

The repository's `install.sh` links only the Claude Code folder, `~/.claude/skills/t` (or `$AGENT_HOME/skills/t`). Like `t link`, it never replaces a real file, a folder or a link to another checkout.

`t` does not launch or configure an agent runtime. Each agent must be able to read the linked skill and run the `t` executable from `PATH`.

## Optional tools

Bare `t` reports whether the owner's tool `rex` is ready. If it is on `PATH`, t runs `rex --version` and reads the first line. A missing tool is reported, not an error.

## Network and external services

The `t` code makes no network requests, and no external service integration is implemented in this release. Do not add API credentials or describe an external provider as supported unless a reviewed implementation exists.

Building needs the network once: `cargo install` downloads the crates in `cli/Cargo.lock`, and `cargo test` also fetches the Human parser from GitHub for the rule syntax tests.
