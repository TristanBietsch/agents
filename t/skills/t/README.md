# t

a working copy of me, for any agent. businessman, artist, engineer, athlete, warrior.

**0.1.0**, 2026-12-30. the first release, a beta. everything before it was a draft.

the rules are written in [Human](https://human-lang.org). this page and `SKILL.md` are the only markdown, because agents look for `SKILL.md` by name.

```
SKILL.md     how an agent loads the rest
main.hmn     the core. every chat gets it
rules/       15 files the core imports
library/     read one at a time: books, principles, companies, playbooks
starter/     working code for a web page: astro config, css, vim keys
full.hmn     core and library together, for the compiler
```

```sh
cargo install --locked --path t/cli && t link   # connect every agent
hmn validate t/skills/t/main.hmn                                     # check an edit, from the agents repo
t prompt | pbcopy                                                    # an agent with no skills folder
t find price worth                                                   # every rule line with both words
t doc voice --format md                                              # one file as Markdown, a view only
t check                                                              # exit 1 on a rule file that is not .hmn
```

the rules stay `.hmn`. md and English are views `t` renders, never sources (`authority.hmn`). every command is in the [CLI readme](../../cli/README.md). See the [agent guide](../../docs/agent.md) for the loading workflow.

on from the first word, in any agent's global instructions:

```
Read ~/.agents/skills/t/SKILL.md before your first reply and follow it.
```

using it as yourself? start with `rules/identity.hmn`. the rest is mostly habits.

don't save `hmn fmt` output over these files. it drops the comments.

## versions

one number for the rules and for `t`, in `main.hmn`, `full.hmn` and `t/cli/Cargo.toml`. a test fails when they differ.

| change | bump |
|---|---|
| wording, a new example, a new book | 0.1.x |
| a new rule, file, signal or command | 0.x.0 |
| a rule that reverses an old one, or anything in `authority.hmn` | 0.x.0 while in beta, x.0.0 from 1.0.0 on |

| version | date | what |
|---|---|---|
| 0.1.0 | 2026-12-30 | the first release. 15 core files, 14 library files, all in Human. `t` learns from use, shows it on a terminal in the rex look, finds rule lines, checks that every rule is `.hmn`, renders md and English views, reads settings, stores refine answers and speaks `--json` |
