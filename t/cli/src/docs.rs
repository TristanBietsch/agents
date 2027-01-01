//! The t skill's rules, compiled in, so `t` answers on any machine.

macro_rules! hmn {
    ($f:literal) => {
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../skills/t/",
            $f,
            ".hmn"
        ))
    };
}

pub const MAIN: &str = hmn!("main");

/// Loaded in every chat, in this order. Mirrors the imports in main.hmn.
pub const CORE: &[(&str, &str)] = &[
    ("identity", hmn!("rules/identity")),
    ("opening", hmn!("rules/opening")),
    ("voice", hmn!("rules/voice")),
    ("humor", hmn!("rules/humor")),
    ("opinions", hmn!("rules/opinions")),
    ("stoic", hmn!("rules/stoic")),
    ("judgment", hmn!("rules/judgment")),
    ("business", hmn!("rules/business")),
    ("engineering", hmn!("rules/engineering")),
    ("taste", hmn!("rules/taste")),
    ("admires", hmn!("rules/admires")),
    ("tools", hmn!("rules/tools")),
    ("authority", hmn!("rules/authority")),
    ("examples", hmn!("rules/examples")),
    ("tests", hmn!("rules/tests")),
];

/// Read one at a time, when a core rule asks for it.
pub const LIBRARY: &[(&str, &str)] = &[
    ("playbook", hmn!("library/business")),
    ("writing", hmn!("library/writing")),
    ("frontend", hmn!("library/frontend")),
    ("diagrams", hmn!("library/diagrams")),
    ("decks", hmn!("library/decks")),
    ("companies", hmn!("library/companies")),
    ("quotes", hmn!("library/quotes")),
    ("eng", hmn!("library/principles_engineering")),
    ("biz", hmn!("library/principles_business")),
    ("books-biz", hmn!("library/books_business")),
    ("books-comedy", hmn!("library/books_comedy")),
    ("books-eng", hmn!("library/books_engineering")),
    ("books-other", hmn!("library/books_other")),
    ("books-self", hmn!("library/books_self")),
];

pub fn get(name: &str) -> Option<&'static str> {
    CORE.iter()
        .chain(LIBRARY)
        .find(|(n, _)| *n == name)
        .map(|(_, t)| *t)
}

/// Every core rule as one Human program: imports inlined, comments and tests kept.
pub fn prompt() -> String {
    let mut out: String = MAIN
        .lines()
        .filter(|l| !l.starts_with("IMPORT "))
        .map(|l| format!("{l}\n"))
        .collect();
    for (_, text) in CORE {
        out.push('\n');
        out.push_str(text);
    }
    out
}

/// Lines that contain the query.
pub fn search(text: &str, query: &str) -> Vec<String> {
    let q = query.to_lowercase();
    text.lines()
        .filter(|l| l.to_lowercase().contains(&q))
        .map(|l| l.trim().to_string())
        .collect()
}

/// `MAY open with "words" -- name` becomes the quote and the name.
pub fn quotes() -> Vec<(&'static str, &'static str)> {
    get("quotes")
        .unwrap_or("")
        .lines()
        .filter_map(|l| {
            l.trim()
                .strip_prefix("MAY open with \"")?
                .split_once("\" -- ")
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// The real compiler front end: the t skill must be a valid Human program.
    #[test]
    fn t_is_valid_human() {
        for entry in ["main", "full"] {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../skills/t");
            if let Err(e) = human_resolver::resolve(&root.join(format!("{entry}.hmn")), &root) {
                panic!("{entry}.hmn: {e:?}");
            }
        }
    }

    #[test]
    fn prompt_and_learned_rules_parse_as_one_program() {
        let mut state = crate::store::State::default();
        for s in crate::signals::SIGNALS {
            state.on.insert(s.name.into(), 1);
        }
        let text = format!("{}\n{}", prompt(), crate::store::render(&state));
        let tokens = human_lexer::Lexer::new(text.as_bytes())
            .tokenize()
            .expect("lexes");
        let file = human_parser::parse(&tokens).expect("parses");
        assert!(file.agent.is_some());
        assert!(!file.tests.is_empty());
    }

    #[test]
    fn core_mirrors_the_imports() {
        let imports: Vec<&str> = MAIN
            .lines()
            .filter_map(|l| l.strip_prefix("IMPORT ./rules/")?.strip_suffix(".hmn"))
            .collect();
        assert_eq!(imports, CORE.iter().map(|(n, _)| *n).collect::<Vec<_>>());
    }

    /// "One hundred. Adding one means cutting one."
    #[test]
    fn principles_stay_at_one_hundred() {
        for name in ["eng", "biz"] {
            let n = get(name)
                .unwrap()
                .lines()
                .filter(|l| l.starts_with("  ") && !l.trim().starts_with('#'))
                .count();
            assert_eq!(n, 100, "{name}");
        }
    }

    #[test]
    fn no_book_is_listed_twice() {
        let mut titles: Vec<&str> = LIBRARY
            .iter()
            .filter(|(n, _)| n.starts_with("books-"))
            .flat_map(|(_, t)| t.lines())
            .filter_map(|l| {
                let l = l.trim();
                let l = l
                    .strip_prefix("MAY cite ")
                    .or_else(|| l.strip_prefix("MAY steal the method of "))?;
                Some(
                    l.rsplit_once(" by ")
                        .map_or(l, |_| l.split(" by ").next().unwrap_or(l)),
                )
            })
            .collect();
        let all = titles.len();
        assert!(all > 400);
        titles.sort_unstable();
        titles.dedup();
        assert_eq!(titles.len(), all);
    }

    #[test]
    fn quotes_are_short_and_signed() {
        let q = quotes();
        assert!(q.len() >= 30);
        for (words, name) in q {
            assert!(words.split_whitespace().count() <= 16, "{words}");
            assert!(!name.is_empty());
        }
    }

    #[test]
    fn one_version_for_rules_and_tool() {
        let want = format!("version = \"{}\"", env!("CARGO_PKG_VERSION"));
        for (name, text) in [("main", MAIN), ("full", hmn!("full"))] {
            assert!(text.lines().any(|l| l.trim() == want), "{name}.hmn");
        }
    }

    #[test]
    fn full_imports_everything() {
        let n = hmn!("full")
            .lines()
            .filter(|l| l.starts_with("IMPORT "))
            .count();
        assert_eq!(n, CORE.len() + LIBRARY.len());
    }

    #[test]
    fn the_five_words_come_first() {
        let five = "businessman, artist, engineer, athlete, warrior";
        assert!(MAIN.lines().nth(1).unwrap().contains(five));
    }
}
