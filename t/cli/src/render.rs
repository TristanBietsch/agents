//! Views of a rule file, and the check that rules are .hmn only.
//!
//! Human is the only source. md and plain English are rendered here, line by line,
//! from the shapes the rule files use: comments, CONSTRAINTS, FLOW, TEST, AGENT.

use crate::out::{Out, Style};
use std::io;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum View {
    Hmn,
    Md,
    English,
}

impl View {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "hmn" => Some(Self::Hmn),
            "md" => Some(Self::Md),
            "english" => Some(Self::English),
            _ => None,
        }
    }
}

/// Rule keywords, and how plain English says each one.
const RULES: [(&str, &str); 5] = [
    ("MUST", "Always"),
    ("NEVER", "Never"),
    ("SHOULD", "Prefer to"),
    ("AVOID", "Avoid"),
    ("MAY", "May"),
];

#[derive(Clone, Copy, PartialEq)]
enum Block {
    None,
    Rules,
    Flow(usize),
    Test,
    Agent,
}

/// `text` in the view. `Hmn` is the file as is.
pub fn render(text: &str, view: View) -> String {
    if view == View::Hmn {
        return text.into();
    }
    let md = view == View::Md;
    let mut block = Block::None;
    let mut out = String::with_capacity(text.len() + text.len() / 4);
    for line in text.lines() {
        let l = line.trim();
        let (word, rest) = l.split_once(' ').unwrap_or((l, ""));
        let top = !line.starts_with(' ');
        let s = if l.is_empty() {
            String::new()
        } else if let Some(c) = l.strip_prefix('#') {
            c.trim_start().into()
        } else if top && matches!(word, "CONSTRAINTS" | "FLOW" | "AGENT" | "TEST") {
            block = match word {
                "FLOW" => Block::Flow(0),
                "TEST" => Block::Test,
                "AGENT" => Block::Agent,
                _ => Block::Rules,
            };
            let name = if word == "TEST" { "test" } else { rest };
            if md {
                format!("## {name}")
            } else {
                title(name)
            }
        } else if let Some((_, plain)) = RULES.iter().find(|(k, _)| *k == word) {
            if md {
                format!("- **{word}** {rest}")
            } else {
                sentence(&format!("{plain} {rest}"))
            }
        } else if let Block::Flow(n) = block {
            block = Block::Flow(n + 1);
            if md {
                format!("{}. {l}", n + 1)
            } else {
                format!("{}. {}", n + 1, sentence(l))
            }
        } else if block == Block::Test && matches!(word, "INPUT" | "EXPECT") {
            test_line(word, rest, md)
        } else if block == Block::Agent
            && let Some((k, v)) = l.split_once(" = ")
        {
            let v = v.trim_matches('"');
            if md {
                format!("- **{k}**: {v}")
            } else {
                format!("{}: {v}", title(k))
            }
        } else {
            l.into()
        };
        out.push_str(&s);
        out.push('\n');
    }
    out
}

/// `cli_look` becomes `Cli look`.
fn title(name: &str) -> String {
    cap(&name.replace('_', " "))
}

fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// A capital first letter and an end mark.
fn sentence(s: &str) -> String {
    let mut s = cap(s.trim());
    if !s.ends_with(['.', '?', '!']) {
        s.push('.');
    }
    s
}

/// `EXPECT NOT CONTAINS "x"` and friends. INPUT is the question asked.
fn test_line(word: &str, rest: &str, md: bool) -> String {
    let (ops, arg) = rest.split_once('"').map_or((rest, ""), |(o, a)| (o, a));
    let arg = if arg.is_empty() {
        String::new()
    } else {
        format!("\"{arg}")
    };
    let ops = ops.trim();
    if md {
        let ops = ops.to_lowercase();
        let ops = if ops.is_empty() {
            String::new()
        } else {
            format!("{ops} ")
        };
        return format!("- **{}** {ops}{arg}", word.to_lowercase());
    }
    let verb = match (word, ops) {
        ("INPUT", _) => "Asked",
        (_, "CONTAINS") => "The answer contains",
        (_, "NOT CONTAINS") => "The answer does not contain",
        (_, "MATCHES") => "The answer matches",
        (_, "NOT MATCHES") => "The answer does not match",
        _ => "The answer is checked by",
    };
    format!("{verb} {arg}.")
}

/// Files allowed in the skill besides `.hmn`, at its root.
const ALLOWED: [&str; 3] = ["SKILL.md", "README.md", "refine.html"];

/// Rule files that are not `.hmn`, as paths under `root`, sorted, and the `.hmn` count.
pub fn strays(root: &Path) -> io::Result<(Vec<String>, usize)> {
    let mut stray = Vec::new();
    let mut hmn = 0;
    let mut todo = vec![root.to_path_buf()];
    while let Some(dir) = todo.pop() {
        let entries = std::fs::read_dir(&dir).map_err(|e| {
            let shown = crate::refine::clean(&dir.display().to_string());
            io::Error::new(e.kind(), format!("{shown}: {e}. Check the path"))
        })?;
        for e in entries {
            let e = e?;
            let name = e.file_name().to_string_lossy().into_owned();
            // shortcut: dot files (.DS_Store) are skipped. No agent loads them as rules.
            if name.starts_with('.') {
                continue;
            }
            let rel = e
                .path()
                .strip_prefix(root)
                .map_or(name.clone(), |p| p.to_string_lossy().replace('\\', "/"));
            // file_type does not follow links, so a linked folder can't loop the walk.
            if e.file_type()?.is_dir() {
                if rel != "starter" {
                    todo.push(e.path());
                }
            } else if name.ends_with(".hmn") {
                hmn += 1;
            } else if !ALLOWED.contains(&rel.as_str()) {
                // a crafted file name must not send escape codes to the terminal
                stray.push(crate::refine::clean(&rel));
            }
        }
    }
    stray.sort();
    Ok((stray, hmn))
}

