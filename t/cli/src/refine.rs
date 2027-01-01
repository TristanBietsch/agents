//! Refinement answers. The questions come from `refine.html`, compiled in, so the page
//! stays their only copy. Import, export and report share one store:
//! `<state>/refine/answers.json`, in the page's shape. Nothing here writes a rule:
//! `t refine report` is for an agent to read, propose `.hmn` edits, and let him approve them.

use crate::out::{Out, Style};
use crate::store::Store;
use crate::{print, usage};
use serde_json::{Value, json};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const PAGE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../skills/t/refine.html"
));

/// An import file holds at most this many bytes.
const MAX: usize = 256 * 1024;
/// `created` of an empty store: an all-null file changes nothing, so its time never matters.
const NEVER: &str = "1970-01-01T00:00:00.000Z";
const HINT: &str = "Use the file the page saved";

/// The page's sections in order, with the rule file each one's answers map to.
pub const SECTIONS: [(&str, &str); 9] = [
    ("identity", "rules/identity.hmn"),
    ("voice", "rules/voice.hmn"),
    ("humor", "rules/humor.hmn"),
    ("decisions", "rules/judgment.hmn"),
    ("evidence", "rules/judgment.hmn"),
    ("engineering", "rules/engineering.hmn"),
    ("boundaries", "rules/authority.hmn"),
    ("taste", "rules/taste.hmn"),
    ("workflow", "rules/tools.hmn"),
];

#[derive(Debug)]
pub struct Question {
    pub id: u64,
    pub section: &'static str,
    /// `yes/no` or `1-5`, as the page writes it.
    pub kind: &'static str,
    pub text: String,
    /// `1 = never, 5 = every reply` on a 1-5 question.
    pub scale: Option<String>,
}

/// One stored answer. Strings are free of control characters.
#[derive(Clone, Debug, PartialEq)]
struct Answer {
    id: u64,
    section: String,
    kind: String,
    question: String,
    answer: String,
    /// Normalized to `YYYY-MM-DDTHH:MM:SS.sssZ`, so text order is time order.
    created: String,
}

/// Every `<fieldset>` on the page, in order. Panics only if the page breaks; a test guards it.
pub fn questions() -> Vec<Question> {
    PAGE.split("<fieldset ")
        .skip(1)
        .map(|f| fieldset(f).expect("refine.html: a fieldset t can't read"))
        .collect()
}

fn fieldset(f: &'static str) -> Option<Question> {
    let section = between(f, "data-section=\"", "\"")?;
    let kind = match between(f, "data-kind=\"", "\"")? {
        "yn" => "yes/no",
        "s" => "1-5",
        _ => return None,
    };
    // The page writes `question` as the legend's text without its "12. ".
    let (n, text) = between(f, "<legend>", "</legend>")?.split_once(". ")?;
    let scale = match kind {
        "1-5" => Some(decode(between(f, "<p>", "</p>")?)),
        _ => None,
    };
    Some(Question {
        id: n.parse().ok()?,
        section,
        kind,
        text: decode(text),
        scale,
    })
}

fn between<'a>(s: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let rest = &s[s.find(start)? + start.len()..];
    Some(&rest[..rest.find(end)?])
}

/// The entities an HTML escaper writes, as the browser's `textContent` reads them.
fn decode(s: &str) -> String {
    s.replace("&#x27;", "'")
        .replace("&#39;", "'")
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// Control characters dropped, so a crafted file can't send escape codes to the terminal.
pub fn clean(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).collect()
}

/// The page's `toISOString()`, with or without milliseconds, normalized to milliseconds.
fn iso(s: &str) -> Option<String> {
    let full = match s.len() {
        _ if !s.is_ascii() => return None,
        20 => format!("{}.000Z", &s[..19]),
        24 => s.to_string(),
        _ => return None,
    };
    let fits = full
        .bytes()
        .zip("dddd-dd-ddTdd:dd:dd.dddZ".bytes())
        .all(|(c, p)| {
            if p == b'd' {
                c.is_ascii_digit()
            } else {
                c == p
            }
        });
    fits.then_some(full)
}

fn current<'q>(qs: &'q [Question], a: &Answer) -> Option<&'q Question> {
    qs.iter().find(|q| q.id == a.id && q.text == a.question)
}

