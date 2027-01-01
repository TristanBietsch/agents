//! Rule browsing: `t find` over every rule file, and the build check in bare `t`.

use crate::docs;
use crate::out::{Out, Style};
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

const FULL: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../skills/t/full.hmn"));

/// `t find <words>`: every core and library line holding all the words, as `name:line text`.
pub fn find(out: &Out, args: &[&str]) -> io::Result<ExitCode> {
    io::stdout().write_all(render(out, &search(args)?).as_bytes())?;
    Ok(ExitCode::SUCCESS)
}

/// The hits for `t find`, or its error when there are no words or no hit.
pub fn search(args: &[&str]) -> io::Result<Vec<(String, &'static str)>> {
    let words: Vec<&str> = args.iter().flat_map(|a| a.split_whitespace()).collect();
    if words.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "t find needs words. Try: t find price",
        ));
    }
    let found = hits(&words);
    if found.is_empty() {
        return Err(io::Error::other(format!(
            "no line has \"{}\". Try fewer words",
            words.join(" ")
        )));
    }
    Ok(found)
}

/// Case-insensitive, no regex: a line matches when it contains every word.
fn hits(words: &[&str]) -> Vec<(String, &'static str)> {
    let words: Vec<String> = words.iter().map(|w| w.to_lowercase()).collect();
    let mut found = Vec::new();
    for (name, text) in docs::CORE.iter().chain(docs::LIBRARY) {
        for (i, line) in text.lines().enumerate() {
            let low = line.to_lowercase();
            if words.iter().all(|w| low.contains(w.as_str())) {
                found.push((format!("{name}:{}", i + 1), line.trim()));
            }
        }
    }
    found
}

/// One row per hit, the place padded to the longest. Dim and cut to the width on a terminal.
fn render(out: &Out, hits: &[(String, &str)]) -> String {
    let w = hits.iter().map(|(at, _)| at.len()).max().unwrap_or(0);
    let mut s = String::new();
    for (at, line) in hits {
        let row = format!("{at:<w$}  {line}");
        if !out.text() {
            s.push_str(&row);
        } else {
            let cut = out.fit(&row);
            match cut.strip_prefix(at.as_str()) {
                Some(rest) => s.push_str(&format!("{}{rest}", out.paint(Style::Dim, at))),
                None => s.push_str(&cut),
            }
        }
        s.push('\n');
    }
    s
}

/// The `build` row of NEEDS YOU in bare `t` on a terminal: the rules an agent reads
/// through `t link` differ from the ones compiled into this build. None when they match or no link exists.
pub fn needs() -> Option<String> {
    flag(Path::new(&std::env::var_os("HOME")?))
}

fn flag(home: &Path) -> Option<String> {
    let stale = crate::link::FOLDERS
        .iter()
        .map(|f| home.join(f).join("t"))
        // A folder with no main.hmn is not a copy of the rules: NEEDS YOU says link for it.
        .any(|dir| dir.join("main.hmn").is_file() && drift(&dir));
    if !stale {
        return None;
    }
    let cli = env!("CARGO_MANIFEST_DIR");
    let cli = Path::new(cli)
        .strip_prefix(home)
        .map_or(cli.to_string(), |p| format!("~/{}", p.display()));
    Some(format!(
        "rules changed since this build. cargo install --path {cli}"
    ))
}

