//! `t refine` end to end: one store for import, export and report. Nothing writes a rule.
#![cfg(unix)]

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

// Built from numbers: escape literals live in out.rs only.
const ESC: char = 27u8 as char;
const BEL: char = 7u8 as char;

struct Run {
    out: String,
    err: String,
    code: i32,
}

fn sandbox(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("t-refine-{}-{name}", std::process::id()));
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

/// The page's own file, every answer null, from `t refine export` on an empty store.
fn blank(d: &Path) -> Value {
    let r = t(d, &["refine", "export"], &[]);
    assert_eq!(r.code, 0, "{}", r.err);
    serde_json::from_str(&r.out).unwrap()
}

fn answer(file: &mut Value, id: usize, value: Value) {
    file["answers"][id - 1]["answer"] = value;
}

fn write(d: &Path, name: &str, file: &Value) -> String {
    let p = d.join(name);
    std::fs::write(&p, serde_json::to_string_pretty(file).unwrap()).unwrap();
    p.display().to_string()
}

fn import(d: &Path, file: &str) -> Run {
    t(d, &["refine", "import", file], &[])
}

fn status_piped(d: &Path, done: [usize; 9], stale: usize) -> String {
    let state = d.join("state/refine").display().to_string();
    let n: usize = done.iter().sum();
    let mut s = format!("refine  {n} of 100 · {stale} stale · stored in {state}\n\n");
    let sections = [
        ("identity", 10),
        ("voice", 14),
        ("humor", 12),
        ("decisions", 12),
        ("evidence", 10),
        ("engineering", 12),
        ("boundaries", 10),
        ("taste", 10),
        ("workflow", 10),
    ];
    for ((name, total), d) in sections.iter().zip(done) {
        s.push_str(&format!("  {name:<13}{:>5}\n", format!("{d}/{total}")));
    }
    s
}