/// A page file's answers, checked, nulls left out. Any bad answer fails the whole file.
fn parse(raw: &str, qs: &[Question]) -> Result<Vec<Answer>, String> {
    let v: Value = serde_json::from_str(raw).map_err(|_| format!("not JSON. {HINT}"))?;
    let created = v["created"]
        .as_str()
        .and_then(iso)
        .ok_or(format!("no \"created\" time. {HINT}"))?;
    let list = v["answers"]
        .as_array()
        .ok_or(format!("no \"answers\" list. {HINT}"))?;
    let mut out = Vec::new();
    for a in list {
        let id = a["id"]
            .as_u64()
            .filter(|&i| i > 0)
            .ok_or(format!("an answer has no id. {HINT}"))?;
        let question = a["question"]
            .as_str()
            .ok_or(format!("answer {id} has no question. {HINT}"))?;
        if a["answer"].is_null() {
            continue;
        }
        let now = qs.iter().find(|q| q.id == id && q.text == question);
        let kind = now.map_or_else(|| a["kind"].as_str().unwrap_or(""), |q| q.kind);
        let value = a["answer"].as_str().unwrap_or("");
        let fits = match kind {
            "yes/no" => matches!(value, "yes" | "no"),
            "1-5" => matches!(value, "1" | "2" | "3" | "4" | "5"),
            _ => {
                let k = clean(&a["kind"].to_string());
                return Err(format!("answer {id} has kind {k}. Use yes/no or 1-5"));
            }
        };
        if !fits {
            let shown: String = clean(&a["answer"].to_string()).chars().take(40).collect();
            let fix = if kind == "yes/no" {
                "Use yes or no"
            } else {
                "Use 1 to 5"
            };
            return Err(format!("answer {id} is {shown}. {fix}"));
        }
        let created = match a.get("created") {
            None => created.clone(),
            Some(c) => c
                .as_str()
                .and_then(iso)
                .ok_or(format!("answer {id} has a bad \"created\" time. {HINT}"))?,
        };
        out.push(Answer {
            id,
            section: now.map_or_else(
                || clean(a["section"].as_str().unwrap_or("")),
                |q| q.section.into(),
            ),
            kind: kind.into(),
            question: now.map_or_else(|| clean(question), |q| q.text.clone()),
            answer: value.into(),
            created,
        });
    }
    Ok(out)
}

/// Newest `created` wins per question. A null never reaches here, so it never clears one.
fn merge(stored: &mut Vec<Answer>, new: Vec<Answer>) {
    for a in new {
        match stored
            .iter_mut()
            .find(|s| s.id == a.id && s.question == a.question)
        {
            Some(s) if s.created > a.created => {}
            Some(s) => *s = a,
            None => stored.push(a),
        }
    }
    stored.sort_by(|a, b| (a.id, &a.question).cmp(&(b.id, &b.question)));
}

/// The page's file shape. `created` per answer keeps "newest wins" exact on a re-import.
fn file(entries: Vec<Value>, answers: &[Answer]) -> String {
    let created = answers
        .iter()
        .map(|a| a.created.as_str())
        .max()
        .unwrap_or(NEVER);
    let v = json!({ "created": created, "answers": entries });
    format!("{}\n", serde_json::to_string_pretty(&v).unwrap_or_default())
}

fn entry(a: &Answer) -> Value {
    json!({ "id": a.id, "section": a.section, "kind": a.kind, "question": a.question,
            "answer": a.answer, "created": a.created })
}

/// Up to MAX bytes of a file; more is an error.
fn read_capped(path: &Path, shown: &str) -> io::Result<String> {
    let f = fs::File::open(path)
        .map_err(|e| io::Error::other(format!("{shown}: {e}. Check the path")))?;
    let mut raw = Vec::new();
    f.take(MAX as u64 + 1).read_to_end(&mut raw)?;
    if raw.len() > MAX {
        return Err(io::Error::other(format!("{shown}: over 256 KB. {HINT}")));
    }
    String::from_utf8(raw).map_err(|_| io::Error::other(format!("{shown}: not JSON. {HINT}")))
}

