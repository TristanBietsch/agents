//! Phase 3, end to end: `t find` over every rule file, and the build check in bare `t`.
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Spelled as a number: escape literals live in out.rs only.
const ESC: char = 27 as char;

struct Run {
    out: String,
    err: String,
    code: i32,
}

/// A clean home with no tools on PATH and an empty state folder.
fn sandbox(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("t-browse-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    for sub in ["home", "state", "bin"] {
        std::fs::create_dir_all(d.join(sub)).unwrap();
    }
    d
}

/// A copy of this build's rule files where an agent reads them: `~/.agents/skills/t`.
fn linked_copy(d: &Path) -> PathBuf {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../skills/t");
    let dst = d.join("home/.agents/skills/t");
    for sub in ["rules", "library"] {
        std::fs::create_dir_all(dst.join(sub)).unwrap();
        for e in std::fs::read_dir(src.join(sub)).unwrap() {
            let p = e.unwrap().path();
            std::fs::copy(&p, dst.join(sub).join(p.file_name().unwrap())).unwrap();
        }
    }
    for f in ["main.hmn", "full.hmn", "SKILL.md"] {
        std::fs::copy(src.join(f), dst.join(f)).unwrap();
    }
    dst
}

fn t(d: &Path, args: &[&str], vars: &[(&str, &str)]) -> Run {
    let o = Command::new(env!("CARGO_BIN_EXE_t"))
        .args(args)
        .env_clear()
        .env("HOME", d.join("home"))
        .env("PATH", format!("{}:/usr/bin:/bin", d.join("bin").display()))
        .env("T_STATE", d.join("state"))
        .envs(vars.iter().copied())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    Run {
        out: String::from_utf8(o.stdout).unwrap(),
        err: String::from_utf8(o.stderr).unwrap(),
        code: o.status.code().unwrap(),
    }
}

/// Text with every SGR sequence removed. Panics on any other escape.
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != ESC {
            out.push(c);
            continue;
        }
        assert_eq!(it.next(), Some('['), "only SGR: {s:?}");
        loop {
            match it.next() {
                Some('m') => break,
                Some(c) if c.is_ascii_digit() || c == ';' => {}
                other => panic!("only SGR, got {other:?} in {s:?}"),
            }
        }
    }
    out
}

const FIND_PRICE: &str = "\
business:10  MUST price on what it is worth, never on what it cost
biz:52       MUST price on what it's worth, never on what it cost
";