#[test]
fn export_is_the_pages_shape_and_imports_again() {
    let d = sandbox("round");
    let file = blank(&d);
    let list = file["answers"].as_array().unwrap();
    assert_eq!(list.len(), 100);
    assert_eq!(file["created"], "1970-01-01T00:00:00.000Z");
    assert_eq!(
        list[10],
        json!({"id": 11, "section": "voice", "kind": "1-5",
               "question": "How short should a default answer be?", "answer": null})
    );
    assert_eq!(list[0]["kind"], "yes/no");
    // The page decodes &#x27; in a legend; so does t.
    assert_eq!(
        list[2]["question"],
        "How equal should business and engineering weigh in t's calls?"
    );

    let r = t(&d, &["refine"], &[]);
    assert_eq!(
        (r.out.as_str(), r.code),
        (status_piped(&d, [0; 9], 0).as_str(), 0)
    );

    let mut f = file.clone();
    f["created"] = json!("2026-12-29T10:00:00.000Z");
    answer(&mut f, 1, json!("yes"));
    answer(&mut f, 11, json!("4"));
    let p = write(&d, "a.json", &f);
    let r = import(&d, &p);
    assert_eq!(
        (r.out.as_str(), r.err.as_str(), r.code),
        ("imported 2 · 0 stale · 98 open\n", "", 0)
    );
    let r = t(&d, &["refine"], &[]);
    assert_eq!(r.out, status_piped(&d, [1, 1, 0, 0, 0, 0, 0, 0, 0], 0));

    let out = t(&d, &["refine", "export"], &[]).out;
    let e: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(e["created"], "2026-12-29T10:00:00.000Z");
    assert_eq!(e["answers"][0]["answer"], "yes");
    assert_eq!(e["answers"][10]["answer"], "4");
    assert_eq!(e["answers"][1]["answer"], Value::Null);
    // The export imports again and changes nothing.
    let p = write(&d, "e.json", &e);
    assert_eq!(import(&d, &p).out, "imported 2 · 0 stale · 98 open\n");
    assert_eq!(t(&d, &["refine", "export"], &[]).out, out);
    // The store is one file in the page's shape, and nothing else in the state folder.
    let names: Vec<String> = std::fs::read_dir(d.join("state"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(names, ["refine"]);
    let stored: Value = serde_json::from_str(
        &std::fs::read_to_string(d.join("state/refine/answers.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(stored["answers"].as_array().unwrap().len(), 2);
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn import_rejects_a_bad_answer_and_stores_nothing() {
    let d = sandbox("bad");
    let file = blank(&d);
    for (id, value, msg) in [
        (12, json!("maybe"), "answer 12 is \"maybe\". Use yes or no"),
        (11, json!("7"), "answer 11 is \"7\". Use 1 to 5"),
        (11, json!(4), "answer 11 is 4. Use 1 to 5"),
        (1, json!("1"), "answer 1 is \"1\". Use yes or no"),
    ] {
        let mut f = file.clone();
        answer(&mut f, 2, json!("3"));
        answer(&mut f, id, value);
        let p = write(&d, "bad.json", &f);
        let r = import(&d, &p);
        assert_eq!(
            (r.out.as_str(), r.err.as_str(), r.code),
            ("", format!("t: {p}: {msg}\n").as_str(), 1)
        );
    }
    let bad_files: [(&str, &str); 4] = [
        ("not json", "not JSON. Use the file the page saved"),
        (
            "{\"answers\": []}",
            "no \"created\" time. Use the file the page saved",
        ),
        (
            "{\"created\": \"2026-12-29T10:00:00.000Z\"}",
            "no \"answers\" list. Use the file the page saved",
        ),
        (
            "{\"created\": \"2026-12-29T10:00:00.000Z\", \"answers\": [{\"id\": 1, \"answer\": \"yes\"}]}",
            "answer 1 has no question. Use the file the page saved",
        ),
    ];
    for (raw, msg) in bad_files {
        let p = d.join("bad.json");
        std::fs::write(&p, raw).unwrap();
        let p = p.display().to_string();
        let r = import(&d, &p);
        assert_eq!((r.err, r.code), (format!("t: {p}: {msg}\n"), 1));
    }
    let r = import(&d, "/nonexistent/x.json");
    assert!(r.err.starts_with("t: /nonexistent/x.json: ") && r.err.ends_with(". Check the path\n"));
    assert_eq!(r.code, 1);
    assert!(!d.join("state").exists());
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn import_caps_input_at_256_kb() {
    let d = sandbox("cap");
    let mut f = blank(&d);
    f["created"] = json!("2026-12-29T10:00:00.000Z");
    answer(&mut f, 1, json!("yes"));
    let body = serde_json::to_string(&f).unwrap();
    // Valid JSON padded with spaces: exactly 256 KB passes, one byte more fails.
    let p = d.join("big.json");
    std::fs::write(&p, format!("{body}{}", " ".repeat(256 * 1024 - body.len()))).unwrap();
    let p = p.display().to_string();
    assert_eq!(import(&d, &p).code, 0);
    std::fs::write(
        &p,
        format!("{body}{}", " ".repeat(256 * 1024 + 1 - body.len())),
    )
    .unwrap();
    let r = import(&d, &p);
    assert_eq!(
        (r.err, r.code),
        (
            format!("t: {p}: over 256 KB. Use the file the page saved\n"),
            1
        )
    );
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn a_reworded_question_is_stale_and_never_applied() {
    let d = sandbox("stale");
    let mut f = blank(&d);
    f["created"] = json!("2026-12-29T10:00:00.000Z");
    answer(&mut f, 1, json!("yes"));
    f["answers"][1]["question"] = json!(format!("How strongly{ESC}[31m should t{BEL} act?"));
    f["answers"][1]["section"] = json!(format!("iden{ESC}]0;x{BEL}tity"));
    answer(&mut f, 2, json!("5"));
    let p = write(&d, "s.json", &f);
    let r = import(&d, &p);
    assert_eq!(r.out, "imported 1 · 1 stale · 99 open\n");
    assert_eq!(
        t(&d, &["refine"], &[]).out,
        status_piped(&d, [1, 0, 0, 0, 0, 0, 0, 0, 0], 1)
    );
    // Not applied: the export holds no answer for question 2.
    let e: Value = serde_json::from_str(&t(&d, &["refine", "export"], &[]).out).unwrap();
    assert_eq!(e["answers"][1]["answer"], Value::Null);
    // Reported, with control characters dropped.
    let report = t(&d, &["refine", "report"], &[]).out;
    assert!(report.contains("\nstale  not applied, the question changed since\n"));
    assert!(
        report.contains("  2    5    How strongly[31m should t act?\n"),
        "{report}"
    );
    assert!(!report.contains(ESC) && !report.contains(BEL));
    assert!(!t(&d, &["refine"], &[]).out.contains(ESC));
    // Bare t on a terminal flags it under NEEDS YOU; piped, it says nothing.
    let bare = strip(&t(&d, &[], &[("CLICOLOR_FORCE", "1"), ("COLUMNS", "120")]).out);
    assert!(
        bare.ends_with(
            "\n  NEEDS YOU\n  ⚑ refine    1 answer is stale: the question changed. t refine report lists them\n"
        ),
        "{bare}"
    );
    assert!(!t(&d, &[], &[]).out.contains("refine"));
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn null_never_clears_and_the_newest_answer_wins() {
    let d = sandbox("merge");
    let file = blank(&d);
    let at = |created: &str, value: Value| {
        let mut f = file.clone();
        f["created"] = json!(created);
        answer(&mut f, 1, value);
        f
    };
    let get = || {
        let e: Value = serde_json::from_str(&t(&d, &["refine", "export"], &[]).out).unwrap();
        e["answers"][0]["answer"].clone()
    };
    let p = write(&d, "1.json", &at("2026-12-29T10:00:00.000Z", json!("yes")));
    assert_eq!(import(&d, &p).out, "imported 1 · 0 stale · 99 open\n");
    let p = write(&d, "2.json", &at("2026-12-30T10:00:00.000Z", Value::Null));
    assert_eq!(import(&d, &p).out, "imported 0 · 0 stale · 99 open\n");
    assert_eq!(get(), "yes");
    // Older than what is stored: kept out.
    let p = write(&d, "3.json", &at("2026-12-28T10:00:00.000Z", json!("no")));
    import(&d, &p);
    assert_eq!(get(), "yes");
    // Newer, without milliseconds: wins.
    let p = write(&d, "4.json", &at("2026-12-29T10:00:01Z", json!("no")));
    import(&d, &p);
    assert_eq!(get(), "no");
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn report_maps_each_section_to_its_rule_file() {
    let d = sandbox("report");
    let mut f = blank(&d);
    f["created"] = json!("2026-12-29T10:00:00.000Z");
    answer(&mut f, 2, json!("4"));
    answer(&mut f, 37, json!("no"));
    let p = write(&d, "r.json", &f);
    import(&d, &p);
    let r = t(&d, &["refine", "report"], &[]);
    assert_eq!(r.code, 0);
    assert!(
        r.out
            .starts_with("# t refine report. answers only: nothing here changes a rule.\n")
    );
    assert!(r.out.contains(
        "\nidentity  rules/identity.hmn  1/10\n  \
         2    4    How strongly should t act as all five at once: businessman, artist, engineer, athlete, warrior? \
         (1 = rarely, 5 = always all five)\n"
    ));
    assert!(
        r.out
            .contains("\ndecisions  rules/judgment.hmn  1/12\n  37   no   ")
    );
    for file in [
        "voice",
        "humor",
        "judgment",
        "engineering",
        "authority",
        "taste",
        "tools",
    ] {
        assert!(r.out.contains(&format!("  rules/{file}.hmn  ")), "{file}");
    }
    assert!(!r.out.contains("stale"));
    // For agents: the same bytes on a terminal.
    let term = t(
        &d,
        &["refine", "report"],
        &[("CLICOLOR_FORCE", "1"), ("COLORTERM", "truecolor")],
    );
    assert_eq!(term.out, r.out);
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn a_terminal_gets_glyphs_color_and_the_width() {
    let d = sandbox("text");
    let mut f = blank(&d);
    f["created"] = json!("2026-12-29T10:00:00.000Z");
    for id in 1..=10 {
        let yn = f["answers"][id - 1]["kind"] == "yes/no";
        answer(&mut f, id, json!(if yn { "no" } else { "3" }));
    }
    f["answers"][10]["question"] = json!("old words");
    answer(&mut f, 11, json!("2"));
    let p = write(&d, "t.json", &f);
    let force = [("CLICOLOR_FORCE", "1"), ("COLORTERM", "truecolor")];
    let r = t(&d, &["refine", "import", &p], &force);
    assert!(r.out.contains('\u{2713}') && r.out.contains(ESC));
    for cols in ["120", "80", "50"] {
        let mut vars = force.to_vec();
        vars.push(("COLUMNS", cols));
        let r = t(&d, &["refine"], &vars);
        assert!(r.out.contains(ESC), "{cols}");
        let width: usize = cols.parse().unwrap();
        for line in r.out.lines() {
            let plain: String = strip(line);
            assert!(plain.chars().count() <= width, "{cols}: {plain}");
        }
        assert!(strip(&r.out).contains("  identity     10/10  \u{2713}\n"));
        assert!(strip(&r.out).contains("  voice         0/14\n"));
    }
    let r = t(
        &d,
        &["refine"],
        &[("CLICOLOR_FORCE", "1"), ("T_ASCII", "1")],
    );
    assert!(strip(&r.out).contains("  identity     10/10  v\n"));
    // NO_COLOR beats CLICOLOR_FORCE in a pipe: plain words, today's rule.
    let r = t(
        &d,
        &["refine"],
        &[("CLICOLOR_FORCE", "1"), ("NO_COLOR", "1")],
    );
    assert_eq!(r.out, status_piped(&d, [10, 0, 0, 0, 0, 0, 0, 0, 0], 1));
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn old_commands_pipe_the_same_bytes_with_answers_stored() {
    let d = sandbox("old");
    let cmds: [&[&str]; 6] = [
        &[],
        &["signals"],
        &["learned"],
        &["prompt"],
        &["doc"],
        &["--help"],
    ];
    let before: Vec<String> = cmds.iter().map(|a| t(&d, a, &[]).out).collect();
    let mut f = blank(&d);
    f["created"] = json!("2026-12-29T10:00:00.000Z");
    answer(&mut f, 1, json!("yes"));
    let p = write(&d, "o.json", &f);
    assert_eq!(import(&d, &p).code, 0);
    for (a, want) in cmds.iter().zip(&before) {
        assert_eq!(&t(&d, a, &[]).out, want, "t {}", a.join(" "));
    }
    let r = t(&d, &["refine", "nope"], &[]);
    assert_eq!(
        (r.err.as_str(), r.code),
        ("t: unknown command \"refine nope\". Run: t --help\n", 2)
    );
    std::fs::remove_dir_all(&d).unwrap();
}

/// Drop SGR sequences: ESC [ digits and ; then m.
fn strip(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == ESC {
            for c in chars.by_ref() {
                if c == 'm' {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}
