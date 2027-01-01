# Configuration

`t` works with defaults and does not require a config file. Settings affect rendering or local state; they do not change the Human rule source.

| File | Written by |
|---|---|
| `~/.config/t/config.toml` | `t config set` and `t config unset` |
| `~/.config/t/config.lua` | You, by hand. Optional. |

## Precedence

Format and ASCII settings resolve separately. For a rule view, `--format` on `t doc` or `t prompt` wins; otherwise `config.lua` wins over `config.toml`, then the default format is Human (`hmn`). For terminal glyphs, a non-empty `T_ASCII` wins over `config.lua`, then `config.toml`, then the default (`off`). `T_ASCII=0` selects Unicode glyphs; any other non-empty value selects ASCII glyphs. Glyphs apply to terminal output only; piped output never changes.

`NO_COLOR`, `CLICOLOR_FORCE`, `TERM`, `COLORTERM`, and `COLUMNS` affect terminal output. `NO_COLOR` disables color; `CLICOLOR_FORCE=1` can force the terminal look through a pipe, except `NO_COLOR` still wins. `TERM=dumb` disables escape codes unless color is forced. `T_STATE` selects the state directory and is independent of formatting settings.

## Settings

The supported keys are `format`, `format.<file>` for a file listed by `t doc`, and `ascii` (`on` or `off`). Examples:

```sh
t config set format.voice md
t config set format english
t config set ascii on
t config unset format.voice
t config
```

`--format` accepts `hmn`, `md`, or `english`. `t learned` remains Human. The prompt hook reads no formatting settings.

`config.lua` is optional and written by hand. It returns a Lua table; `format` may be a string or a function of the file and command. The sandbox exposes only base, string, table, and math libraries; it does not expose `io`, `os`, `require`, or `load`. A broken Lua config is skipped with a warning, while other settings still apply.

An unknown setting, invalid value, or unsupported flag is a usage error. See the exact commands and exit codes in the [CLI reference](../cli/README.md).
