# Quickstart

Build from a checkout of the agents repository with Rust 1.88 or newer (the code uses Rust 2024 edition `let` chains). The first build downloads crates, so it needs the network, and it needs a C compiler because the `config.lua` support builds Lua 5.4 from vendored C source. The CLI has no runtime service to start.

## Build and link

From the repository root:

```sh
cargo install --locked --path t/cli
t link
```

`cargo install` builds the CLI and compiles the skill rules into it. `t link` creates links for agent homes that read `~/.agents/skills` and `~/.claude/skills`. It refuses to replace a real file, directory, or different symlink. Install from the main checkout, not a disposable worktree, or the links may point at a checkout that later disappears.

If `t` is not found afterward, make sure Cargo's install directory is on `PATH` (usually `~/.cargo/bin`). See [Troubleshooting](troubleshooting.md).

## Try read-only commands

```sh
t
t quote
t prompt
t signals
t doc voice --format md
t find price worth
```

These inspect status or rule content. `t note`, `t undo`, `t redo`, `t config set`, and `t refine import` change local state or settings; read their help or the [CLI reference](../cli/README.md) before using them.

## Next

- [Agent guide](agent.md) explains how the skill loads its rules.
- [Configuration](configuration.md) covers output preferences.
- [Privacy](privacy.md) explains what `t` stores locally.
- [CLI reference](../cli/README.md) lists every command and exit code.
