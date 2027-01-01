//! Phase 8, end to end: `t check`, the md and english views, `t config`.
//! A test has no TTY, so a terminal is forced with CLICOLOR_FORCE.
#![cfg(unix)]

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const ESC: u8 = 27;
const KEYWORDS: [&str; 12] = [
    "CONSTRAINTS",
    "FLOW",
    "TEST",
    "AGENT",
    "IMPORT",
    "MUST",
    "SHOULD",
    "MAY",
    "NEVER",
    "AVOID",
    "INPUT",
    "EXPECT",
];

struct Run {
    out: String,
    err: String,
    code: i32,
}

/// A clean home with fake rex and mill on PATH, and one state with a rule on.
fn sandbox(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("t-formats-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    for sub in ["bin", "home", "full"] {
        std::fs::create_dir_all(d.join(sub)).unwrap();
    }
    for (tool, version) in [("rex", "rex 2.3.0"), ("mill", "mill 0.4.2")] {
        let p = d.join("bin").join(tool);
        std::fs::write(&p, format!("#!/bin/sh\necho \"{version}\"\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    std::fs::write(
        d.join("full/events.tsv"),
        "100\thit\tshorter\n1000\thit\tshorter\n2000\thit\tshorter\n3000\tmute\thuman\n",
    )
    .unwrap();
    d
}

fn t(d: &Path, args: &[&str], vars: &[(&str, &str)]) -> Run {
    t_in(d, args, vars, b"")
}

fn t_in(d: &Path, args: &[&str], vars: &[(&str, &str)], stdin: &[u8]) -> Run {
    let mut child = Command::new(env!("CARGO_BIN_EXE_t"))
        .args(args)
        .env_clear()
        .env("HOME", d.join("home"))
        .env("PATH", format!("{}:/usr/bin:/bin", d.join("bin").display()))
        .env("T_STATE", d.join("full"))
        .envs(vars.iter().copied())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let _ = child.stdin.take().unwrap().write_all(stdin);
    let o = child.wait_with_output().unwrap();
    Run {
        out: String::from_utf8(o.stdout).unwrap(),
        err: String::from_utf8(o.stderr).unwrap(),
        code: o.status.code().unwrap(),
    }
}

fn conf(d: &Path) -> PathBuf {
    d.join("home/.config/t")
}

fn write_conf(d: &Path, file: &str, text: &str) {
    std::fs::create_dir_all(conf(d)).unwrap();
    std::fs::write(conf(d).join(file), text).unwrap();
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

fn term(cols: &str) -> Vec<(&str, &str)> {
    vec![
        ("CLICOLOR_FORCE", "1"),
        ("COLORTERM", "truecolor"),
        ("COLUMNS", cols),
    ]
}

/// A terminal shows the piped words, cut to the width, SGR only.
fn assert_text_modes(d: &Path, args: &[&str]) {
    let piped = t(d, args, &[]);
    for cols in ["120", "80", "50"] {
        let w: usize = cols.parse().unwrap();
        let r = t(d, args, &term(cols));
        assert_eq!(r.code, piped.code, "t {}", args.join(" "));
        let plain = strip_sgr(&r.out).expect("SGR only");
        assert!(
            plain.lines().all(|l| l.chars().count() <= w),
            "{cols}: {plain}"
        );
        for (got, want) in plain.lines().zip(piped.out.lines()) {
            let kept = got.trim_end_matches('…');
            assert!(want.starts_with(kept), "{cols}: {got:?} vs {want:?}");
        }
        assert_eq!(plain.lines().count(), piped.out.lines().count());
        let nc = t(
            d,
            args,
            &[
                ("CLICOLOR_FORCE", "1"),
                ("NO_COLOR", "1"),
                ("COLUMNS", cols),
            ],
        );
        // NO_COLOR beats CLICOLOR_FORCE: without a TTY that is the piped bytes.
        assert_eq!(nc.out, piped.out, "NO_COLOR at {cols}");
    }
}

fn hmn(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/../skills/t/{name}.hmn",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

fn leftover(text: &str) -> Option<&str> {
    text.lines().find(|l| {
        l.split_whitespace()
            .next()
            .is_some_and(|w| KEYWORDS.contains(&w))
    })
}

// ---- t check ----

#[test]
fn check_passes_on_the_skill() {
    let d = sandbox("check-ok");
    let r = t(&d, &["check"], &[]);
    assert_eq!((r.err.as_str(), r.code), ("", 0));
    assert!(
        r.out.starts_with("✓ ") && r.out.ends_with(" rule files are .hmn\n"),
        "{}",
        r.out
    );
    let ascii = t(&d, &["check"], &[("CLICOLOR_FORCE", "1"), ("T_ASCII", "1")]);
    assert!(strip_sgr(&ascii.out).unwrap().starts_with("v "));
    std::fs::remove_dir_all(&d).unwrap();
}

fn stray_skill(d: &Path) -> PathBuf {
    let s = d.join("skill");
    for sub in ["rules", "library", "starter"] {
        std::fs::create_dir_all(s.join(sub)).unwrap();
    }
    for f in [
        "SKILL.md",
        "README.md",
        "refine.html",
        "main.hmn",
        "rules/voice.hmn",
        "library/quotes.hmn",
        "starter/base.css",
        "starter/keys.ts",
        "starter/notes.md",
        ".DS_Store",
        "rules/voice.md",
        "rules/README.md",
        "library/books.txt",
    ] {
        std::fs::write(s.join(f), "x\n").unwrap();
    }
    s
}

#[test]
fn a_stray_rule_file_fails_check() {
    let d = sandbox("check-stray");
    let s = stray_skill(&d);
    let dir = s.to_str().unwrap();
    let r = t(&d, &["check", dir], &[]);
    assert_eq!(
        r.out,
        "✗ library/books.txt  not .hmn. Move the rule into a .hmn file\n\
         ✗ rules/README.md  not .hmn. Move the rule into a .hmn file\n\
         ✗ rules/voice.md  not .hmn. Move the rule into a .hmn file\n"
    );
    assert_eq!((r.err.as_str(), r.code), ("t: 3 files are not .hmn\n", 1));
    assert_text_modes(&d, &["check", dir]);
    let a = t(
        &d,
        &["check", dir],
        &[("CLICOLOR_FORCE", "1"), ("T_ASCII", "1")],
    );
    assert!(
        strip_sgr(&a.out)
            .unwrap()
            .starts_with("x library/books.txt  not .hmn")
    );
    // Weight carries the state too: failed is bold.
    assert!(a.out.contains(&format!("{}[1;", ESC as char)));

    std::fs::remove_file(s.join("rules/README.md")).unwrap();
    std::fs::remove_file(s.join("library/books.txt")).unwrap();
    let r = t(&d, &["check", dir], &[]);
    assert_eq!(
        (r.out.as_str(), r.err.as_str(), r.code),
        (
            "✗ rules/voice.md  not .hmn. Move the rule into a .hmn file\n",
            "t: 1 file is not .hmn\n",
            1
        )
    );
    std::fs::remove_file(s.join("rules/voice.md")).unwrap();
    let r = t(&d, &["check", dir], &[]);
    assert_eq!((r.out.as_str(), r.code), ("✓ 3 rule files are .hmn\n", 0));

    let r = t(&d, &["check", "/nope/t-skill"], &[]);
    assert_eq!(r.code, 1);
    assert!(r.err.starts_with("t: /nope/t-skill: "), "{}", r.err);
    std::fs::remove_dir_all(&d).unwrap();
}

// ---- views ----

#[test]
fn views_render_doc_and_prompt() {
    let d = sandbox("views");
    let voice = hmn("rules/voice");
    assert_eq!(t(&d, &["doc", "voice", "--format", "hmn"], &[]).out, voice);
    assert_eq!(t(&d, &["doc", "voice"], &[]).out, voice);
    for view in ["md", "english"] {
        for args in [
            &["doc", "voice", "--format", view][..],
            &["--format", view, "doc", "judgment"],
            &["doc", "quotes", "--format", view],
            &["prompt", "--format", view],
        ] {
            let r = t(&d, args, &[]);
            assert_eq!((r.err.as_str(), r.code), ("", 0), "{args:?}");
            assert!(
                leftover(&r.out).is_none(),
                "{args:?}: {:?}",
                leftover(&r.out)
            );
            // Never colored: agents read these.
            assert_eq!(t(&d, args, &term("80")).out, r.out, "{args:?}");
        }
    }
    let md = t(&d, &["doc", "judgment", "--format", "md"], &[]).out;
    assert!(
        md.contains("\n## think\n1. write the goal in one line\n"),
        "{md}"
    );
    assert!(md.contains("- **MUST** "));
    let en = t(&d, &["doc", "judgment", "--format", "english"], &[]).out;
    assert!(
        en.contains("\nThink\n1. Write the goal in one line.\n"),
        "{en}"
    );
    assert!(en.contains("\nAlways "));
    // The prompt keeps the learned rules, in the same view.
    let p = t(&d, &["prompt", "--format", "english"], &[]).out;
    assert!(p.ends_with(
        "Learned from use\nshorter\nAlways cut the reply to half of what you planned, and stop after the answer.\n"
    ));
    // A search reads the view.
    let r = t(&d, &["doc", "biz", "price", "--format", "english"], &[]);
    assert_eq!(r.code, 0);
    assert!(r.out.lines().all(|l| l.to_lowercase().contains("price")));
    assert!(leftover(&r.out).is_none());
    assert!(r.out.lines().any(|l| l.starts_with("Always ")), "{}", r.out);
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn view_errors() {
    let d = sandbox("view-errors");
    for (args, err, code) in [
        (
            &["doc", "voice", "--format", "xml"][..],
            "t: --format is hmn, md or english\n",
            2,
        ),
        (
            &["doc", "voice", "--format"],
            "t: --format is hmn, md or english\n",
            2,
        ),
        (
            &["quote", "--format", "md"],
            "t: t quote has no --format. Run: t --help\n",
            2,
        ),
        (
            &["doc", "nope", "--format", "md"],
            "t: no file \"nope\". List them: t doc\n",
            2,
        ),
        (
            &["doc", "biz", "zzzz", "--format", "md"],
            "t: no \"zzzz\" in biz. Read it all: t doc biz\n",
            1,
        ),
    ] {
        let r = t(&d, args, &[]);
        assert_eq!(
            (r.out.as_str(), r.err.as_str(), r.code),
            ("", err, code),
            "{args:?}"
        );
    }
    std::fs::remove_dir_all(&d).unwrap();
}

// ---- t config ----

const DEFAULTS: &str = "\
format          hmn      default
ascii           off      default
";

#[test]
fn config_set_get_unset() {
    let d = sandbox("config");
    let r = t(&d, &["config"], &[]);
    assert_eq!((r.out.as_str(), r.err.as_str(), r.code), (DEFAULTS, "", 0));
    assert!(!conf(&d).exists(), "listing writes nothing");

    let r = t(&d, &["config", "set", "format.voice", "md"], &[]);
    assert_eq!(
        (r.out.as_str(), r.code),
        ("format.voice    md       config.toml\n", 0)
    );
    let toml = conf(&d).join("config.toml");
    assert_eq!(
        std::fs::read_to_string(&toml).unwrap(),
        "\"format.voice\" = \"md\"\n"
    );
    assert_eq!(
        t(&d, &["config", "get", "format.voice"], &[]).out,
        "md       config.toml\n"
    );
    assert_eq!(
        t(&d, &["config"], &[]).out,
        "format          hmn      default\nformat.voice    md       config.toml\nascii           off      default\n"
    );
    // The setting drives the view; the flag wins for one run.
    let md = t(&d, &["doc", "voice", "--format", "md"], &[]).out;
    assert_eq!(t(&d, &["doc", "voice"], &[]).out, md);
    assert_eq!(
        t(&d, &["doc", "voice", "--format", "hmn"], &[]).out,
        hmn("rules/voice")
    );
    assert_eq!(t(&d, &["doc", "taste"], &[]).out, hmn("rules/taste"));
    let plain_prompt = t(&d, &["prompt", "--format", "hmn"], &[]).out;
    assert_eq!(t(&d, &["prompt"], &[]).out, plain_prompt);

    let r = t(&d, &["config", "set", "format", "english"], &[]);
    assert_eq!(r.out, "format          english  config.toml\n");
    assert_eq!(
        t(&d, &["doc", "taste"], &[]).out,
        t(&d, &["doc", "taste", "--format", "english"], &[]).out
    );
    assert_eq!(
        t(&d, &["prompt"], &[]).out,
        t(&d, &["prompt", "--format", "english"], &[]).out
    );
    assert_eq!(
        t(&d, &["doc", "voice"], &[]).out,
        md,
        "the file's own setting wins"
    );

    let r = t(&d, &["config", "unset", "format.voice"], &[]);
    assert_eq!(
        (r.out.as_str(), r.code),
        ("format.voice    english  config.toml\n", 0)
    );
    assert_eq!(
        std::fs::read_to_string(&toml).unwrap(),
        "format = \"english\"\n"
    );
    t(&d, &["config", "set", "ascii", "on"], &[]);
    assert_eq!(
        std::fs::read_to_string(&toml).unwrap(),
        "ascii = \"on\"\nformat = \"english\"\n"
    );
    t(&d, &["config", "unset", "format"], &[]);
    t(&d, &["config", "unset", "ascii"], &[]);
    assert_eq!(t(&d, &["config"], &[]).out, DEFAULTS);

    for (args, err) in [
        (
            &["config", "set", "nope", "x"][..],
            "t: no setting \"nope\". List them: t config\n",
        ),
        (
            &["config", "set", "format.nope", "md"],
            "t: no setting \"format.nope\". List them: t config\n",
        ),
        (
            &["config", "get", "nope"],
            "t: no setting \"nope\". List them: t config\n",
        ),
        (
            &["config", "unset", "nope"],
            "t: no setting \"nope\". List them: t config\n",
        ),
        (
            &["config", "set", "format", "xml"],
            "t: format is hmn, md or english\n",
        ),
        (
            &["config", "set", "format.voice", "pdf"],
            "t: format.voice is hmn, md or english\n",
        ),
        (
            &["config", "set", "ascii", "maybe"],
            "t: ascii is on or off\n",
        ),
        (
            &["config", "set", "format"],
            "t: unknown command \"config set format\". Run: t --help\n",
        ),
    ] {
        let r = t(&d, args, &[]);
        assert_eq!(
            (r.out.as_str(), r.err.as_str(), r.code),
            ("", err, 2),
            "{args:?}"
        );
    }
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn precedence_is_flag_env_lua_toml_default() {
    let d = sandbox("precedence");
    let get = |k: &str, vars: &[(&str, &str)]| t(&d, &["config", "get", k], vars).out;
    assert_eq!(get("ascii", &[]), "off      default\n");
    assert_eq!(get("format.biz", &[]), "hmn      default\n");
    write_conf(&d, "config.toml", "ascii = \"on\"\nformat = \"md\"\n");
    assert_eq!(get("ascii", &[]), "on       config.toml\n");
    assert_eq!(get("format.biz", &[]), "md       config.toml\n");
    write_conf(
        &d,
        "config.lua",
        "return {\n  ascii = false,\n  format = function(file, cmd)\n    if file == \"biz\" and cmd == \"doc\" then return \"english\" end\n  end,\n}\n",
    );
    assert_eq!(get("ascii", &[]), "off      config.lua\n");
    assert_eq!(get("format.biz", &[]), "english  config.lua\n");
    // The function says nothing for voice: config.toml answers.
    assert_eq!(get("format.voice", &[]), "md       config.toml\n");
    assert_eq!(get("format", &[]), "function config.lua\n");
    assert_eq!(get("ascii", &[("T_ASCII", "1")]), "on       T_ASCII\n");
    assert_eq!(
        t(&d, &["doc", "biz"], &[]).out,
        t(&d, &["doc", "biz", "--format", "english"], &[]).out
    );
    assert_eq!(
        t(&d, &["doc", "biz", "--format", "hmn"], &[]).out,
        hmn("library/principles_business")
    );
    assert_eq!(
        t(&d, &["prompt"], &[]).out,
        t(&d, &["prompt", "--format", "md"], &[]).out,
        "the function returns nothing for the prompt"
    );
    let r = t(&d, &["config"], &[]);
    assert_eq!(
        r.out,
        "format          function config.lua\nascii           off      config.lua\n"
    );
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn set_says_when_something_else_wins() {
    let d = sandbox("override");
    write_conf(
        &d,
        "config.lua",
        "return { [\"format.biz\"] = \"english\" }\n",
    );
    let r = t(&d, &["config", "set", "format.biz", "md"], &[]);
    assert_eq!(
        (r.out.as_str(), r.code),
        (
            "format.biz      md       config.toml  config.lua sets this\n",
            0
        )
    );
    let r = t(&d, &["config", "set", "format.biz", "md"], &term("120"));
    // Yellow: rex's warn fallback, #F5B94A.
    assert!(
        r.out.contains("38;2;245;185;74mconfig.lua sets this"),
        "{:?}",
        r.out
    );
    let r = t(&d, &["config", "set", "ascii", "on"], &[("T_ASCII", "0")]);
    assert_eq!(
        r.out,
        "ascii           on       config.toml  T_ASCII sets this\n"
    );
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn config_on_a_terminal() {
    let d = sandbox("config-text");
    assert_text_modes(&d, &["config"]);
    t(
        &d,
        &["config", "set", "format.books-comedy", "english"],
        &[],
    );
    write_conf(
        &d,
        "config.lua",
        "return { [\"format.books-comedy\"] = \"md\" }\n",
    );
    assert_text_modes(&d, &["config"]);
    assert_text_modes(&d, &["config", "get", "format.books-comedy"]);
    assert_text_modes(&d, &["config", "set", "format.books-comedy", "hmn"]);
    // The source column is dim: rex's fg_dim fallback.
    let r = t(&d, &["config"], &term("120"));
    assert!(r.out.contains("38;2;139;145;161mdefault"), "{:?}", r.out);
    // No glyphs here: T_ASCII shows only as the ascii setting's source.
    let a = t(
        &d,
        &["config"],
        &[("CLICOLOR_FORCE", "1"), ("T_ASCII", "1")],
    );
    assert_eq!(
        strip_sgr(&a.out).unwrap(),
        t(&d, &["config"], &[("T_ASCII", "1")]).out
    );
    assert!(a.out.contains("on       "), "{:?}", a.out);
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn ascii_setting_reaches_only_a_terminal() {
    let d = sandbox("ascii");
    let piped = t(&d, &[], &[]).out;
    write_conf(&d, "config.toml", "ascii = \"on\"\n");
    assert_eq!(t(&d, &[], &[]).out, piped);
    let text = strip_sgr(&t(&d, &[], &[("CLICOLOR_FORCE", "1")]).out).unwrap();
    assert!(
        text.contains("  o shorter") && text.contains("  - human"),
        "{text}"
    );
    // The env var wins over the file.
    let text = strip_sgr(&t(&d, &[], &[("CLICOLOR_FORCE", "1"), ("T_ASCII", "0")]).out).unwrap();
    assert!(text.contains("  ● shorter"), "{text}");
    std::fs::remove_dir_all(&d).unwrap();
}

/// Settings that are not views never change a pipe: today's bytes, command by command.
#[test]
fn settings_leave_piped_commands_alone() {
    let d = sandbox("pipe");
    std::fs::write(d.join("draft.txt"), "A robust tool.\n").unwrap();
    let draft = d.join("draft.txt").display().to_string();
    let cmds: Vec<Vec<&str>> = vec![
        vec![],
        vec!["signals"],
        vec!["doc"],
        vec!["doc", "taste"],
        vec!["doc", "biz", "price"],
        vec!["learned"],
        vec!["prompt"],
        vec!["quote"],
        vec!["--help"],
        vec!["--version"],
        vec!["lint", &draft],
        vec!["nope"],
    ];
    let before: Vec<(String, String, i32)> = cmds
        .iter()
        .map(|a| {
            let r = t(&d, a, &[]);
            (r.out, r.err, r.code)
        })
        .collect();
    write_conf(&d, "config.toml", "ascii = \"on\"\n");
    write_conf(&d, "config.lua", "return { ascii = true }\n");
    for (a, (out, err, code)) in cmds.iter().zip(before) {
        let r = t(&d, a, &[]);
        if a == &["quote"] {
            assert!(r.out.starts_with('"'));
            continue;
        }
        assert_eq!(
            (r.out, r.err, r.code),
            (out, err, code),
            "t {}",
            a.join(" ")
        );
    }
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn a_broken_config_lua_warns_once_and_defaults_hold() {
    let d = sandbox("broken");
    let prompt = t(&d, &["prompt"], &[]).out;
    let voice = hmn("rules/voice");
    for lua in [
        "return {",
        "error('boom')",
        "return 5",
        "return { colour = 'red' }",
        "return { format = 'xml' }",
        "return { [\"format.nope\"] = 'md' }",
        "return { format = io.open('/etc/hosts') and 'md' }",
        "return { format = os.getenv('HOME') and 'md' }",
        "return { format = require('io') and 'md' }",
        "return { format = load('return \"md\"')() }",
        "return { format = dofile('/etc/hosts') }",
        "print('hi') return {}",
        "while true do end",
        "local s = string.rep('x', 1 << 30) return {}",
    ] {
        write_conf(&d, "config.lua", lua);
        let start = Instant::now();
        for (args, want) in [
            (&["prompt"][..], prompt.as_str()),
            (&["doc", "voice"], voice.as_str()),
        ] {
            for vars in [&[][..], &[("CLICOLOR_FORCE", "1")]] {
                let r = t(&d, args, vars);
                assert_eq!((r.out.as_str(), r.code), (want, 0), "{lua} {args:?}");
                let plain = strip_sgr(&r.err).unwrap();
                assert_eq!(plain.lines().count(), 1, "{lua}: {:?}", r.err);
                assert!(
                    plain.starts_with("t: ") && plain.contains("config.lua"),
                    "{plain}"
                );
            }
        }
        let r = t(&d, &["config"], &[]);
        assert_eq!((r.out.as_str(), r.code), (DEFAULTS, 0), "{lua}");
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "{lua} ran too long"
        );
    }
    // A function that answers nonsense is skipped too, with one warning.
    write_conf(
        &d,
        "config.lua",
        "return { format = function() return 'xml' end }",
    );
    let r = t(&d, &["doc", "voice"], &[]);
    assert_eq!((r.out.as_str(), r.err.lines().count()), (voice.as_str(), 1));
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn the_hook_never_reads_config() {
    let d = sandbox("hook");
    write_conf(&d, "config.lua", "return {");
    write_conf(&d, "config.toml", "ascii = \"on\"\nformat = \"md\"\n");
    let r = t_in(
        &d,
        &["hook"],
        &[("CLICOLOR_FORCE", "1")],
        b"{\"prompt\": \"way shorter\"}",
    );
    assert_eq!((r.out.as_str(), r.err.as_str(), r.code), ("", "", 0));
    // The same config warns anywhere else.
    assert_eq!(t(&d, &["config"], &[]).err.lines().count(), 1);
    std::fs::remove_dir_all(&d).unwrap();
}