/// Cut to the terminal width. A pipe gets the whole line.
pub fn cut(out: &Out, line: &str) -> String {
    if out.text() {
        out.fit(line)
    } else {
        line.into()
    }
}

/// `t check [folder]`: one row per rule file that is not `.hmn`, then a count on stderr.
pub fn check(out: &Out, root: &Path) -> io::Result<bool> {
    let (stray, hmn) = strays(root)?;
    let mut s = String::new();
    if stray.is_empty() {
        let rest = cut(out, &format!("  {hmn} rule files are .hmn"));
        s.push_str(&format!(
            "{} {}\n",
            out.mark(Style::Done),
            rest.trim_start()
        ));
    }
    for f in &stray {
        // 2 cells: glyph, space.
        let rest = cut(
            out,
            &format!("  {f}  not .hmn. Move the rule into a .hmn file"),
        );
        s.push_str(&format!(
            "{} {}\n",
            out.mark(Style::Failed),
            rest.trim_start()
        ));
    }
    crate::print(&s)?;
    if !stray.is_empty() {
        let n = stray.len();
        let what = if n == 1 { "file is" } else { "files are" };
        eprintln!("t: {n} {what} not .hmn");
    }
    Ok(stray.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::docs;

    const KEYWORDS: [&str; 15] = [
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
        "NOT",
        "CONTAINS",
        "MATCHES",
    ];

    fn leftover(text: &str) -> Option<&str> {
        text.lines().find(|l| {
            let mut w = l.split_whitespace();
            w.next().is_some_and(|w| KEYWORDS.contains(&w))
                || l.contains("**") && !l.starts_with("- **")
        })
    }

    #[test]
    fn stray_names_drop_control_characters() {
        let d = std::env::temp_dir().join(format!("t-strays-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        // ESC built from its code: escape literals are allowed only in out.rs
        let name = format!("a{}[31m\x07.md", char::from(27));
        std::fs::write(d.join(name), "").unwrap();
        let (stray, _) = strays(&d).unwrap();
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(stray, ["a[31m.md"]);
    }

    #[test]
    fn every_file_renders_in_both_views() {
        let mut all = crate::store::State::default();
        for s in crate::signals::SIGNALS {
            all.on.insert(s.name.into(), 1);
        }
        let prompt = format!("{}\n{}", docs::prompt(), crate::store::render(&all));
        let files = docs::CORE
            .iter()
            .chain(docs::LIBRARY)
            .map(|(n, t)| (*n, *t))
            .chain([("prompt", prompt.as_str())]);
        for (name, text) in files {
            assert_eq!(render(text, View::Hmn), text, "{name}");
            for view in [View::Md, View::English] {
                let r = render(text, view);
                assert_eq!(leftover(&r), None, "{name} {view:?}");
                assert_eq!(r.lines().count(), text.lines().count(), "{name} {view:?}");
                assert!(
                    !r.lines()
                        .any(|l| l.starts_with('#') && !l.starts_with("## "))
                );
            }
        }
    }

    const SHAPES: &str = "\
# how he thinks

FLOW think
  write the goal in one line
  remove a part

CONSTRAINTS cli_look
  # the look
  MUST follow the rex CLI, the canonical source
  NEVER give t a frontend.
  SHOULD put fit first
  AVOID hype
  MAY cite Dune by Frank Herbert

TEST
  INPUT \"redis or postgres?\"
  EXPECT CONTAINS \"postgres\"
  EXPECT NOT MATCHES \"(ha|xd)$\"

AGENT t
  is = \"businessman, artist\"
";

    #[test]
    fn md_view() {
        assert_eq!(
            render(SHAPES, View::Md),
            "\
how he thinks

## think
1. write the goal in one line
2. remove a part

## cli_look
the look
- **MUST** follow the rex CLI, the canonical source
- **NEVER** give t a frontend.
- **SHOULD** put fit first
- **AVOID** hype
- **MAY** cite Dune by Frank Herbert

## test
- **input** \"redis or postgres?\"
- **expect** contains \"postgres\"
- **expect** not matches \"(ha|xd)$\"

## t
- **is**: businessman, artist
"
        );
    }

    #[test]
    fn english_view() {
        assert_eq!(
            render(SHAPES, View::English),
            "\
how he thinks

Think
1. Write the goal in one line.
2. Remove a part.

Cli look
the look
Always follow the rex CLI, the canonical source.
Never give t a frontend.
Prefer to put fit first.
Avoid hype.
May cite Dune by Frank Herbert.

Test
Asked \"redis or postgres?\".
The answer contains \"postgres\".
The answer does not match \"(ha|xd)$\".

T
Is: businessman, artist
"
        );
    }

    #[test]
    fn views_parse() {
        assert_eq!(View::parse("md"), Some(View::Md));
        assert_eq!(View::parse("english"), Some(View::English));
        assert_eq!(View::parse("hmn"), Some(View::Hmn));
        assert_eq!(View::parse("Markdown"), None);
    }
}