/// The `.hmn` files in `dir` (main, full, rules/, library/) differ from the compiled ones,
/// byte for byte. Names don't matter: an edited, added or removed file each shows.
fn drift(dir: &Path) -> bool {
    let mut built: Vec<&str> = [docs::MAIN, FULL]
        .into_iter()
        .chain(docs::CORE.iter().chain(docs::LIBRARY).map(|(_, t)| *t))
        .collect();
    let mut paths = vec![dir.join("main.hmn"), dir.join("full.hmn")];
    for sub in ["rules", "library"] {
        let Ok(entries) = std::fs::read_dir(dir.join(sub)) else {
            return true;
        };
        paths.extend(
            entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "hmn")),
        );
    }
    let mut disk = Vec::new();
    for p in paths {
        match std::fs::read_to_string(p) {
            Ok(t) => disk.push(t),
            Err(_) => return true,
        }
    }
    built.sort_unstable();
    disk.sort_unstable();
    built != disk
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Spelled as a number: escape literals live in out.rs only.
    const ESC: char = 27 as char;

    fn term(vars: &[(&str, &str)]) -> Out {
        let map: HashMap<String, String> = vars
            .iter()
            .map(|(k, v)| ((*k).into(), (*v).into()))
            .collect();
        Out::new(true, &|k| map.get(k).cloned())
    }

    #[test]
    fn every_word_must_match_in_any_case() {
        let h = hits(&["PRICE", "worth"]);
        let at: Vec<&str> = h.iter().map(|(a, _)| a.as_str()).collect();
        assert_eq!(at, ["business:10", "biz:52"]);
        assert!(hits(&["price", "zebra"]).is_empty());
        // Every hit is that line of that file.
        for (at, line) in hits(&["must"]) {
            let (name, n) = at.split_once(':').unwrap();
            let n: usize = n.parse().unwrap();
            assert_eq!(
                docs::get(name).unwrap().lines().nth(n - 1).unwrap().trim(),
                line
            );
        }
    }

    #[test]
    fn a_terminal_without_color_keeps_the_words() {
        let h = hits(&["price", "worth"]);
        for cols in ["120", "80", "50"] {
            let s = render(&term(&[("COLUMNS", cols), ("NO_COLOR", "1")]), &h);
            assert!(!s.contains(ESC), "{s:?}");
            let w: usize = cols.parse().unwrap();
            assert!(s.lines().all(|l| l.chars().count() <= w), "{s}");
        }
        let s = render(&term(&[("COLUMNS", "50"), ("NO_COLOR", "1")]), &h);
        assert_eq!(
            s,
            "business:10  MUST price on what it is worth,…\n\
             biz:52       MUST price on what it's worth,…\n"
        );
    }

    fn copy_of_build(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("t-drift-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for sub in ["rules", "library"] {
            std::fs::create_dir_all(d.join(sub)).unwrap();
        }
        std::fs::write(d.join("main.hmn"), docs::MAIN).unwrap();
        std::fs::write(d.join("full.hmn"), FULL).unwrap();
        for (sub, list) in [("rules", docs::CORE), ("library", docs::LIBRARY)] {
            for (n, t) in list {
                std::fs::write(d.join(sub).join(format!("{n}.hmn")), t).unwrap();
            }
        }
        d
    }

    #[test]
    fn drift_is_any_byte_that_differs() {
        let d = copy_of_build("bytes");
        assert!(!drift(&d));
        // Other files are not rules.
        std::fs::write(d.join("rules/notes.txt"), "x").unwrap();
        assert!(!drift(&d));
        std::fs::write(
            d.join("rules/voice.hmn"),
            format!("{} ", docs::get("voice").unwrap()),
        )
        .unwrap();
        assert!(drift(&d));
        std::fs::write(d.join("rules/voice.hmn"), docs::get("voice").unwrap()).unwrap();
        std::fs::write(d.join("library/extra.hmn"), "").unwrap();
        assert!(drift(&d));
        std::fs::remove_file(d.join("library/extra.hmn")).unwrap();
        std::fs::remove_file(d.join("main.hmn")).unwrap();
        assert!(drift(&d));
        std::fs::remove_dir_all(&d).unwrap();
        // The real source folder is this build.
        assert!(!drift(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../skills/t")
        ));
    }

    #[test]
    fn build_flag_only_when_a_linked_copy_drifts() {
        let home = std::env::temp_dir().join(format!("t-flag-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        assert_eq!(flag(&home), None);
        std::fs::create_dir_all(home.join(".claude/skills/t")).unwrap();
        assert_eq!(flag(&home), None);
        std::fs::remove_dir(home.join(".claude/skills/t")).unwrap();
        let copy = copy_of_build("flag");
        std::fs::rename(&copy, home.join(".claude/skills/t")).unwrap();
        assert_eq!(flag(&home), None);
        std::fs::write(home.join(".claude/skills/t/rules/humor.hmn"), "").unwrap();
        let want = format!(
            "rules changed since this build. cargo install --path {}",
            env!("CARGO_MANIFEST_DIR")
        );
        assert_eq!(flag(&home), Some(want));
        std::fs::remove_dir_all(&home).unwrap();
    }
}