fn load(store: &Path, qs: &[Question]) -> io::Result<Vec<Answer>> {
    let shown = clean(&store.display().to_string());
    if !store.exists() {
        return Ok(Vec::new());
    }
    let raw = read_capped(store, &shown)?;
    parse(&raw, qs).map_err(|e| io::Error::other(format!("{shown}: {e}, or delete it")))
}

/// Temp file, then rename, so a reader never sees half a file.
fn save(store: &Path, answers: &[Answer]) -> io::Result<()> {
    let dir = store.parent().unwrap_or(Path::new("."));
    let fail = |e: io::Error| {
        let p = clean(&dir.display().to_string());
        io::Error::other(format!("{p}: {e}. Set T_STATE to a folder you own"))
    };
    fs::create_dir_all(dir).map_err(fail)?;
    let tmp = dir.join(format!(".answers.{}", std::process::id()));
    fs::write(&tmp, file(answers.iter().map(entry).collect(), answers)).map_err(fail)?;
    fs::rename(tmp, store).map_err(fail)
}

/// The refine folder sits next to learned.hmn in the state folder.
fn store_path() -> io::Result<PathBuf> {
    Ok(Store::open()?
        .learned_path()
        .with_file_name("refine")
        .join("answers.json"))
}

/// The `refine` row of NEEDS YOU: stored answers whose question changed. None on any error:
/// bare `t` never fails over the refine store.
pub fn needs() -> Option<String> {
    let qs = questions();
    let answers = load(&store_path().ok()?, &qs).ok()?;
    let n = answers.iter().filter(|a| current(&qs, a).is_none()).count();
    let what = if n == 1 { "answer is" } else { "answers are" };
    (n > 0).then(|| format!("{n} {what} stale: the question changed. t refine report lists them"))
}

