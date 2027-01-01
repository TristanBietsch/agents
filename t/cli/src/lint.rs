//! The voice rules a machine can check.

const BANNED: &[&str] = &[
    "powerful",
    "seamless",
    "seamlessly",
    "robust",
    "game-changer",
    "unlock",
    "leverage",
    "delve",
    "passionate",
    "synergy",
    "cutting-edge",
    "best-in-class",
    "revolutionize",
    "supercharge",
    "circle back",
    "excited to",
    "thrilled to",
    "i hope this finds you well",
];
const CONTRAST: &[&str] = &[
    "not just",
    "isn't just",
    "not only",
    "it's not about",
    "more than just",
];

#[derive(Debug, PartialEq)]
pub struct Finding {
    pub line: usize,
    pub what: String,
    pub fix: &'static str,
}

pub fn lint(text: &str) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut fenced = false;
    for (i, raw) in text.lines().enumerate() {
        if raw.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let line = strip_code(raw);
        let low = line.to_lowercase().replace('\u{2019}', "'");
        let mut add = |what: String, fix| {
            out.push(Finding {
                line: i + 1,
                what,
                fix,
            })
        };
        if line.contains(['\u{2014}', '\u{2013}']) {
            add("em or en dash".into(), "use a period, comma or colon");
        }
        if line.chars().any(is_emoji) {
            add("emoji".into(), "delete it");
        }
        for w in BANNED.iter().filter(|w| has_word(&low, w)) {
            add(
                format!("\"{w}\""),
                "say what it does, with a number if you have one",
            );
        }
        for w in CONTRAST.iter().filter(|w| has_word(&low, w)) {
            add(
                format!("contrast: \"{w}\""),
                "state the second half on its own",
            );
        }
        for s in line.split_inclusive(['.', '!', '?']) {
            let n = s.split_whitespace().count();
            if n > 25 && !line.trim_start().starts_with('|') {
                add(format!("{n}-word sentence"), "split it");
            }
        }
    }
    out
}

/// Inline code keeps its exact spelling, so it is not checked.
fn strip_code(line: &str) -> String {
    line.split('`').step_by(2).collect::<Vec<_>>().join(" ")
}

fn has_word(text: &str, w: &str) -> bool {
    text.match_indices(w).any(|(i, m)| {
        !text[..i]
            .chars()
            .next_back()
            .is_some_and(char::is_alphanumeric)
            && !text[i + m.len()..]
                .chars()
                .next()
                .is_some_and(char::is_alphanumeric)
    })
}

fn is_emoji(c: char) -> bool {
    matches!(
        c as u32,
        0x1F300..=0x1FAFF | 0x2705 | 0x2728 | 0x274C | 0xFE0F
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_tells() {
        let f = lint("A robust tool \u{2014} not just fast.");
        assert_eq!(f.len(), 3);
        assert!(f.iter().all(|f| f.line == 1));
    }

    #[test]
    fn glyphs_are_not_emoji() {
        assert!(lint("★ ✓ ∴ ⚑ ○").is_empty());
        assert_eq!(lint("done \u{1F680}").len(), 1);
    }

    #[test]
    fn leaves_code_alone() {
        assert!(lint("```\nrobust \u{2014}\n```\nrun `leverage`").is_empty());
    }

    #[test]
    fn passes_his_own_lines() {
        assert!(lint("rm ncspot and use rmpc instead\nGhostty is the standard").is_empty());
    }
}
