//! `--json`: one document `{"v":1,"cmd":...,"data":...}` on stdout, errors on stderr only.
#![cfg(unix)]

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

// Built from a number: escape literals live in out.rs only.
const ESC: char = 27u8 as char;

struct Run {
    out: String,
    err: String,
    code: i32,
}

fn sandbox(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("t-json-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("home")).unwrap();
    std::fs::create_dir_all(d.join("bin")).unwrap();
    d
}

fn t(d: &Path, args: &[&str], vars: &[(&str, &str)]) -> Run {
    let o = Command::new(env!("CARGO_BIN_EXE_t"))
        .args(args)
        .env_clear()
        .env("HOME", d.join("home"))
        .env("PATH", format!("{}:/usr/bin:/bin", d.join("bin").display()))
        .env("T_STATE", d.join("state"))
        .envs(vars.iter().copied())
        .output()
        .unwrap();
    Run {
        out: String::from_utf8(o.stdout).unwrap(),
        err: String::from_utf8(o.stderr).unwrap(),
        code: o.status.code().unwrap(),
    }
}

/// A good run: exit `code`, nothing on stderr, stdout one JSON document for `cmd`.
fn doc(d: &Path, args: &[&str], cmd: &str, code: i32) -> Value {
    let r = t(d, args, &[]);
    assert_eq!(r.code, code, "{args:?}: {}", r.err);
    assert_eq!(r.err, "", "{args:?}");
    assert!(r.out.ends_with('\n'), "{args:?}");
    assert_eq!(r.out.matches('\n').count(), 1, "one line: {args:?}");
    let head = format!("{{\"v\":1,\"cmd\":\"{cmd}\",\"data\":");
    assert!(r.out.starts_with(&head), "v leads: {}", r.out);
    let v: Value = serde_json::from_str(&r.out).expect("stdout is JSON only");
    assert_eq!(v["v"], 1);
    assert_eq!(v["cmd"], cmd);
    assert_eq!(v.as_object().unwrap().len(), 3, "only v, cmd, data");
    v["data"].clone()
}

/// A failed run: stdout empty, stderr one JSON error.
fn error(d: &Path, args: &[&str], code: i32, msg: &str) {
    let r = t(d, args, &[]);
    assert_eq!(r.code, code, "{args:?}");
    assert_eq!(r.out, "", "{args:?}");
    assert!(r.err.starts_with("{\"v\":1,\"error\":"), "{}", r.err);
    let v: Value = serde_json::from_str(&r.err).expect("stderr is JSON");
    assert_eq!(
        v,
        json!({"v": 1, "error": {"code": code, "msg": msg}}),
        "{args:?}"
    );
    assert!(r.err.ends_with('\n'));
}

fn note(d: &Path, name: &str, n: usize) {
    for _ in 0..n {
        assert_eq!(t(d, &["note", name], &[]).code, 0);
        // `t note` drops a repeat within a few minutes: move the hit an hour back.
        let p = d.join("state/events.tsv");
        let s = std::fs::read_to_string(&p).unwrap();
        let rows: String = s
            .lines()
            .map(|l| {
                let (a, r) = l.split_once('\t').unwrap();
                format!("{}\t{r}\n", a.parse::<u64>().unwrap() - 3600)
            })
            .collect();
        std::fs::write(&p, rows).unwrap();
    }
}

#[test]
fn status_has_every_section() {
    let d = sandbox("status");
    let data = doc(&d, &["--json"], "status", 0);
    assert_eq!(data["heard"], 0);
    assert_eq!(data["on"], json!([]));
    assert_eq!(data["counting"], json!([]));
    assert_eq!(data["muted"], json!([]));
    let tools = data["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 2);
    assert_eq!(tools[0]["name"], "rex");
    assert_eq!(tools[0]["ready"], false);
    assert_eq!(tools[0]["found"], false);
    assert!(tools[0]["detail"].is_string());
    assert!(data["needs"].is_array());

    note(&d, "shorter", 3);
    note(&d, "why", 1);
    t(&d, &["undo", "human"], &[]);
    let data = doc(&d, &["--json"], "status", 0);
    assert_eq!(data["heard"], 4);
    let on = &data["on"][0];
    assert_eq!(on["name"], "shorter");
    assert!(on["rule"].as_str().unwrap().starts_with("MUST"));
    assert!(on["since"].as_u64().unwrap() > 1_700_000_000);
    assert_eq!(data["counting"], json!([{"name": "why", "hits": 1}]));
    assert_eq!(data["muted"], json!(["human"]));
    // The flag goes anywhere a word can.
    assert_eq!(t(&d, &["--json"], &[]).out, t(&d, &["--json"], &[]).out);
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn signals_list_and_one() {
    let d = sandbox("signals");
    note(&d, "why", 2);
    let all = doc(&d, &["signals", "--json"], "signals", 0);
    let all = all.as_array().unwrap();
    assert_eq!(all.len(), 16);
    let why = all.iter().find(|s| s["name"] == "why").unwrap();
    assert_eq!(why["state"], "counting");
    assert!(
        why["phrases"]
            .as_array()
            .unwrap()
            .contains(&json!("why tho"))
    );
    assert!(why["rule"].is_string());
    assert!(all.iter().any(|s| s["state"] == "listening"));
    assert!(all.iter().any(|s| s["opposite"].is_string()));

    let one = doc(&d, &["--json", "signals", "why"], "signals", 0);
    assert_eq!(one["name"], "why");
    assert_eq!(one["state"], "counting");
    assert_eq!(one["window"], 2);
    assert_eq!(one["since"], Value::Null);
    let hits = one["hits"].as_array().unwrap();
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0]["source"], "note");
    assert!(hits[0]["at"].is_u64());
    assert!(one["phrases"].is_array());

    note(&d, "why", 1);
    let one = doc(&d, &["signals", "why", "--json"], "signals", 0);
    assert_eq!(one["state"], "on");
    assert!(one["since"].is_u64());
    t(&d, &["undo", "why"], &[]);
    let one = doc(&d, &["signals", "why", "--json"], "signals", 0);
    assert_eq!(one["state"], "muted");
    error(
        &d,
        &["signals", "nope", "--json"],
        2,
        "no signal \"nope\". List them: t signals",
    );
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn learned_and_log() {
    let d = sandbox("learned");
    assert_eq!(doc(&d, &["learned", "--json"], "learned", 0), json!([]));
    assert_eq!(doc(&d, &["log", "--json"], "log", 0), json!([]));
    note(&d, "shorter", 3);
    t(&d, &["undo", "human"], &[]);
    let learned = doc(&d, &["learned", "--json"], "learned", 0);
    assert_eq!(learned.as_array().unwrap().len(), 1);
    assert_eq!(learned[0]["name"], "shorter");
    assert!(learned[0]["since"].is_u64());
    assert!(learned[0]["rule"].is_string());

    let log = doc(&d, &["log", "--json"], "log", 0);
    let log = log.as_array().unwrap();
    assert_eq!(log.len(), 4);
    assert_eq!(log[0]["kind"], "mute");
    assert_eq!(log[0]["signal"], "human");
    assert_eq!(log[0]["source"], Value::Null);
    assert_eq!(log[1]["kind"], "hit");
    assert_eq!(log[1]["source"], "note");
    assert!(log[0]["at"].as_u64() >= log[1]["at"].as_u64());
    assert_eq!(
        doc(&d, &["log", "2", "--json"], "log", 0)
            .as_array()
            .unwrap()
            .len(),
        2
    );
    error(
        &d,
        &["log", "x", "--json"],
        2,
        "\"x\" is not a count. Try: t log 20",
    );
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn find_hits_and_misses() {
    let d = sandbox("find");
    let hits = doc(&d, &["find", "price", "worth", "--json"], "find", 0);
    let hits = hits.as_array().unwrap();
    assert!(!hits.is_empty());
    for h in hits {
        assert!(h["file"].is_string());
        assert!(h["line"].as_u64().unwrap() > 0);
        let text = h["text"].as_str().unwrap().to_lowercase();
        assert!(text.contains("price") && text.contains("worth"));
    }
    // Same hits as the piped rows, in the same order.
    let piped = t(&d, &["find", "price", "worth"], &[]).out;
    let rows: Vec<String> = hits
        .iter()
        .map(|h| format!("{}:{}", h["file"].as_str().unwrap(), h["line"]))
        .collect();
    let piped: Vec<&str> = piped
        .lines()
        .map(|l| l.split_whitespace().next().unwrap())
        .collect();
    assert_eq!(rows, piped);
    error(
        &d,
        &["find", "zzqx", "--json"],
        1,
        "no line has \"zzqx\". Try fewer words",
    );
    error(
        &d,
        &["find", "--json"],
        2,
        "t find needs words. Try: t find price",
    );
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn lint_findings_are_data() {
    let d = sandbox("lint");
    let bad = d.join("bad.txt");
    std::fs::write(&bad, "A robust tool.\n").unwrap();
    let good = d.join("good.txt");
    std::fs::write(&good, "It works.\n").unwrap();
    let (bad, good) = (bad.display().to_string(), good.display().to_string());
    let data = doc(&d, &["lint", &bad, "--json"], "lint", 1);
    assert_eq!(data["file"], bad.as_str());
    let f = &data["findings"][0];
    assert_eq!(f["line"], 1);
    assert!(f["what"].is_string() && f["fix"].is_string());
    let data = doc(&d, &["lint", &good, "--json"], "lint", 0);
    assert_eq!(data["findings"], json!([]));
    let missing = d.join("none.txt").display().to_string();
    let r = t(&d, &["lint", &missing, "--json"], &[]);
    assert_eq!((r.code, r.out.as_str()), (1, ""));
    let v: Value = serde_json::from_str(&r.err).unwrap();
    assert_eq!(v["error"]["code"], 1);
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn lint_reads_stdin() {
    let d = sandbox("stdin");
    let mut c = Command::new(env!("CARGO_BIN_EXE_t"))
        .args(["lint", "--json"])
        .env_clear()
        .env("HOME", d.join("home"))
        .env("T_STATE", d.join("state"))
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    use std::io::Write;
    c.stdin
        .take()
        .unwrap()
        .write_all(b"A robust tool.\n")
        .unwrap();
    let o = c.wait_with_output().unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["data"]["file"], "stdin");
    assert_eq!(o.status.code(), Some(1));
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn refine_counts_per_section() {
    let d = sandbox("refine");
    let data = doc(&d, &["refine", "--json"], "refine", 0);
    assert_eq!(data["answered"], 0);
    assert_eq!(data["total"], 100);
    assert_eq!(data["stale"], 0);
    assert_eq!(data["stored"], d.join("state/refine").display().to_string());
    let sections = data["sections"].as_array().unwrap();
    assert_eq!(sections.len(), 9);
    assert_eq!(
        sections[0],
        json!({"name": "identity", "answered": 0, "total": 10})
    );
    let total: u64 = sections.iter().map(|s| s["total"].as_u64().unwrap()).sum();
    assert_eq!(total, 100);
    error(
        &d,
        &["refine", "export", "--json"],
        2,
        "t refine export has no --json. Run: t --help",
    );
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn commands_without_json_say_so() {
    let d = sandbox("none");
    for cmd in ["quote", "link", "prompt", "doc", "note"] {
        error(
            &d,
            &[cmd, "--json"],
            2,
            &format!("t {cmd} has no --json. Run: t --help"),
        );
    }
    error(
        &d,
        &["note", "why", "--json"],
        2,
        "t note has no --json. Run: t --help",
    );
    error(
        &d,
        &["nope", "--json"],
        2,
        "unknown command \"nope\". Run: t --help",
    );
    // Nothing was recorded by the refused note.
    assert_eq!(doc(&d, &["log", "--json"], "log", 0), json!([]));
    std::fs::remove_dir_all(&d).unwrap();
}

/// A terminal, color, ASCII and width never touch JSON: same bytes, no escape code.
#[test]
fn modes_and_settings_never_touch_json() {
    let d = sandbox("modes");
    note(&d, "why", 1);
    std::fs::create_dir_all(d.join("home/.config/t")).unwrap();
    std::fs::write(d.join("home/.config/t/config.toml"), "ascii = \"on\"\n").unwrap();
    let cmds: [&[&str]; 7] = [
        &["--json"],
        &["signals", "--json"],
        &["signals", "why", "--json"],
        &["learned", "--json"],
        &["log", "--json"],
        &["find", "price", "--json"],
        &["refine", "--json"],
    ];
    for args in cmds {
        let plain = t(&d, args, &[]).out;
        assert!(!plain.contains(ESC));
        for vars in [
            &[("CLICOLOR_FORCE", "1"), ("COLUMNS", "120")][..],
            &[("CLICOLOR_FORCE", "1"), ("COLUMNS", "80")],
            &[("CLICOLOR_FORCE", "1"), ("COLUMNS", "50")],
            &[("CLICOLOR_FORCE", "1"), ("T_ASCII", "1")],
            &[("NO_COLOR", "1")],
            &[("TERM", "dumb"), ("CLICOLOR_FORCE", "1")],
        ] {
            assert_eq!(t(&d, args, vars).out, plain, "{args:?} {vars:?}");
        }
    }
    std::fs::remove_dir_all(&d).unwrap();
}

/// Old commands, piped, keep their bytes now that `--json` exists.
#[test]
fn piped_commands_without_the_flag_are_unchanged() {
    let d = sandbox("pipe");
    note(&d, "why", 1);
    let r = t(&d, &["signals"], &[]);
    assert!(r.out.starts_with("shorter   "), "{}", r.out);
    assert!(!r.out.contains('{'));
    let r = t(&d, &["log"], &[]);
    assert!(r.out.ends_with("  hit     why       note\n"), "{}", r.out);
    let r = t(&d, &["learned"], &[]);
    assert!(r.out.ends_with("# nothing learned yet\n"));
    let r = t(&d, &["find", "zzqx"], &[]);
    assert_eq!(r.err, "t: no line has \"zzqx\". Try fewer words\n");
    std::fs::remove_dir_all(&d).unwrap();
}
