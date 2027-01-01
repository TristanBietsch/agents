//! The built binary, end to end. Piped output must stay today's bytes; a terminal
//! (forced here with CLICOLOR_FORCE, since a test has no TTY) gets SGR only.
#![cfg(unix)]

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const ESC: u8 = 27;

struct Run {
    out: String,
    err: String,
    code: i32,
}

/// A clean home, fake rex and mill on PATH, and state with one rule on and one muted.
fn sandbox(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("t-pipe-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    for sub in ["bin", "home", "empty", "full"] {
        std::fs::create_dir_all(d.join(sub)).unwrap();
    }
    for (tool, version) in [("rex", "rex 2.3.0"), ("mill", "mill 0.4.2")] {
        let p = d.join("bin").join(tool);
        std::fs::write(&p, format!("#!/bin/sh\necho \"{version}\"\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    std::fs::write(
        d.join("full/events.tsv"),
        "100\thit\tshorter\n1000\thit\tshorter\n2000\thit\tshorter\n3000\tmute\thuman\n4000\thit\twhy\n",
    )
    .unwrap();
    std::fs::write(
        d.join("draft.txt"),
        "A robust tool \u{2014} not just fast.\n",
    )
    .unwrap();
    d
}

fn t(d: &Path, state: &str, args: &[&str], vars: &[(&str, &str)], stdin: &[u8]) -> Run {
    let mut child = Command::new(env!("CARGO_BIN_EXE_t"))
        .args(args)
        .env_clear()
        .env("HOME", d.join("home"))
        .env("PATH", format!("{}:/usr/bin:/bin", d.join("bin").display()))
        .env("T_STATE", d.join(state))
        .envs(vars.iter().copied())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // The hook stops reading at 1 MiB; a closed pipe is fine.
    let _ = child.stdin.take().unwrap().write_all(stdin);
    let o = child.wait_with_output().unwrap();
    Run {
        out: String::from_utf8(o.stdout).unwrap(),
        err: String::from_utf8(o.stderr).unwrap(),
        code: o.status.code().unwrap(),
    }
}

/// Text with every SGR sequence removed, or None when an escape is anything but SGR.
fn strip_sgr(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < b.len() {
        if b[i] == ESC {
            let mut j = i + 1;
            if b.get(j) != Some(&b'[') {
                return None;
            }
            j += 1;
            while b.get(j).is_some_and(|c| c.is_ascii_digit() || *c == b';') {
                j += 1;
            }
            if b.get(j) != Some(&b'm') {
                return None;
            }
            i = j + 1;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

const STATUS_EMPTY: &str = "\
t  0 on · 0 muted · 0 heard

  ○ nothing learned yet. 3 corrections of one kind switch on a rule

  ✓ rex       rex 2.3.0
  ○ mill      mill 0.4.2; wait for v1.0.0
";

const STATUS_FULL: &str = "\
t  1 on · 1 muted · 4 heard

  ● shorter   MUST cut the reply to half of what you planned, and stop after the answer

  ✓ rex       rex 2.3.0
  ○ mill      mill 0.4.2; wait for v1.0.0
";

const SIGNALS: &str = "\
shorter   shorter, too long, tldr, tl;dr, condense, less words, fewer words, be concise, cut it down, as short as possible
longer    more detail, go deeper, expand on, elaborate, exhaustive, full context
simpler   eli5, simpler, simplify, plain english, dumb it down, explain simply
dashes    em dash, em dashes, emdash, emdashes, em-dash, em-dashes
human     sounds like ai, sounds ai, ai slop, ai native, buzzword, buzzwords, corporate, no bs, fluff
ask       ask me first, ask before, should have asked, didn't ask, didnt ask
act       just do it, stop asking, don't ask, dont ask, go ahead without
pick      which one, just pick, pick one, what do you recommend, what would you do
why       explain why, but why, why tho, why though, what's the reason
minimal   minimal, minimalist, overkill, too much, cleaner, strip it
diagram   mermaid, diagram, visualize, flowchart, draw it
proof     are you sure, did you test, did you check, prove it, double check
exact     be precise, be exact, be specific, more precise, more specific, too vague, vague
funny     be funnier, lighten up, more jokes, be funny, so serious
serious   not funny, stop joking, no jokes, fewer jokes, be serious
metaphor  metaphor, analogy, what is it like, like i'm five
";

const DOC: &str = "\
core     identity opening voice humor opinions stoic judgment business engineering taste admires tools authority examples tests
library  playbook writing frontend diagrams decks companies quotes eng biz books-biz books-comedy books-eng books-other books-self
";

const HELP: &str = "\
t: the t skill's memory for how you like things

  t                    what it learned, and which tools are ready
  t learned            the learned rules, as the agent reads them
  t undo <signal>      remove a rule and never learn it again
  t redo <signal>      let it learn that rule again
  t signals [name]     what it listens for, or one signal in full
  t log [n]            the last n events, newest first (20 without n)
  --json               one JSON document: t, signals, learned, log, find, lint, refine

  t quote              one line to open a chat with
  t link               point every agent on this machine at the t skill
  t lint [file]        check prose against the voice rules (stdin without a file)
  t prompt             every core rule in Human, learned ones included
  t doc                list the rule files
  t doc <name> [word]  print one, or only the lines with a word
  t find <words>       every rule line with all the words, as file:line
  t check [folder]     fail on any rule file that is not .hmn
  --format <view>      hmn, md or english: t doc and t prompt take it

  t note <signal>      count a correction by hand (agents use this)
  t hook               count one prompt: JSON with a \"prompt\" field on stdin

  t refine             answers per section, and where they are stored
  t refine import <f>  check and store the JSON file refine.html saves
  t refine export      the stored answers, as the same JSON
  t refine report      answers by section with the rule file each maps to

  t config             every setting, its value and where it came from
  t config get <key>   one setting
  t config set <k> <v> change one, in config.toml
  t config unset <key> drop one from config.toml

It learns on its own: 3 corrections of one kind in 30 days switch on one rule.
Prompts are never stored, only a time and a signal name.
State: ~/.local/state/t (T_STATE to move it)
";

const LEARNED_FULL: &str = "\
# written by t from usage. do not edit. to drop a rule: t undo <signal>
# style only. these never change what needs his approval.

CONSTRAINTS learned_from_use
  # shorter
  MUST cut the reply to half of what you planned, and stop after the answer
";

/// Every current command, piped, in each scenario: (state, args, stdout, exit code).
fn cases(d: &Path) -> Vec<(&'static str, Vec<String>, String, i32)> {
    let s = |v: &[&str]| v.iter().map(ToString::to_string).collect::<Vec<_>>();
    let home = d.join("home").display().to_string();
    let draft = d.join("draft.txt").display().to_string();
    vec![
        ("empty", s(&[]), STATUS_EMPTY.into(), 0),
        ("full", s(&[]), STATUS_FULL.into(), 0),
        ("empty", s(&["signals"]), SIGNALS.into(), 0),
        ("full", s(&["signals"]), SIGNALS.into(), 0),
        ("empty", s(&["doc"]), DOC.into(), 0),
        ("empty", s(&["--help"]), HELP.into(), 0),
        (
            "empty",
            s(&["--version"]),
            format!("t {}\n", env!("CARGO_PKG_VERSION")),
            0,
        ),
        ("full", s(&["learned"]), LEARNED_FULL.into(), 0),
        ("empty", s(&["nope"]), String::new(), 2),
        (
            "u",
            s(&["undo", "why"]),
            "off: why. `t redo why` lets it learn again\n".into(),
            0,
        ),
        ("u", s(&["redo", "why"]), "listening: why\n".into(), 0),
        ("n", s(&["note", "pick"]), String::new(), 0),
        (
            "empty",
            vec!["lint".into(), draft.clone()],
            format!(
                "{draft}:1: em or en dash. use a period, comma or colon\n\
                 {draft}:1: \"robust\". say what it does, with a number if you have one\n\
                 {draft}:1: contrast: \"not just\". state the second half on its own\n"
            ),
            1,
        ),
        (
            "empty",
            s(&["link"]),
            format!("linked   {home}/.agents/skills/t\nlinked   {home}/.claude/skills/t\n"),
            0,
        ),
        (
            "empty",
            s(&["link"]),
            format!("ok       {home}/.agents/skills/t\nok       {home}/.claude/skills/t\n"),
            0,
        ),
    ]
}

#[test]
fn piped_output_is_todays_bytes() {
    // The switches that change a terminal must not change a pipe.
    let envs: [&[(&str, &str)]; 5] = [
        &[],
        &[("T_ASCII", "1"), ("COLUMNS", "20")],
        &[("TERM", "dumb")],
        &[
            ("NO_COLOR", "1"),
            ("CLICOLOR_FORCE", "1"),
            ("COLORTERM", "truecolor"),
        ],
        &[("CLICOLOR_FORCE", "0"), ("TERM", "xterm-256color")],
    ];
    for (n, vars) in envs.iter().enumerate() {
        let d = sandbox(&format!("bytes{n}"));
        for (state, args, want, code) in cases(&d) {
            let a: Vec<&str> = args.iter().map(String::as_str).collect();
            let r = t(&d, state, &a, vars, b"");
            assert_eq!(r.out, want, "t {} with {vars:?}", args.join(" "));
            assert_eq!(r.code, code, "t {} with {vars:?}", args.join(" "));
            assert!(!r.out.as_bytes().contains(&ESC));
        }
        std::fs::remove_dir_all(&d).unwrap();
    }
}

#[test]
fn errors_stay_on_stderr() {
    let d = sandbox("errors");
    let r = t(&d, "empty", &["nope"], &[("CLICOLOR_FORCE", "1")], b"");
    assert_eq!((r.out.as_str(), r.code), ("", 2));
    assert_eq!(r.err, "t: unknown command \"nope\". Run: t --help\n");
    let r = t(&d, "empty", &["undo", "nope"], &[], b"");
    assert_eq!(
        (r.err.as_str(), r.code),
        ("t: no signal \"nope\". List them: t signals\n", 2)
    );
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn a_terminal_gets_sgr_and_the_same_words() {
    let d = sandbox("text");
    let force: &[(&str, &str)] = &[
        ("CLICOLOR_FORCE", "1"),
        ("COLORTERM", "truecolor"),
        ("COLUMNS", "120"),
    ];
    let r = t(&d, "full", &[], force, b"");
    assert!(r.out.as_bytes().contains(&ESC));
    let plain = strip_sgr(&r.out).expect("SGR only");
    assert_eq!(
        plain,
        "t  1 on · 0 counting · 1 muted · 4 heard\n\n  LEARNED  1\n  \
         ● shorter   MUST cut the reply to half of what you planned, and stop after the answer\n\n  \
         MUTED  1\n  ⊘ human     t redo human lets it learn again\n\n  \
         TOOLS\n  ✓ rex       rex 2.3.0\n  ◷ mill      mill 0.4.2; wait for v1.0.0\n"
    );
    // No theme in this home: rex's working blue, done green, fg_dim.
    assert!(r.out.contains("38;2;110;168;254m●"));
    assert!(r.out.contains("38;2;78;158;110m✓"));
    assert!(r.out.contains("38;2;139;145;161m⊘"));

    let plain = strip_sgr(&t(&d, "empty", &[], force, b"").out).unwrap();
    assert!(plain.starts_with(
        "t  0 on · 0 counting · 0 muted · 0 heard\n\n  ○ nothing learned yet. 3 corrections"
    ));

    // The rest of the current commands: the same words once SGR is gone.
    for (state, args, want, code) in cases(&d) {
        let a: Vec<&str> = args.iter().map(String::as_str).collect();
        if a.is_empty() || a == ["signals"] {
            continue;
        }
        let r = t(&d, state, &a, force, b"");
        assert_eq!(
            strip_sgr(&r.out).as_deref(),
            Some(want.as_str()),
            "t {}",
            args.join(" ")
        );
        assert_eq!(r.code, code);
    }
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn signals_on_a_terminal_mark_on_and_muted() {
    let d = sandbox("signals");
    let r = t(
        &d,
        "full",
        &["signals"],
        &[("CLICOLOR_FORCE", "1"), ("COLUMNS", "200")],
        b"",
    );
    let plain = strip_sgr(&r.out).unwrap();
    let lines: Vec<&str> = plain.lines().collect();
    assert_eq!(lines.len(), 16);
    assert!(lines[0].starts_with("● shorter   shorter, too long"));
    assert!(lines[4].starts_with("⊘ human     sounds like ai"));
    assert!(lines[1].starts_with("  longer    more detail"));
    for (got, want) in lines.iter().zip(SIGNALS.lines()) {
        assert_eq!(got.chars().skip(2).collect::<String>(), want);
    }
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn never_colored_commands_stay_plain() {
    let d = sandbox("plain");
    let force: &[(&str, &str)] = &[("CLICOLOR_FORCE", "1"), ("COLORTERM", "truecolor")];
    for args in [
        &["prompt"][..],
        &["learned"],
        &["doc", "taste"],
        &["doc", "biz", "price"],
        &["--help"],
        &["--version"],
    ] {
        let piped = t(&d, "full", args, &[], b"");
        let term = t(&d, "full", args, force, b"");
        assert_eq!(term.out, piped.out, "t {}", args.join(" "));
        assert!(!piped.out.is_empty());
    }
    let taste = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../skills/t/rules/taste.hmn"
    ))
    .unwrap();
    assert_eq!(t(&d, "full", &["doc", "taste"], &[], b"").out, taste);
    let q = t(&d, "empty", &["quote"], force, b"").out;
    assert!(
        q.starts_with('"')
            && q.ends_with('\n')
            && q.contains("\" - ")
            && !q.as_bytes().contains(&ESC)
    );
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn theme_colors_and_width_on_a_terminal() {
    let d = sandbox("theme");
    let theme = d.join("home/dotfiles/theme");
    std::fs::create_dir_all(theme.join("themes/fixture")).unwrap();
    std::fs::write(theme.join("active"), "fixture\n").unwrap();
    std::fs::write(
        theme.join("themes/fixture/colors.env"),
        "blue=#7A99AC\nok=#74AA50\ngreen=$ok\n",
    )
    .unwrap();
    let r = t(
        &d,
        "full",
        &[],
        &[
            ("CLICOLOR_FORCE", "1"),
            ("COLORTERM", "truecolor"),
            ("COLUMNS", "50"),
        ],
        b"",
    );
    assert!(r.out.contains("38;2;122;153;172m●"));
    assert!(r.out.contains("38;2;116;170;80m✓"));
    // fg_dim is not in this theme: rex's.
    assert!(r.out.contains("38;2;139;145;161m⊘"));
    let plain = strip_sgr(&r.out).unwrap();
    assert!(plain.lines().all(|l| l.chars().count() <= 50), "{plain}");
    assert!(plain.contains("  ● shorter   MUST cut the reply to half of what…\n"));
    // T_ASCII and NO_COLOR: ASCII glyphs, weight only.
    let r = t(
        &d,
        "full",
        &[],
        &[("CLICOLOR_FORCE", "1"), ("T_ASCII", "1")],
        b"",
    );
    let plain = strip_sgr(&r.out).unwrap();
    assert!(
        plain.contains("  o shorter")
            && plain.contains("  - human")
            && plain.contains("  v rex")
            && plain.contains("  w mill")
    );
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn hook_stays_silent() {
    let d = sandbox("hook");
    let huge = format!("{{\"prompt\": \"{}\"}}", "shorter ".repeat(200_000));
    for vars in [
        &[][..],
        &[
            ("CLICOLOR_FORCE", "1"),
            ("COLORTERM", "truecolor"),
            ("T_ASCII", "1"),
        ],
    ] {
        for input in [
            &b"{\"prompt\": \"way shorter please\"}"[..],
            b"not json",
            b"",
            huge.as_bytes(),
        ] {
            let r = t(&d, "h", &["hook"], vars, input);
            assert_eq!(
                (r.out.as_str(), r.err.as_str(), r.code),
                ("", "", 0),
                "{vars:?}"
            );
        }
    }
    // Counted once: the second good prompt is inside the dedupe window.
    let events = std::fs::read_to_string(d.join("h/events.tsv")).unwrap();
    assert_eq!(events.lines().count(), 1);
    assert!(events.ends_with("\thit\tshorter\thook\n"));
    std::fs::remove_dir_all(&d).unwrap();
}

// Phase 2: COUNTING, NEEDS YOU, t signals <name>, t log, the source field.

const DAY: u64 = 86_400;

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// Recent events: shorter on, pick and why counting, human muted.
/// And a folder in the way of one link.
fn counting_sandbox(name: &str) -> PathBuf {
    let d = sandbox(name);
    let n = now();
    let lines = [
        (n - 7 * DAY, "mute\thuman"),
        (n - 6 * DAY, "hit\tpick\tnote"),
        (n - 5 * DAY, "hit\twhy\thook"),
        (n - 4 * DAY, "hit\twhy\tnote"),
        (n - 3 * DAY, "hit\tshorter\thook"),
        (n - 2 * DAY, "hit\tshorter\tnote"),
        (n - DAY, "hit\tshorter\thook"),
    ];
    std::fs::create_dir_all(d.join("c")).unwrap();
    let text: String = lines.iter().map(|(at, l)| format!("{at}\t{l}\n")).collect();
    std::fs::write(d.join("c/events.tsv"), text).unwrap();
    std::fs::create_dir_all(d.join("home/.claude/skills/t")).unwrap();
    d
}

fn term(cols: &str) -> Vec<(&'static str, String)> {
    vec![
        ("CLICOLOR_FORCE", "1".into()),
        ("COLORTERM", "truecolor".into()),
        ("COLUMNS", cols.into()),
    ]
}

fn run(d: &Path, state: &str, args: &[&str], vars: &[(&str, String)]) -> Run {
    let v: Vec<(&str, &str)> = vars.iter().map(|(k, v)| (*k, v.as_str())).collect();
    t(d, state, args, &v, b"")
}

fn esc(code: &str) -> String {
    format!("{}[{code}m", ESC as char)
}

const STATUS_COUNTING: &str = "\
t  1 on · 2 counting · 1 muted · 6 heard

  LEARNED  1
  ● shorter   MUST cut the reply to half of what you planned, and stop after the answer

  COUNTING  2
  ◌ pick      1/3 · two more in 30 days switch it on
  ◌ why       2/3 · one more in 30 days switches it on

  MUTED  1
  ⊘ human     t redo human lets it learn again

  TOOLS
  ✓ rex       rex 2.3.0
  ◷ mill      mill 0.4.2; wait for v1.0.0

  NEEDS YOU
  ⚑ link      ~/.claude/skills/t is something else. Move it, then: t link
";

#[test]
fn bare_t_shows_counting_and_needs_you_on_a_terminal() {
    let d = counting_sandbox("counting");
    let r = run(&d, "c", &[], &term("120"));
    assert_eq!(strip_sgr(&r.out).unwrap(), STATUS_COUNTING);
    // Counting is faint blue; needs-you is bold rex green.
    assert!(r.out.contains(&format!("{}◌", esc("2;38;2;110;168;254"))));
    assert!(r.out.contains(&format!("{}⚑", esc("1;38;2;75;227;127"))));
    for cols in ["80", "50"] {
        let plain = strip_sgr(&run(&d, "c", &[], &term(cols)).out).unwrap();
        let w: usize = cols.parse().unwrap();
        assert!(
            plain.lines().all(|l| l.chars().count() <= w),
            "{cols}\n{plain}"
        );
        assert!(
            plain.contains("  COUNTING  2\n  ◌ pick") && plain.contains("  NEEDS YOU\n  ⚑ link")
        );
    }
    // NO_COLOR beats CLICOLOR_FORCE, so with no TTY it is the pipe's bytes.
    // NO_COLOR on a real terminal is checked in main.rs, where a test can fake the TTY.
    let mut nc = term("120");
    nc.push(("NO_COLOR", "1".into()));
    let r = run(&d, "c", &[], &nc);
    assert_eq!(r.out, run(&d, "c", &[], &[]).out);
    // T_ASCII: the ASCII forms.
    let mut a = term("120");
    a.push(("T_ASCII", "1".into()));
    let plain = strip_sgr(&run(&d, "c", &[], &a).out).unwrap();
    assert!(
        plain.contains("  . why ") && plain.contains("  ! link ") && plain.contains("  - human")
    );
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn bare_t_piped_is_unchanged_with_new_state() {
    let d = counting_sandbox("counting-pipe");
    for vars in [
        vec![],
        vec![("T_ASCII", "1".to_string()), ("COLUMNS", "20".into())],
    ] {
        let r = run(&d, "c", &[], &vars);
        assert_eq!(
            r.out,
            "t  1 on · 1 muted · 6 heard\n\n  \
             ● shorter   MUST cut the reply to half of what you planned, and stop after the answer\n\n  \
             ✓ rex       rex 2.3.0\n  ○ mill      mill 0.4.2; wait for v1.0.0\n"
        );
        assert_eq!(run(&d, "c", &["signals"], &vars).out, SIGNALS);
        assert_eq!(run(&d, "c", &["learned"], &vars).out, LEARNED_FULL);
    }
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn bare_t_fits_in_24_rows() {
    let d = sandbox("rows");
    let n = now() - 20 * DAY;
    let mut text = format!("{n}\tmute\thuman\n");
    for (i, s) in [
        "shorter", "simpler", "dashes", "ask", "pick", "why", "minimal", "diagram", "proof",
        "exact", "funny",
    ]
    .iter()
    .enumerate()
    {
        for k in 0..3 {
            text.push_str(&format!(
                "{}\thit\t{s}\thook\n",
                n + (i as u64) * 600 + k * 150
            ));
        }
    }
    for s in ["longer", "act", "serious", "metaphor"] {
        text.push_str(&format!("{}\thit\t{s}\tnote\n", n + DAY));
    }
    std::fs::create_dir_all(d.join("many")).unwrap();
    std::fs::write(d.join("many/events.tsv"), text).unwrap();
    std::fs::create_dir_all(d.join("home/.claude/skills/t")).unwrap();
    std::fs::create_dir_all(d.join("home/.agents/skills/t")).unwrap();
    for cols in ["120", "80", "50"] {
        let plain = strip_sgr(&run(&d, "many", &[], &term(cols)).out).unwrap();
        assert!(plain.lines().count() <= 24, "{plain}");
        assert!(plain.starts_with("t  11 on · 4 counting · 1 muted · 37 heard\n"));
        assert!(plain.contains("  LEARNED  11\n  ● shorter"), "{plain}");
        assert!(plain.contains("more. t learned lists them"), "{plain}");
        assert!(
            plain.contains("  NEEDS YOU\n  ⚑ link      ~/.agents/skills/t"),
            "{plain}"
        );
        if cols == "120" {
            assert!(
                plain.ends_with(
                    "  ⚑ link      ~/.claude/skills/t is something else. Move it, then: t link\n"
                ),
                "{plain}"
            );
        }
    }
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn signals_name_shows_one_signal_in_full() {
    let d = counting_sandbox("one");
    let piped = run(&d, "c", &["signals", "shorter"], &[]);
    assert_eq!(piped.code, 0);
    assert!(!piped.out.as_bytes().contains(&ESC));
    let lines: Vec<&str> = piped.out.lines().collect();
    assert_eq!(lines.len(), 6, "{}", piped.out);
    assert!(
        lines[0].starts_with("● shorter   on since ") && lines[0].ends_with(" · 3/3 in 30 days")
    );
    assert_eq!(
        lines[1],
        "  rule      MUST cut the reply to half of what you planned, and stop after the answer"
    );
    let hits: Vec<&str> = lines[2]
        .strip_prefix("  hits      ")
        .unwrap()
        .split(" · ")
        .collect();
    assert_eq!(hits.len(), 3);
    assert!(hits[0].ends_with(" hook") && hits[1].ends_with(" note") && hits[2].ends_with(" hook"));
    // Piped: every phrase, no cut.
    assert_eq!(
        lines[3],
        "  hears     shorter, too long, tldr, tl;dr, condense, less words, fewer words, be concise, cut it down, as short as possible"
    );
    assert_eq!(lines[4], "  opposite  longer. it switches this one off");
    assert_eq!(
        lines[5],
        "  stays on  until longer switches on, or t undo shorter"
    );

    // A terminal at 80 and 50 cuts the phrases with +n and never wraps.
    for cols in ["120", "80", "50"] {
        let r = run(&d, "c", &["signals", "shorter"], &term(cols));
        let plain = strip_sgr(&r.out).unwrap();
        let w: usize = cols.parse().unwrap();
        assert!(plain.lines().all(|l| l.chars().count() <= w), "{plain}");
        assert_eq!(plain.lines().count(), 6);
        let hears = plain.lines().nth(3).unwrap();
        assert!(hears.contains(", +"), "{hears}");
    }
    let wide = strip_sgr(&run(&d, "c", &["signals", "shorter"], &term("200")).out).unwrap();
    assert_eq!(wide, piped.out);
    assert!(
        run(&d, "c", &["signals", "shorter"], &term("120"))
            .out
            .contains(&format!("{}●", esc("38;2;110;168;254")))
    );

    let why = run(&d, "c", &["signals", "why"], &[]).out;
    assert!(
        why.starts_with("◌ why       counting · 2/3 in 30 days\n"),
        "{why}"
    );
    let hits = why.lines().find(|l| l.starts_with("  hits")).unwrap();
    assert_eq!(hits.split(" · ").count(), 2, "{hits}");
    assert!(hits.ends_with(" note"), "{hits}");
    assert!(!why.contains("stays on") && !why.contains("opposite"));

    let human = run(&d, "c", &["signals", "human"], &[]).out;
    assert!(
        human.starts_with("⊘ human     muted · t redo human lets it learn again\n"),
        "{human}"
    );
    let longer = run(&d, "c", &["signals", "longer"], &[]).out;
    assert!(
        longer.starts_with("  longer    listening · 0/3 in 30 days\n"),
        "{longer}"
    );
    assert!(
        !longer.contains("  hits")
            && longer.contains("  opposite  shorter. it switches this one off\n")
    );

    // T_ASCII on a terminal.
    let mut v = term("80");
    v.push(("T_ASCII", "1".into()));
    let r = run(&d, "c", &["signals", "why"], &v);
    assert!(
        strip_sgr(&r.out)
            .unwrap()
            .starts_with(". why       counting")
    );

    let r = run(&d, "c", &["signals", "nope"], &[]);
    assert_eq!(
        (r.out.as_str(), r.err.as_str(), r.code),
        ("", "t: no signal \"nope\". List them: t signals\n", 2)
    );
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn log_lists_newest_first_with_the_source() {
    let d = counting_sandbox("log");
    let r = run(&d, "c", &["log"], &[]);
    assert_eq!(r.code, 0);
    let lines: Vec<&str> = r.out.lines().collect();
    assert_eq!(lines.len(), 7);
    let shape = |l: &str, rest: &str| {
        // `Dec 26 14:02  ` then kind, signal, source.
        let b = l.as_bytes();
        l.len() > 14
            && b[3] == b' '
            && b[6] == b' '
            && b[9] == b':'
            && &l[12..14] == "  "
            && &l[14..] == rest
    };
    assert!(shape(lines[0], "hit     shorter   hook"), "{}", lines[0]);
    assert!(shape(lines[1], "hit     shorter   note"), "{}", lines[1]);
    assert!(shape(lines[6], "mute    human"), "{}", lines[6]);
    assert_eq!(run(&d, "c", &["log", "2"], &[]).out.lines().count(), 2);
    assert_eq!(
        run(&d, "c", &["log", "2"], &[]).out,
        lines[..2]
            .iter()
            .map(|l| format!("{l}\n"))
            .collect::<String>()
    );
    assert_eq!(run(&d, "empty", &["log"], &[]).out, "");
    let r = run(&d, "c", &["log", "x"], &[]);
    assert_eq!(
        (r.err.as_str(), r.code),
        ("t: \"x\" is not a count. Try: t log 20\n", 2)
    );
    // Terminal: same words; T_ASCII changes no word.
    for cols in ["120", "80", "50"] {
        let r = run(&d, "c", &["log"], &term(cols));
        assert!(r.out.as_bytes().contains(&ESC));
        assert_eq!(strip_sgr(&r.out).unwrap(), run(&d, "c", &["log"], &[]).out);
    }
    let mut v = term("50");
    v.push(("T_ASCII", "1".into()));
    assert_eq!(
        strip_sgr(&run(&d, "c", &["log"], &v).out).unwrap(),
        run(&d, "c", &["log"], &[]).out
    );
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn note_records_its_source() {
    let d = sandbox("source");
    assert_eq!(t(&d, "s", &["note", "pick"], &[], b"").code, 0);
    let events = std::fs::read_to_string(d.join("s/events.tsv")).unwrap();
    assert!(events.ends_with("\thit\tpick\tnote\n"), "{events}");
    t(&d, "s", &["undo", "pick"], &[], b"");
    let events = std::fs::read_to_string(d.join("s/events.tsv")).unwrap();
    assert!(events.ends_with("\tmute\tpick\n"), "{events}");
    std::fs::remove_dir_all(&d).unwrap();
}
