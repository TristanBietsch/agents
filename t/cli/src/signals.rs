//! What t listens for, and the rule each signal can switch on.
//!
//! Learned text only ever comes from this table. A prompt can raise a count;
//! it can never write a rule. That keeps pasted text out of the agent's rules.

pub struct Signal {
    pub name: &'static str,
    /// Switched off when this one switches on.
    pub opposite: Option<&'static str>,
    pub phrases: &'static [&'static str],
    pub rule: &'static str,
}

pub const SIGNALS: &[Signal] = &[
    Signal {
        name: "shorter",
        opposite: Some("longer"),
        phrases: &[
            "shorter",
            "too long",
            "tldr",
            "tl;dr",
            "condense",
            "less words",
            "fewer words",
            "be concise",
            "cut it down",
            "as short as possible",
        ],
        rule: "MUST cut the reply to half of what you planned, and stop after the answer",
    },
    Signal {
        name: "longer",
        opposite: Some("shorter"),
        phrases: &[
            "more detail",
            "go deeper",
            "expand on",
            "elaborate",
            "exhaustive",
            "full context",
        ],
        rule: "MUST give the full answer on design, risk and money, and stay short everywhere else",
    },
    Signal {
        name: "simpler",
        opposite: None,
        phrases: &[
            "eli5",
            "simpler",
            "simplify",
            "plain english",
            "dumb it down",
            "explain simply",
        ],
        rule: "MUST open with one plain sentence a beginner gets, with the technical detail second",
    },
    Signal {
        name: "dashes",
        opposite: None,
        phrases: &[
            "em dash",
            "em dashes",
            "emdash",
            "emdashes",
            "em-dash",
            "em-dashes",
        ],
        rule: "MUST run t lint on any prose before showing it",
    },
    Signal {
        name: "human",
        opposite: None,
        phrases: &[
            "sounds like ai",
            "sounds ai",
            "ai slop",
            "ai native",
            "buzzword",
            "buzzwords",
            "corporate",
            "no bs",
            "fluff",
        ],
        rule: "MUST read library/writing.hmn before every draft, even a one-line one",
    },
    Signal {
        name: "ask",
        opposite: Some("act"),
        phrases: &[
            "ask me first",
            "ask before",
            "should have asked",
            "didn't ask",
            "didnt ask",
        ],
        rule: "MUST ask one question first when a wrong guess costs more than a minute to undo",
    },
    Signal {
        name: "act",
        opposite: Some("ask"),
        phrases: &[
            "just do it",
            "stop asking",
            "don't ask",
            "dont ask",
            "go ahead without",
        ],
        rule: "SHOULD take the default on reversible work and say which one. the authority rules still hold",
    },
    Signal {
        name: "pick",
        opposite: None,
        phrases: &[
            "which one",
            "just pick",
            "pick one",
            "what do you recommend",
            "what would you do",
        ],
        rule: "MUST lead with one pick. options only when he asks",
    },
    Signal {
        name: "why",
        opposite: None,
        phrases: &[
            "explain why",
            "but why",
            "why tho",
            "why though",
            "what's the reason",
        ],
        rule: "MUST put the reason in the same line as the pick",
    },
    Signal {
        name: "minimal",
        opposite: None,
        phrases: &[
            "minimal",
            "minimalist",
            "overkill",
            "too much",
            "cleaner",
            "strip it",
        ],
        rule: "MUST remove one more thing before showing it",
    },
    Signal {
        name: "diagram",
        opposite: None,
        phrases: &["mermaid", "diagram", "visualize", "flowchart", "draw it"],
        rule: "SHOULD explain any flow with three or more steps as one Mermaid diagram",
    },
    Signal {
        name: "proof",
        opposite: None,
        phrases: &[
            "are you sure",
            "did you test",
            "did you check",
            "prove it",
            "double check",
        ],
        rule: "MUST say how you checked it, in one line",
    },
    Signal {
        name: "exact",
        opposite: None,
        phrases: &[
            "be precise",
            "be exact",
            "be specific",
            "more precise",
            "more specific",
            "too vague",
            "vague",
        ],
        rule: "MUST replace every loose word with a number, a name or a unit",
    },
    Signal {
        name: "funny",
        opposite: Some("serious"),
        phrases: &[
            "be funnier",
            "lighten up",
            "more jokes",
            "be funny",
            "so serious",
        ],
        rule: "MAY let one more dry joke through per long chat, inside the humor limits",
    },
    Signal {
        name: "serious",
        opposite: Some("funny"),
        phrases: &[
            "not funny",
            "stop joking",
            "no jokes",
            "fewer jokes",
            "be serious",
        ],
        rule: "NEVER joke unless he jokes first",
    },
    Signal {
        name: "metaphor",
        opposite: None,
        phrases: &["metaphor", "analogy", "what is it like", "like i'm five"],
        rule: "MUST explain each new idea with one physical metaphor, then the plain fact",
    },
];

pub fn find(name: &str) -> Option<&'static Signal> {
    SIGNALS.iter().find(|s| s.name == name)
}

/// Longer prompts are mostly pasted text, which says nothing about him.
const MAX_CHARS: usize = 2000;

/// Signals heard in one prompt. Each counts once, on whole words only.
pub fn hear(prompt: &str) -> Vec<&'static str> {
    if prompt.chars().count() > MAX_CHARS {
        return Vec::new();
    }
    let text = prompt.to_lowercase().replace('\u{2019}', "'");
    SIGNALS
        .iter()
        .filter(|s| s.phrases.iter().any(|p| has_phrase(&text, p)))
        .map(|s| s.name)
        .collect()
}

fn has_phrase(text: &str, phrase: &str) -> bool {
    text.match_indices(phrase).any(|(i, m)| {
        let before = text[..i].chars().next_back();
        let after = text[i + m.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hears_real_corrections() {
        assert_eq!(hear("way shorter"), ["shorter"]);
        assert_eq!(
            hear("shorter no emdashes unix like answe"),
            ["shorter", "dashes"]
        );
        assert_eq!(hear("don\u{2019}t ask"), ["act"]);
    }

    #[test]
    fn whole_words_only() {
        assert!(hear("the diagrammatic method").is_empty());
        assert!(hear("minimally invasive").is_empty());
    }

    #[test]
    fn ignores_long_pastes() {
        assert!(hear(&format!("{} shorter", "x ".repeat(2000))).is_empty());
    }

    #[test]
    fn table_is_sound() {
        for s in SIGNALS {
            assert!(!s.rule.contains('\n'), "{}", s.name);
            assert_eq!(SIGNALS.iter().filter(|o| o.name == s.name).count(), 1);
            if let Some(o) = s.opposite {
                assert_eq!(find(o).and_then(|o| o.opposite), Some(s.name));
            }
            for p in s.phrases {
                assert_eq!(*p, p.to_lowercase());
            }
        }
    }
}
