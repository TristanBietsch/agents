//! Attacks on the built binary: broken state, hostile files, odd terminals, big input.
#![cfg(unix)]

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// Built from a number: escape literals live in out.rs only.
const ESC: char = 27u8 as char;

struct Run {
    out: String,
    err: String,
    code: i32,
}

fn sandbox(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("t-harden-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("home")).unwrap();
    std::fs::create_dir_all(d.join("state")).unwrap();
    d
}

fn t_in(d: &Path, args: &[&str], vars: &[(&str, &str)], stdin: &[u8]) -> Run {
    let mut c = Command::new(env!("CARGO_BIN_EXE_t"))
        .args(args)
        .env_clear()
        .env("HOME", d.join("home"))
        .env("PATH", "/usr/bin:/bin")
        .env("T_STATE", d.join("state"))
        .envs(vars.iter().copied())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut pipe = c.stdin.take().unwrap();
    let input = stdin.to_vec();
    // A writer thread: t may stop reading early, and that must not hang the test.
    let w = std::thread::spawn(move || {
        let _ = pipe.write_all(&input);
    });
    let o = c.wait_with_output().unwrap();
    let _ = w.join();
    Run {
        out: String::from_utf8_lossy(&o.stdout).into_owned(),
        err: String::from_utf8_lossy(&o.stderr).into_owned(),
        code: o.status.code().unwrap_or(-1),
    }
}

fn t(d: &Path, args: &[&str]) -> Run {
    t_in(d, args, &[], b"")
}

fn events(d: &Path, bytes: &[u8]) {
    std::fs::write(d.join("state/events.tsv"), bytes).unwrap();
}

/// A corrupt events.tsv (binary junk, a cut write) loses only its bad lines.
#[test]
fn binary_junk_in_events_costs_only_those_lines() {
    let d = sandbox("junk");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let mut raw = format!("{}\thit\tshorter\tnote\n", now - 7200).into_bytes();
    raw.extend_from_slice(&[0xff, 0xfe, 0x00, 0x1b, b'\t', 0x80, b'\n']);
    raw.extend_from_slice(
        format!("{}\thit\tshorter\thook\n{now}\thit\tsho", now - 3600).as_bytes(),
    );
    events(&d, &raw);
    let r = t(&d, &[]);
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(
        r.out.starts_with("t  0 on · 0 muted · 2 heard\n"),
        "{}",
        r.out
    );
    let r = t(&d, &["log"]);
    assert_eq!(r.code, 0, "{}", r.err);
    assert_eq!(r.out.lines().count(), 2, "{}", r.out);
    assert!(!r.out.contains(ESC));
    let r = t(&d, &["note", "shorter"]);
    assert_eq!((r.code, r.out.as_str()), (0, "on: shorter\n"), "{}", r.err);
    let r = t(&d, &["learned"]);
    assert!(r.out.contains("# shorter"), "{}", r.out);
    std::fs::remove_dir_all(&d).unwrap();
}

/// Plan: `t: <path>: permission denied. Set T_STATE to a folder you own`, exit 1.
#[test]
fn an_unwritable_state_folder_says_what_to_do() {
    let d = sandbox("locked");
    let state = d.join("state");
    std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o555)).unwrap();
    let shown = state.display().to_string();
    for args in [&["note", "why"][..], &["undo", "why"], &["redo", "why"]] {
        let r = t(&d, args);
        assert_eq!(r.code, 1, "{args:?}");
        assert_eq!(r.out, "", "{args:?}");
        assert_eq!(
            r.err,
            format!("t: {shown}: permission denied. Set T_STATE to a folder you own\n"),
            "{args:?}"
        );
    }
    // Reading still works, and the hook stays silent.
    assert_eq!(t(&d, &[]).code, 0);
    assert_eq!(t(&d, &["log"]).code, 0);
    let r = t_in(&d, &["hook"], &[], br#"{"prompt":"way shorter"}"#);
    assert_eq!((r.code, r.out.as_str(), r.err.as_str()), (0, "", ""));
    let r = t(&d, &["note", "why", "--json"]);
    assert_eq!(r.code, 2, "note has no --json, and nothing is written");
    std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::remove_dir_all(&d).unwrap();
}

/// T_STATE on a file, not a folder: same message shape, exit 1.
#[test]
fn a_state_path_under_a_file_fails_cleanly() {
    let d = sandbox("file");
    let f = d.join("plain");
    std::fs::write(&f, "x").unwrap();
    let state = f.join("state");
    let state_s = state.display().to_string();
    let r = t_in(&d, &["note", "why"], &[("T_STATE", &state_s)], b"");
    assert_eq!(r.code, 1);
    assert!(r.err.starts_with(&format!("t: {state_s}: ")), "{}", r.err);
    assert!(
        r.err.ends_with(". Set T_STATE to a folder you own\n"),
        "{}",
        r.err
    );
    let r = t_in(
        &d,
        &["hook"],
        &[("T_STATE", &state_s)],
        br#"{"prompt":"shorter"}"#,
    );
    assert_eq!((r.code, r.out.as_str(), r.err.as_str()), (0, "", ""));
    std::fs::remove_dir_all(&d).unwrap();
}