pub fn run(out: &Out, args: &[&str]) -> io::Result<ExitCode> {
    let qs = questions();
    let store = store_path()?;
    match args {
        [] => print(&status(out, &qs, &load(&store, &qs)?, &home(&store)))?,
        ["import", path] => {
            let shown = clean(path);
            let new = parse(&read_capped(Path::new(path), &shown)?, &qs)
                .map_err(|e| io::Error::other(format!("{shown}: {e}")))?;
            let mut stored = load(&store, &qs)?;
            let (fresh, stale): (Vec<&Answer>, Vec<&Answer>) =
                new.iter().partition(|a| current(&qs, a).is_some());
            let (fresh, stale) = (fresh.len(), stale.len());
            merge(&mut stored, new);
            save(&store, &stored)?;
            let done = stored.iter().filter(|a| current(&qs, a).is_some()).count();
            print(&imported(out, fresh, stale, qs.len() - done))?;
        }
        ["export"] => {
            let stored = load(&store, &qs)?;
            let entries = qs
                .iter()
                .map(|q| {
                    let a = stored.iter().find(|a| a.id == q.id && a.question == q.text);
                    let mut e = json!({ "id": q.id, "section": q.section, "kind": q.kind,
                                        "question": q.text, "answer": null });
                    if let Some(a) = a {
                        e = entry(a);
                    }
                    e
                })
                .collect();
            print(&file(entries, &stored))?;
        }
        ["report"] => print(&report(&qs, &load(&store, &qs)?))?,
        _ => {
            return Err(usage(format!(
                "unknown command \"refine {}\". Run: t --help",
                clean(&args.join(" "))
            )));
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// The store's folder, `~` for HOME.
fn home(store: &Path) -> String {
    let dir = store.parent().unwrap_or(store);
    let full = dir.display().to_string();
    let short = std::env::var("HOME")
        .ok()
        .filter(|h| !h.is_empty())
        .and_then(|h| full.strip_prefix(&h).map(|r| format!("~{r}")))
        .filter(|s| s == "~" || s.starts_with("~/"));
    clean(&short.unwrap_or(full))
}

fn imported(out: &Out, fresh: usize, stale: usize, open: usize) -> String {
    let line = format!("imported {fresh} · {stale} stale · {open} open");
    if !out.text() {
        return format!("{line}\n");
    }
    let line = warn_stale(out, &out.fit(&format!("  {line}")), stale);
    format!("{} {}\n", out.mark(Style::Done), line.trim_start())
}

/// The stale count in the warning color, once the line is cut to the width.
fn warn_stale(out: &Out, line: &str, stale: usize) -> String {
    let s = format!("{stale} stale");
    if stale == 0 || !line.contains(&s) {
        return line.into();
    }
    line.replacen(&s, &out.paint(Style::Warn, &s), 1)
}

/// `t refine --json`: the same counts as `t refine`, with the store's full path.
pub fn json() -> io::Result<serde_json::Value> {
    let qs = questions();
    let store = store_path()?;
    let answers = load(&store, &qs)?;
    let done = |q: &&Question| answers.iter().any(|a| a.id == q.id && a.question == q.text);
    let sections: Vec<serde_json::Value> = SECTIONS
        .iter()
        .map(|(name, _)| {
            let all: Vec<&Question> = qs.iter().filter(|q| q.section == *name).collect();
            json!({ "name": name, "answered": all.iter().filter(|q| done(q)).count(),
                    "total": all.len() })
        })
        .collect();
    let dir = store.parent().unwrap_or(&store);
    Ok(json!({
        "answered": qs.iter().filter(done).count(),
        "total": qs.len(),
        "stale": answers.iter().filter(|a| current(&qs, a).is_none()).count(),
        "stored": dir.display().to_string(),
        "sections": sections,
    }))
}

/// `t refine`: answered per section, stale count, and where the store is.
fn status(out: &Out, qs: &[Question], answers: &[Answer], at: &str) -> String {
    let done = |q: &&Question| answers.iter().any(|a| a.id == q.id && a.question == q.text);
    let stale = answers.iter().filter(|a| current(qs, a).is_none()).count();
    let head = format!(
        "refine  {} of {} · {stale} stale · stored in {at}",
        qs.iter().filter(done).count(),
        qs.len()
    );
    let mut s = if out.text() {
        warn_stale(out, &out.fit(&head), stale)
    } else {
        head
    };
    s.push_str("\n\n");
    for (name, _) in SECTIONS {
        let all: Vec<&Question> = qs.iter().filter(|q| q.section == name).collect();
        let n = all.iter().filter(|q| done(q)).count();
        let count = format!("{n}/{}", all.len());
        s.push_str(&format!("  {name:<13}{count:>5}"));
        if out.text() && n == all.len() {
            s.push_str(&format!("  {}", out.mark(Style::Done)));
        }
        s.push('\n');
    }
    s
}

/// `t refine report`: plain in every mode, for an agent to read.
fn report(qs: &[Question], answers: &[Answer]) -> String {
    let mut s = String::from(
        "# t refine report. answers only: nothing here changes a rule.\n\
         # read each section with its rule file, propose .hmn edits, and let him approve them.\n",
    );
    for (name, rules) in SECTIONS {
        let all: Vec<&Question> = qs.iter().filter(|q| q.section == name).collect();
        let rows: Vec<String> = all
            .iter()
            .filter_map(|q| {
                let a = answers
                    .iter()
                    .find(|a| a.id == q.id && a.question == q.text)?;
                let scale = q
                    .scale
                    .as_ref()
                    .map(|l| format!(" ({l})"))
                    .unwrap_or_default();
                Some(format!("  {:<4} {:<4} {}{scale}\n", q.id, a.answer, q.text))
            })
            .collect();
        s.push_str(&format!(
            "\n{name}  {rules}  {}/{}\n",
            rows.len(),
            all.len()
        ));
        s.push_str(&rows.concat());
    }
    let stale: Vec<&Answer> = answers
        .iter()
        .filter(|a| current(qs, a).is_none())
        .collect();
    if !stale.is_empty() {
        s.push_str("\nstale  not applied, the question changed since\n");
        for a in stale {
            s.push_str(&format!("  {:<4} {:<4} {}\n", a.id, a.answer, a.question));
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn out(tty: bool, vars: &[(&str, &str)]) -> Out {
        let map: HashMap<String, String> = vars
            .iter()
            .map(|(k, v)| ((*k).into(), (*v).into()))
            .collect();
        Out::new(tty, &|k| map.get(k).cloned().filter(|v| !v.is_empty()))
    }

    fn ans(id: u64, question: &str, answer: &str, created: &str) -> Answer {
        Answer {
            id,
            section: "identity".into(),
            kind: "yes/no".into(),
            question: question.into(),
            answer: answer.into(),
            created: created.into(),
        }
    }

    fn page_file(answers: &[(u64, &str)]) -> String {
        let qs = questions();
        let list: Vec<Value> = qs
            .iter()
            .map(|q| {
                let a = answers.iter().find(|(i, _)| *i == q.id).map(|(_, a)| *a);
                json!({"id": q.id, "section": q.section, "kind": q.kind, "question": q.text, "answer": a})
            })
            .collect();
        json!({"created": "2026-12-29T10:00:00.000Z", "answers": list}).to_string()
    }

    #[test]
    fn the_page_has_100_questions_in_its_sections() {
        let qs = questions();
        assert_eq!(qs.len(), 100);
        assert_eq!(qs.len(), PAGE.matches("<fieldset").count());
        // The page numbers its answers by position; so must the legends.
        assert!(qs.iter().enumerate().all(|(i, q)| q.id == i as u64 + 1));
        let count = |s: &str| qs.iter().filter(|q| q.section == s).count();
        let counts: Vec<usize> = SECTIONS.iter().map(|(s, _)| count(s)).collect();
        assert_eq!(counts, [10, 14, 12, 12, 10, 12, 10, 10, 10]);
        let mut texts: Vec<&str> = qs.iter().map(|q| q.text.as_str()).collect();
        texts.sort_unstable();
        texts.dedup();
        assert_eq!(texts.len(), 100);
        for q in &qs {
            assert!(!q.text.contains("&#") && !q.text.contains('<'), "{}", q.id);
            assert_eq!(q.kind == "1-5", q.scale.is_some(), "{}", q.id);
            if let Some(l) = &q.scale {
                assert!(l.starts_with("1 = ") && l.contains(", 5 = "), "{l}");
            }
        }
        assert_eq!(
            qs[2].text,
            "How equal should business and engineering weigh in t's calls?"
        );
        assert_eq!(
            qs[10].scale.as_deref(),
            Some("1 = full explanation, 5 = fewest words possible")
        );
        // Every rule file a section maps to is a real core file.
        for (_, f) in SECTIONS {
            let name = f.trim_start_matches("rules/").trim_end_matches(".hmn");
            assert!(crate::docs::get(name).is_some(), "{f}");
        }
    }

    #[test]
    fn a_bad_answer_fails_the_whole_file() {
        let qs = questions();
        assert_eq!(
            parse(&page_file(&[(1, "yes"), (2, "4")]), &qs)
                .unwrap()
                .len(),
            2
        );
        assert_eq!(
            parse(&page_file(&[(1, "yes"), (12, "maybe")]), &qs),
            Err("answer 12 is \"maybe\". Use yes or no".into())
        );
        assert_eq!(
            parse(&page_file(&[(2, "0")]), &qs),
            Err("answer 2 is \"0\". Use 1 to 5".into())
        );
        let long = "x".repeat(500);
        let e = parse(&page_file(&[(1, &long)]), &qs).unwrap_err();
        assert!(e.len() < 80, "{e}");
    }

    #[test]
    fn stale_answers_keep_their_own_kind_and_lose_control_characters() {
        let qs = questions();
        let raw = json!({"created": "2026-12-29T10:00:00Z", "answers": [
            {"id": 5, "section": "x\u{9b}y", "kind": "yes/no", "question": "old\u{7f} words\n", "answer": "no"},
            {"id": 6, "section": "x", "kind": "1-5", "question": "older", "answer": "yes"},
        ]})
        .to_string();
        assert_eq!(
            parse(&raw, &qs),
            Err("answer 6 is \"yes\". Use 1 to 5".into())
        );
        let raw = raw.replace("\"answer\":\"yes\"", "\"answer\":\"2\"");
        let got = parse(&raw, &qs).unwrap();
        assert_eq!(got[0].question, "old words");
        assert_eq!(got[0].section, "xy");
        assert_eq!(got[0].created, "2026-12-29T10:00:00.000Z");
        assert!(got.iter().all(|a| current(&qs, a).is_none()));
        let raw = json!({"created": "2026-12-29T10:00:00Z", "answers": [
            {"id": 5, "kind": "free", "question": "q", "answer": "x"}]})
        .to_string();
        assert_eq!(
            parse(&raw, &qs),
            Err("answer 5 has kind \"free\". Use yes/no or 1-5".into())
        );
    }

    #[test]
    fn null_never_clears_and_newest_wins() {
        let mut s = vec![ans(1, "q", "yes", "2026-12-29T10:00:00.000Z")];
        merge(&mut s, vec![ans(1, "q", "no", "2026-12-28T10:00:00.000Z")]);
        assert_eq!(s[0].answer, "yes");
        merge(&mut s, vec![ans(1, "q", "no", "2026-12-29T10:00:00.001Z")]);
        assert_eq!(s[0].answer, "no");
        // A reworded question is its own entry, never applied over the current one.
        merge(
            &mut s,
            vec![ans(1, "q2", "yes", "2027-01-01T00:00:00.000Z")],
        );
        assert_eq!((s.len(), s[0].answer.as_str()), (2, "no"));
        // Nulls are dropped by parse, so merge never sees one.
        let qs = questions();
        assert!(parse(&page_file(&[]), &qs).unwrap().is_empty());
        assert_eq!(
            iso("2026-12-29T10:00:00Z").as_deref(),
            Some("2026-12-29T10:00:00.000Z")
        );
        assert_eq!(iso("2026-12-29 10:00:00Z"), None);
        assert_eq!(iso("yesterday"), None);
    }

    #[test]
    fn status_on_a_terminal_at_each_width() {
        let qs = questions();
        let mut a: Vec<Answer> = qs
            .iter()
            .filter(|q| q.section == "identity")
            .map(|q| {
                ans(
                    q.id,
                    &q.text,
                    if q.kind == "yes/no" { "yes" } else { "3" },
                    NEVER,
                )
            })
            .collect();
        a.push(ans(11, "old words", "2", NEVER));
        let at = "~/.local/state/t/refine";
        let piped = status(&out(false, &[]), &qs, &a, at);
        assert!(piped.starts_with(
            "refine  10 of 100 · 1 stale · stored in ~/.local/state/t/refine\n\n  identity     10/10\n  voice         0/14\n"
        ));
        assert!(!piped.contains('\u{2713}'));
        for cols in ["120", "80", "50"] {
            for extra in [&[][..], &[("NO_COLOR", "1")], &[("T_ASCII", "1")]] {
                let mut vars = vec![("COLUMNS", cols), ("COLORTERM", "truecolor")];
                vars.extend_from_slice(extra);
                let o = out(true, &vars);
                let s = status(&o, &qs, &a, at);
                let plain = strip(&s);
                let w: usize = cols.parse().unwrap();
                assert!(
                    plain.lines().all(|l| l.chars().count() <= w),
                    "{cols} {extra:?}\n{plain}"
                );
                let done = if extra.contains(&("T_ASCII", "1")) {
                    "v"
                } else {
                    "\u{2713}"
                };
                assert!(
                    plain.contains(&format!("  identity     10/10  {done}\n")),
                    "{plain}"
                );
                assert!(plain.contains("  voice         0/14\n"));
                // Color only with color on; the glyph stays either way.
                assert_eq!(
                    s.contains("38;2;"),
                    extra != [("NO_COLOR", "1")],
                    "{extra:?}"
                );
            }
        }
        let o = out(true, &[("COLUMNS", "50")]);
        assert!(
            strip(&status(&o, &qs, &a, at))
                .starts_with("refine  10 of 100 · 1 stale · stored in…\n")
        );
        // The stale count is painted as a warning; with none there is nothing to paint.
        let o = out(true, &[("COLORTERM", "truecolor")]);
        assert!(status(&o, &qs, &a, at).contains(&o.paint(Style::Warn, "1 stale")));
        assert_eq!(
            imported(&out(false, &[]), 2, 0, 98),
            "imported 2 · 0 stale · 98 open\n"
        );
        assert_eq!(
            strip(&imported(&out(true, &[("T_ASCII", "1")]), 2, 1, 98)),
            "v imported 2 · 1 stale · 98 open\n"
        );
    }

    #[test]
    fn report_is_plain_and_maps_sections() {
        let qs = questions();
        let a = vec![
            ans(1, &qs[0].text, "yes", NEVER),
            ans(91, &qs[90].text, "no", NEVER),
            ans(3, "gone", "4", NEVER),
        ];
        let r = report(&qs, &a);
        assert!(r.contains(
            "\nidentity  rules/identity.hmn  1/10\n  1    yes  Should t say it is a copy"
        ));
        assert!(
            r.contains("\nworkflow  rules/tools.hmn  1/10\n  91   no   Should every chat open")
        );
        assert!(r.contains("\nhumor  rules/humor.hmn  0/12\n\ndecisions"));
        assert!(
            r.ends_with("\nstale  not applied, the question changed since\n  3    4    gone\n")
        );
    }

    /// Drop SGR: ESC, then everything up to the `m`.
    fn strip(s: &str) -> String {
        let mut out = String::new();
        let mut skip = false;
        for c in s.chars() {
            match c {
                c if c as u32 == 27 => skip = true,
                'm' if skip => skip = false,
                _ if skip => {}
                c => out.push(c),
            }
        }
        out
    }

    /// xorshift64: generated inputs with no new crate, the same every run.
    fn next(s: &mut u64) -> u64 {
        *s ^= *s << 13;
        *s ^= *s >> 7;
        *s ^= *s << 17;
        *s
    }

    fn pick<'a>(s: &mut u64, from: &[&'a str]) -> &'a str {
        from[(next(s) % from.len() as u64) as usize]
    }

    /// Thousands of broken files made from a real one: parse never panics, and what it
    /// accepts is checked: a real answer, no control characters, a normalized time.
    #[test]
    fn fuzzed_files_never_panic() {
        let qs = questions();
        let good: Vec<(u64, &str)> = qs
            .iter()
            .take(12)
            .map(|q| (q.id, if q.kind == "yes/no" { "yes" } else { "3" }))
            .collect();
        let base = page_file(&good);
        assert!(parse(&base, &qs).is_ok());
        let tokens = [
            "null",
            "{",
            "}",
            "[",
            "]",
            "\"",
            ",",
            ":",
            "-1",
            "0",
            "1e999",
            "18446744073709551616",
            "\"yes\"",
            "\"5\"",
            "\"\\u0000\"",
            format!("\"\\u{:04x}[31m\"", 27).leak(),
            "true",
            "\"answers\"",
            "\"created\"",
            "\"id\"",
            "\"kind\"",
            "\"1-5\"",
            "\"2026-12-29T10:00:00Z\"",
            char::from(27).to_string().leak(),
            "\u{e9}",
            "\u{0}",
            "\\",
            "\"\\ud800\"",
        ];
        let mut seed = 0x9e37_79b9_7f4a_7c15;
        let mut accepted = 0;
        for round in 0..4000 {
            let mut s = base.clone().into_bytes();
            for _ in 0..next(&mut seed) % 6 {
                let at = (next(&mut seed) % (s.len() as u64 + 1)) as usize;
                match next(&mut seed) % 4 {
                    0 => s.truncate(at),
                    1 => {
                        let t = pick(&mut seed, &tokens);
                        s.splice(at..at, t.bytes());
                    }
                    2 if at < s.len() => s[at] = next(&mut seed) as u8,
                    _ => {
                        let end = (at + (next(&mut seed) % 40) as usize).min(s.len());
                        s.drain(at..end);
                    }
                }
            }
            let raw = String::from_utf8_lossy(&s);
            let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| parse(&raw, &qs)));
            let Ok(got) = got else {
                panic!("round {round} panicked on {raw}");
            };
            if let Ok(answers) = got {
                accepted += 1;
                for a in answers {
                    assert!(
                        matches!(
                            a.answer.as_str(),
                            "yes" | "no" | "1" | "2" | "3" | "4" | "5"
                        ),
                        "round {round}: {}",
                        a.answer
                    );
                    assert!(!a.question.chars().any(char::is_control), "round {round}");
                    assert!(!a.section.chars().any(char::is_control), "round {round}");
                    assert!(iso(&a.created).is_some(), "round {round}");
                }
            }
        }
        assert!(accepted > 0, "some mutations must still parse");
        assert!(parse(&"[".repeat(100_000), &qs).is_err());
        for _ in 0..1000 {
            let n: Vec<u8> = (0..next(&mut seed) % 300)
                .map(|_| next(&mut seed) as u8)
                .collect();
            let _ = parse(&String::from_utf8_lossy(&n), &qs);
        }
    }
}
