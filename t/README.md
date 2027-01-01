# t

A working-copy skill and a small Rust CLI that serves its rules and learns from corrections. Version `0.1.0` is a beta.

- [`skills/t/`](skills/t/): the agent skill, Human rules, library, and starter files.
- [`cli/`](cli/): the Rust CLI.
- [`docs/`](docs/index.md): user guides and navigation.
- [`cli/README.md`](cli/README.md): the complete command reference.

From the repository root:

```sh
cargo install --locked --path t/cli
t link
```

Install from the main checkout so the skill links do not point at a disposable worktree. See the [quickstart](docs/quickstart.md) and [agent guide](docs/agent.md).

Maintainers: `bash t/test.sh` is the gate. [CHECKLIST.md](CHECKLIST.md) holds the terminal checklist, and [RELEASE-0.1.0.md](RELEASE-0.1.0.md) the release notes.