/// The hook: silent and exit 0 on anything, never more than 1 MiB read, and fast.
#[test]
fn the_hook_takes_any_input_quietly() {
    let d = sandbox("hook");
    let big = format!("{{\"prompt\":\"shorter {}\"}}", "x".repeat(3 << 20));
    let binary: Vec<u8> = (0..70_000u32).map(|i| (i * 7919 % 251) as u8).collect();
    let deep = "[".repeat(200_000);
    for input in [
        big.as_bytes(),
        &binary,
        deep.as_bytes(),
        b"",
        b"{\"prompt\": 12}",
        b"{\"prompt\": null}",
        b"{\"prompt\": \"\\u0000shorter\"}",
    ] {
        let r = t_in(&d, &["hook"], &[], input);
        assert_eq!((r.code, r.out.as_str(), r.err.as_str()), (0, "", ""));
    }
    let r = t(&d, &["log"]);
    assert_eq!(
        r.out.lines().count(),
        1,
        "only the NUL prompt was heard: {}",
        r.out
    );
    std::fs::remove_dir_all(&d).unwrap();
}

/// Plan acceptance 2: under 20 ms. Median of 15 runs, spawn included.
#[test]
fn the_hook_runs_under_20_ms() {
    let d = sandbox("speed");
    let mut times: Vec<Duration> = (0..15)
        .map(|i| {
            let p = format!("{{\"prompt\":\"why tho {i}\"}}");
            let start = Instant::now();
            assert_eq!(t_in(&d, &["hook"], &[], p.as_bytes()).code, 0);
            start.elapsed()
        })
        .collect();
    times.sort();
    assert!(
        times[7] < Duration::from_millis(20),
        "median {:?}",
        times[7]
    );
    std::fs::remove_dir_all(&d).unwrap();
}

/// Binary and huge input to lint: an error that says what to do, or findings. No panic.
#[test]
fn lint_takes_binary_and_huge_input() {
    let d = sandbox("lint");
    let bin = d.join("bin.dat");
    std::fs::write(&bin, [0xff, 0xfe, 0x00, 0x41]).unwrap();
    let bin_s = bin.display().to_string();
    let r = t(&d, &["lint", &bin_s]);
    assert_eq!(r.code, 1);
    assert_eq!(
        r.err,
        format!("t: {bin_s}: not UTF-8 text. Lint a text file\n")
    );
    let r = t_in(&d, &["lint"], &[], &[0xc3, 0x28]);
    assert_eq!(
        (r.code, r.err.as_str()),
        (1, "t: stdin: not UTF-8 text. Lint a text file\n")
    );
    let r = t(&d, &["lint", &bin_s, "--json"]);
    assert_eq!(r.out, "");
    assert!(r.err.contains("not UTF-8 text"), "{}", r.err);

    let huge = "It works fine. ".repeat(400_000);
    let start = Instant::now();
    let r = t_in(&d, &["lint"], &[], huge.as_bytes());
    assert!(r.code == 0 || r.code == 1, "{}", r.err);
    assert!(start.elapsed() < Duration::from_secs(20));
    std::fs::remove_dir_all(&d).unwrap();
}

/// Imported files that are binary, huge, deep or hostile: exit 1 with a `t:` line, no escape.
#[test]
fn hostile_import_files_fail_cleanly() {
    let d = sandbox("import");
    let esc = ESC.to_string();
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("bin", vec![0xff, 0x00, 0x1b, 0x5b]),
        ("huge", vec![b' '; 300 * 1024]),
        ("deep", "[".repeat(100_000).into_bytes()),
        ("empty", Vec::new()),
        (
            "escape",
            format!(
                "{{\"created\":\"2026-12-29T10:00:00Z\",\"answers\":[{{\"id\":1,\"question\":\"q\",\"kind\":\"{esc}[2J\",\"answer\":\"yes\"}}]}}"
            )
            .into_bytes(),
        ),
        (
            "answer",
            // The JSON escape for ESC, built so no escape literal sits in this file.
            format!(
                r#"{{"created":"2026-12-29T10:00:00Z","answers":[{{"id":1,"question":"q","kind":"yes/no","answer":"\u{:04x}[31mmaybe"}}]}}"#,
                27
            )
            .into_bytes(),
        ),
    ];
    for (name, bytes) in cases {
        let p = d.join(name);
        std::fs::write(&p, bytes).unwrap();
        let r = t(&d, &["refine", "import", &p.display().to_string()]);
        assert_eq!(r.code, 1, "{name}: {}", r.err);
        assert!(r.err.starts_with("t: "), "{name}: {}", r.err);
        assert!(!r.err.contains(ESC) && r.out.is_empty(), "{name}");
    }
    // Nothing was stored by any of them.
    assert!(!d.join("state/refine/answers.json").exists());
    std::fs::remove_dir_all(&d).unwrap();
}

