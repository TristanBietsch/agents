# Troubleshooting

| Symptom | Cause | Next action |
|---|---|---|
| `t: command not found` | Cargo's install directory is not on `PATH`, or the CLI has not been installed. | Install from the repository root with `cargo install --locked --path t/cli`; add `~/.cargo/bin` to `PATH` if needed. |
| `t` runs something else | A shell alias or function named `t` shadows the command. | Run `type t` to see what `t` resolves to. |
| `t link` prints `t: <path> is something else. Move it, then: t link` and exits 1. | A real file, a folder, a dangling link, or a link to another checkout holds the skill path. | Inspect the path and move it aside yourself if appropriate, then rerun `t link`. It never replaces anything. |
| Old rules still appear after editing a `.hmn` file, or bare `t` on a terminal shows `rules changed since this build`. | Rule text is compiled into the installed binary. | Reinstall from the main checkout with the `cargo install` line it prints. |
| An error ending in `Set T_STATE to a folder you own`. | The state directory cannot be read or written. | Set `T_STATE` to a directory you own, then rerun the command. |
| `t config set` exits 2, for example `t: no setting "bogus". List them: t config`. | The key or value is not a supported setting. | Run `t config` to list settings and their sources. The keys are `format`, `format.<file>`, and `ascii`. |
| `t: <path>/config.lua: <error>. Skipped it` | `config.lua` failed to load or returned a bad value. | Fix the file. The other settings still apply meanwhile. |
| `t refine import` rejects a file. | The file is missing, not JSON, over 256 KB (256 × 1024 bytes), or not in the shape `refine.html` saves. | Import the file the page saved. Answers to changed questions still import and are reported as stale. |
| `t check` exits 1. | A file in the skill directory is not a `.hmn` rule file where one is required. | Review the reported path; do not rename a rendered view to `.hmn`. |

Exit code `0` means success. Exit code `1` means a finding or operational failure. Exit code `2` means an invalid command, argument, setting, or flag. `t hook` always exits `0` and prints nothing. See the [CLI reference](../cli/README.md) for the complete list.
