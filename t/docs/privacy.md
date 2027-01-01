# Privacy and local state

`t` is local software. Its CLI does not send data to a service. The rule text is compiled into the binary; runtime learning and refinement data stay in the local state directory.

## What is stored

The default state directory is `~/.local/state/t`; `T_STATE` can select another directory. The event log records correction signal names, timestamps, and whether a hit came from the hook or `t note`. It does not store the prompt text. The learned rules are rebuilt from the event log; a replay file is a cache. Refinement answers are stored under `refine/answers.json` after a valid import.

`t hook` reads JSON from standard input and uses its `prompt` field only to identify a known correction signal. Prompts longer than 2,000 characters are ignored. The prompt text is not written to the event log. The hook returns without output and is designed not to block the agent prompt.

The refinement page downloads a local JSON file. `t refine import <file>` validates that file and stores answers locally; it does not send them anywhere. Imported answers are proposals for an agent to read, not edits to rules.

## Reset and backup

Removing the state directory resets learned signals and imported refinement answers. It does not change the compiled rules or source files. Back up the directory only if you want to retain that local history; treat it as private user data. Do not include state files in a repository or share them as examples.

For exact file formats, limits, and error handling, see the [CLI reference](../cli/README.md) and the implementation under `cli/src/`.