fn conf(d: &Path, name: &str, bytes: &[u8]) {
    std::fs::create_dir_all(d.join("home/.config/t")).unwrap();
    std::fs::write(d.join("home/.config/t").join(name), bytes).unwrap();
}

/// The Lua sandbox, from outside: no io, os, require, load, package or debug.
#[test]
fn config_lua_sees_no_way_out() {
    let d = sandbox("lua");
    conf(
        &d,
        "config.lua",
        b"local out = io or os or require or load or loadfile or dofile or package or debug\n\
          return { format = out and 'md' or 'english' }\n",
    );
    let r = t(&d, &["config", "get", "format"]);
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(r.out.starts_with("english "), "{}", r.out);
    assert_eq!(r.err, "");
    std::fs::remove_dir_all(&d).unwrap();
}

/// A config.lua error can't send escape codes to the terminal through t's warning.
#[test]
fn a_lua_error_message_loses_its_control_characters() {
    let d = sandbox("luaesc");
    let src = format!("error('{}[2J{}]0;owned{}boom')\n", "\\27", "\\27", "\\7");
    conf(&d, "config.lua", src.as_bytes());
    let r = t(&d, &["config"]);
    assert_eq!(r.code, 0);
    assert!(r.err.contains("boom"), "{}", r.err);
    assert!(
        !r.err.chars().any(|c| c.is_control() && c != '\n'),
        "{:?}",
        r.err
    );
    let src = "return { format = function() return '\\27[2J' end }\n";
    conf(&d, "config.lua", src.as_bytes());
    let r = t(&d, &["doc", "voice"]);
    assert_eq!(r.code, 0);
    assert!(
        !r.err.chars().any(|c| c.is_control() && c != '\n'),
        "{:?}",
        r.err
    );
    std::fs::remove_dir_all(&d).unwrap();
}

/// Binary settings files: config.toml is skipped quietly, config.lua with one warning.
#[test]
fn binary_settings_fall_back_to_the_defaults() {
    let d = sandbox("binconf");
    conf(&d, "config.toml", &[0xff, 0x00, b'=', 0x1b]);
    let r = t(&d, &["config"]);
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(
        r.out.starts_with("format          hmn      default\n"),
        "{}",
        r.out
    );
    conf(&d, "config.lua", &[0xff, 0x00, 0x1b, b'[']);
    let r = t(&d, &["doc", "voice"]);
    assert_eq!(r.code, 0);
    assert_eq!(r.err.lines().count(), 1, "{}", r.err);
    assert!(
        !r.err.chars().any(|c| c.is_control() && c != '\n'),
        "{:?}",
        r.err
    );
    std::fs::remove_dir_all(&d).unwrap();
}

/// No theme folder, a bad `active`, a theme with binary junk: rex's colors, no escape from the file.
#[test]
fn a_missing_or_broken_theme_falls_back_to_rex() {
    let d = sandbox("theme");
    events(&d, b"1766700000\thit\tshorter\tnote\n1766700600\thit\tshorter\tnote\n1766701200\thit\tshorter\tnote\n");
    let tty = [("CLICOLOR_FORCE", "1"), ("COLORTERM", "truecolor")];
    let rex_blue = "38;2;110;168;254";
    let r = t_in(&d, &[], &tty, b"");
    assert!(r.out.contains(rex_blue), "no theme folder: {:?}", r.out);
    let theme = d.join("home/dotfiles/theme");
    std::fs::create_dir_all(theme.join("themes/junk")).unwrap();
    for active in ["../../etc", "", ".hidden", "junk"] {
        std::fs::write(theme.join("active"), active).unwrap();
        let mut junk = b"blue=".to_vec();
        junk.extend_from_slice(&[0x1b, b'[', b'2', b'J', 0xff, b'\n']);
        junk.extend_from_slice(b"blue2=$blue\nred=#zzzzzz\n");
        std::fs::write(theme.join("themes/junk/colors.env"), junk).unwrap();
        let r = t_in(&d, &[], &tty, b"");
        assert_eq!(r.code, 0);
        assert!(r.out.contains(rex_blue), "active {active:?}: {:?}", r.out);
        assert!(!r.out.contains("[2J"), "active {active:?}");
    }
    std::fs::remove_dir_all(&d).unwrap();
}