#[test]
fn find_needs_every_word() {
    let d = sandbox("find");
    let r = t(&d, &["find", "price", "WORTH"], &[]);
    assert_eq!(
        (r.out.as_str(), r.err.as_str(), r.code),
        (FIND_PRICE, "", 0)
    );
    // One argument with spaces is the same words.
    assert_eq!(t(&d, &["find", "worth price"], &[]).out, FIND_PRICE);
    // Each hit points at a line `t doc` prints.
    for line in FIND_PRICE.lines() {
        let (at, text) = line.split_once("  ").unwrap();
        let (name, n) = at.split_once(':').unwrap();
        let doc = t(&d, &["doc", name], &[]).out;
        let n: usize = n.parse().unwrap();
        assert_eq!(doc.lines().nth(n - 1).unwrap().trim(), text.trim());
    }
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn find_with_no_hit_exits_1() {
    let d = sandbox("nohit");
    let r = t(&d, &["find", "price", "zebra"], &[("CLICOLOR_FORCE", "1")]);
    assert_eq!(
        (r.out.as_str(), r.err.as_str(), r.code),
        ("", "t: no line has \"price zebra\". Try fewer words\n", 1)
    );
    let r = t(&d, &["find"], &[]);
    assert_eq!(
        (r.out.as_str(), r.err.as_str(), r.code),
        ("", "t: t find needs words. Try: t find price\n", 2)
    );
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn find_on_a_terminal_dims_the_place_and_fits_the_width() {
    let d = sandbox("findtext");
    for cols in ["120", "80", "50"] {
        let w: usize = cols.parse().unwrap();
        // NO_COLOR turns CLICOLOR_FORCE off, so src/browse.rs checks it on a terminal `Out`.
        for extra in [&[][..], &[("T_ASCII", "1")]] {
            let mut vars = vec![
                ("CLICOLOR_FORCE", "1"),
                ("COLORTERM", "truecolor"),
                ("COLUMNS", cols),
            ];
            vars.extend_from_slice(extra);
            let r = t(&d, &["find", "price"], &vars);
            assert_eq!(r.code, 0);
            let text = plain(&r.out);
            let piped = t(&d, &["find", "price"], &[]).out;
            assert_eq!(text.lines().count(), piped.lines().count());
            for (got, full) in text.lines().zip(piped.lines()) {
                assert!(got.chars().count() <= w, "{cols}: {got}");
                // Cut on a word with an ellipsis, never changed.
                match got.strip_suffix('…') {
                    Some(head) => assert!(full.starts_with(head), "{got}"),
                    None => assert_eq!(got, full),
                }
            }
            // `file:line` in fg_dim.
            assert!(
                r.out
                    .contains(&format!("{ESC}[38;2;139;145;161mbusiness:10{ESC}[0m"))
            );
        }
    }
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn an_edited_rule_shows_build_on_a_terminal_only() {
    let d = sandbox("build");
    let force = [("CLICOLOR_FORCE", "1"), ("COLUMNS", "200")];
    let before_pipe = t(&d, &[], &[]).out;
    assert!(!plain(&t(&d, &[], &force).out).contains("NEEDS YOU"));

    // A copy that matches the build: no build row. A folder is not a link to this build,
    // so NEEDS YOU holds only the link row.
    let copy = linked_copy(&d);
    let before_text = t(&d, &[], &force).out;
    let link_row = "  ⚑ link      ~/.agents/skills/t is something else. Move it, then: t link\n";
    assert!(plain(&before_text).ends_with(&format!("\n  NEEDS YOU\n{link_row}")));

    // Edit one rule on disk.
    let f = copy.join("rules/humor.hmn");
    let mut text = std::fs::read_to_string(&f).unwrap();
    text.push_str("  SHOULD be funnier\n");
    std::fs::write(&f, text).unwrap();

    // One NEEDS YOU section: build first, then the link.
    let want = format!(
        "  ⚑ build     rules changed since this build. cargo install --path {}\n",
        env!("CARGO_MANIFEST_DIR")
    );
    let r = t(&d, &[], &force);
    assert_eq!(r.code, 0);
    assert_eq!(
        plain(&r.out),
        plain(&before_text).replace("  NEEDS YOU\n", &format!("  NEEDS YOU\n{want}"))
    );
    assert_eq!(plain(&r.out).matches("NEEDS YOU").count(), 1);
    // Needs you is a bold flag, with color or without.
    assert!(r.out.contains(&format!("{ESC}[1;38;5;")), "{:?}", r.out);
    let ascii = plain(&t(&d, &[], &[("CLICOLOR_FORCE", "1"), ("T_ASCII", "1")]).out);
    assert!(ascii.contains("\n  ! build     rules changed"));
    assert!(!ascii.contains('⚑'));
    for cols in ["120", "80", "50"] {
        let w: usize = cols.parse().unwrap();
        let p = plain(&t(&d, &[], &[("CLICOLOR_FORCE", "1"), ("COLUMNS", cols)]).out);
        let row = p.lines().find(|l| l.contains("build")).unwrap();
        assert!(
            row.starts_with("  ⚑ build     rules changed"),
            "{cols}: {row}"
        );
        assert!(row.chars().count() <= w, "{cols}: {row}");
    }

    // Piped: today's bytes, drift or not.
    assert_eq!(t(&d, &[], &[]).out, before_pipe);
    assert!(!before_pipe.contains("NEEDS YOU"));

    // A new rule file and a removed one count too.
    std::fs::write(
        &f,
        std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../skills/t/rules/humor.hmn"))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(t(&d, &[], &force).out, before_text);
    std::fs::write(copy.join("library/new.hmn"), "CONSTRAINTS new\n  MAY x\n").unwrap();
    assert!(plain(&t(&d, &[], &force).out).contains(&want));
    std::fs::remove_file(copy.join("library/new.hmn")).unwrap();
    std::fs::remove_file(copy.join("library/quotes.hmn")).unwrap();
    assert!(plain(&t(&d, &[], &force).out).contains(&want));
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn old_commands_piped_stay_the_same_with_a_stale_copy() {
    let d = sandbox("pipe");
    let cmds: [&[&str]; 6] = [
        &[],
        &["signals"],
        &["doc"],
        &["learned"],
        &["--help"],
        &["doc", "biz", "price"],
    ];
    let before: Vec<String> = cmds.iter().map(|a| t(&d, a, &[]).out).collect();
    let copy = linked_copy(&d);
    std::fs::write(copy.join("rules/tools.hmn"), "changed\n").unwrap();
    for (a, want) in cmds.iter().zip(&before) {
        let r = t(&d, a, &[]);
        assert_eq!(&r.out, want, "t {}", a.join(" "));
        assert!(!r.out.contains(ESC));
    }
    std::fs::remove_dir_all(&d).unwrap();
}