/// The switches, from outside: NO_COLOR beats CLICOLOR_FORCE, TERM=dumb alone prints no
/// escape, T_ASCII swaps the glyphs, and none of them reach a pipe.
#[test]
fn the_switches_behave_as_specified() {
    let d = sandbox("switch");
    events(&d, b"1766700000\thit\tshorter\tnote\n1766700600\thit\tshorter\tnote\n1766701200\thit\tshorter\tnote\n");
    let piped = t(&d, &[]).out;
    assert!(!piped.contains(ESC));
    for vars in [
        &[("NO_COLOR", "1")][..],
        &[("T_ASCII", "1")],
        &[("TERM", "dumb")],
        &[("COLUMNS", "20")],
    ] {
        assert_eq!(t_in(&d, &[], vars, b"").out, piped, "{vars:?}");
    }
    let forced = t_in(&d, &[], &[("CLICOLOR_FORCE", "1")], b"").out;
    assert!(forced.contains(ESC) && forced.contains('●'));
    let both = t_in(&d, &[], &[("CLICOLOR_FORCE", "1"), ("NO_COLOR", "1")], b"").out;
    assert_eq!(both, piped);
    let ascii = t_in(&d, &[], &[("CLICOLOR_FORCE", "1"), ("T_ASCII", "1")], b"").out;
    let plain = strip(&ascii);
    assert!(
        !plain.contains('●') && plain.contains("  o shorter"),
        "{plain}"
    );
    let zero = t_in(&d, &[], &[("CLICOLOR_FORCE", "0")], b"").out;
    assert_eq!(zero, piped);
    // Text mode only ever prints SGR: no cursor moves, clears or titles.
    for c in [forced, ascii] {
        for (i, _) in c.match_indices(ESC) {
            let tail = &c[i + 1..];
            let end = tail.find(|ch: char| ch.is_ascii_alphabetic()).unwrap();
            assert!(
                tail.starts_with('[') && tail[end..].starts_with('m'),
                "{:?}",
                &tail[..end + 1]
            );
        }
    }
    std::fs::remove_dir_all(&d).unwrap();
}

/// The text without its SGR codes.
fn strip(s: &str) -> String {
    let mut out = String::new();
    let mut esc = false;
    for c in s.chars() {
        match (esc, c) {
            (false, ESC) => esc = true,
            (false, _) => out.push(c),
            (true, 'm') => esc = false,
            (true, _) => {}
        }
    }
    out
}

/// Odd widths never panic and never wrap past them.
#[test]
fn tiny_and_odd_widths_hold() {
    let d = sandbox("width");
    events(&d, b"1766700000\thit\twhy\tnote\n1766700600\tmute\thuman\n");
    for cols in [
        "1",
        "2",
        "5",
        "12",
        "0",
        "-3",
        "abc",
        "99999999999999999999",
    ] {
        for args in [
            &[][..],
            &["signals"],
            &["signals", "why"],
            &["log"],
            &["refine"],
            &["find", "price"],
        ] {
            let r = t_in(&d, args, &[("CLICOLOR_FORCE", "1"), ("COLUMNS", cols)], b"");
            assert!(r.code == 0, "COLUMNS={cols} {args:?}: {}", r.err);
        }
    }
    std::fs::remove_dir_all(&d).unwrap();
}

/// Plan acceptance 3: nothing waits for a key. On a terminal with no input coming,
/// `t lint` with no file says what to do and `t hook` returns at once.
#[test]
fn nothing_waits_on_a_terminal() {
    let d = sandbox("tty");
    let bin = env!("CARGO_BIN_EXE_t");
    for (args, code, want) in [
        (
            "lint",
            2,
            "t lint needs a file, or text on stdin. Try: t lint draft.txt",
        ),
        ("hook", 0, ""),
    ] {
        // `script` gives t a terminal for stdin; the pipe into it stays open and silent.
        let mut cmd = Command::new("script");
        if cfg!(target_os = "macos") {
            cmd.args(["-q", "/dev/null", bin, args]);
        } else {
            cmd.args(["-qec", &format!("{bin} {args}"), "/dev/null"]);
        }
        let mut c = cmd
            .env("HOME", d.join("home"))
            .env("T_STATE", d.join("state"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let start = Instant::now();
        let status = loop {
            if let Some(s) = c.try_wait().unwrap() {
                break Some(s);
            }
            if start.elapsed() > Duration::from_secs(5) {
                let _ = c.kill();
                break None;
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        drop(c.stdin.take());
        let o = c.wait_with_output().unwrap();
        let text = String::from_utf8_lossy(&o.stdout).replace('\r', "");
        assert!(status.is_some(), "t {args} waited for input on a terminal");
        assert_eq!(status.unwrap().code(), Some(code), "t {args}: {text}");
        if want.is_empty() {
            assert_eq!(text.trim(), "", "t {args}");
        } else {
            assert!(text.contains(want), "t {args}: {text}");
        }
    }
    std::fs::remove_dir_all(&d).unwrap();
}
