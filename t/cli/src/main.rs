//! t: keeps the t agent in step with how it is actually used.

mod browse;
mod config;
mod docs;
mod json;
mod link;
mod lint;
mod out;
mod refine;
mod render;
mod signals;
mod store;
mod tools;

use out::{Out, Style};
use std::io::{self, IsTerminal, Read, Write};
use std::process::ExitCode;
use store::{DAYS, Event, HITS, Kind, Store};

/// Bare `t` on a terminal fits in this many rows.
const ROWS: usize = 24;

const HELP: &str = "\
t: the t skill's memory for how you like things

  t                    what it learned, and which tools are ready
  t learned            the learned rules, as the agent reads them
  t undo <signal>      remove a rule and never learn it again
  t redo <signal>      let it learn that rule again
  t signals [name]     what it listens for, or one signal in full
  t log [n]            the last n events, newest first (20 without n)
  --json               one JSON document: t, signals, learned, log, find, lint, refine

  t quote              one line to open a chat with
  t link               point every agent on this machine at the t skill
  t lint [file]        check prose against the voice rules (stdin without a file)
  t prompt             every core rule in Human, learned ones included
  t doc                list the rule files
  t doc <name> [word]  print one, or only the lines with a word
  t find <words>       every rule line with all the words, as file:line
  t check [folder]     fail on any rule file that is not .hmn
  --format <view>      hmn, md or english: t doc and t prompt take it

  t note <signal>      count a correction by hand (agents use this)
  t hook               count one prompt: JSON with a \"prompt\" field on stdin

  t refine             answers per section, and where they are stored
  t refine import <f>  check and store the JSON file refine.html saves
  t refine export      the stored answers, as the same JSON
  t refine report      answers by section with the rule file each maps to

  t config             every setting, its value and where it came from
  t config get <key>   one setting
  t config set <k> <v> change one, in config.toml
  t config unset <key> drop one from config.toml

It learns on its own: 3 corrections of one kind in 30 days switch on one rule.
Prompts are never stored, only a time and a signal name.
State: ~/.local/state/t (T_STATE to move it)
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    if args == ["hook"] {
        // Optional never blocks core: a broken hook must not cost him a prompt.
        let _ = hook();
        return ExitCode::SUCCESS;
    }
    if let Some(i) = args.iter().position(|a| *a == "--json") {
        let mut rest = args.clone();
        rest.remove(i);
        return json::main(&rest);
    }
    match run(&args) {
        Ok(code) => code,
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("t: {e}");
            ExitCode::from(if e.kind() == io::ErrorKind::InvalidInput {
                2
            } else {
                1
            })
        }
    }
}

fn run(args: &[&str]) -> io::Result<ExitCode> {
    let out = config::out();
    if let Some(code) = config::dispatch(&out, args)? {
        return Ok(code);
    }
    match args {
        [] if out.text() => status_text(&out)?,
        [] => status()?,
        ["-h" | "--help" | "help"] => print(HELP)?,
        ["-V" | "--version"] => print(concat!("t ", env!("CARGO_PKG_VERSION"), "\n"))?,
        ["learned"] => print(&store::render(&store::replay(&Store::open()?.events()?)))?,
        ["prompt"] => {
            let learned = store::render(&store::replay(&Store::open()?.events()?));
            print(&format!("{}\n{learned}", docs::prompt().trim_end()))?;
        }
        ["link"] => {
            let home =
                std::env::var_os("HOME").ok_or_else(|| io::Error::other("HOME is not set"))?;
            let mut code = ExitCode::SUCCESS;
            for l in link::link(home.as_ref(), &link::source())? {
                match l {
                    link::Link::Made(p) => print(&format!(
                        "{}   {}\n",
                        out.paint(Style::Done, "linked"),
                        p.display()
                    ))?,
                    link::Link::Already(p) => print(&format!(
                        "{}       {}\n",
                        out.paint(Style::Done, "ok"),
                        p.display()
                    ))?,
                    link::Link::Taken(p) => {
                        eprintln!(
                            "t: {} is something else. Move it, then: t link",
                            p.display()
                        );
                        code = ExitCode::FAILURE;
                    }
                }
            }
            return Ok(code);
        }
        ["signals"] if out.text() => {
            let events = Store::open()?.events()?;
            let state = store::replay(&events);
            let counting = store::counting(&events, store::now());
            for s in signals::SIGNALS {
                let phrases = s.phrases.join(", ");
                let style = state_of(&state, &counting, s.name);
                print(&out.row("", style, s.name, &phrases))?;
            }
        }
        ["signals", name] => {
            let sig = signals::find(known(name)?).expect("known signal");
            let events = Store::open()?.events()?;
            print(&signal(&out, sig, &events, store::now()))?;
        }
        ["log"] => print(&log(&out, &Store::open()?.events()?, 20))?,
        ["log", n] => print(&log(&out, &Store::open()?.events()?, count(n)?))?,
        ["signals"] => {
            for s in signals::SIGNALS {
                print(&format!("{:<9} {}\n", s.name, s.phrases.join(", ")))?;
            }
        }
        ["note", name] => {
            for on in
                Store::open()?.record(store::now(), &Kind::Hit, &[known(name)?], Some("note"))?
            {
                print(&format!("on: {on}\n"))?;
            }
        }
        ["undo", name] => {
            Store::open()?.record(store::now(), &Kind::Mute, &[known(name)?], None)?;
            let shown = out.paint(Style::Muted, name);
            print(&format!(
                "off: {shown}. `t redo {name}` lets it learn again\n"
            ))?;
        }
        ["redo", name] => {
            Store::open()?.record(store::now(), &Kind::Unmute, &[known(name)?], None)?;
            print(&format!("listening: {name}\n"))?;
        }
        ["quote"] => {
            let all = docs::quotes();
            let (words, name) = all[usize::try_from(store::micros()).unwrap_or(0) % all.len()];
            print(&format!("\"{words}\" - {name}\n"))?;
        }
        ["find", words @ ..] => return browse::find(&out, words),
        ["doc"] => {
            for (title, list) in [("core", docs::CORE), ("library", docs::LIBRARY)] {
                let names: Vec<&str> = list.iter().map(|(n, _)| *n).collect();
                let title = out.paint(Style::Dim, &format!("{title:<8}"));
                print(&format!("{title} {}\n", names.join(" ")))?;
            }
        }
        ["doc", name] => print(doc(name)?)?,
        ["doc", name, query] => {
            let lines = docs::search(doc(name)?, query);
            if lines.is_empty() {
                eprintln!("t: no \"{query}\" in {name}. Read it all: t doc {name}");
                return Ok(ExitCode::FAILURE);
            }
            print(&format!("{}\n", lines.join("\n")))?;
        }
        ["refine", rest @ ..] => return refine::run(&out, rest),
        ["lint"] | ["lint", _] => {
            let (name, text) = lint_input(args.get(1).copied())?;
            return report(&out, &name, &text);
        }
        _ => {
            return Err(usage(format!(
                "unknown command \"{}\". Run: t --help",
                args.join(" ")
            )));
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn status() -> io::Result<()> {
    let store = Store::open()?;
    let events = store.events()?;
    let state = store::replay(&events);
    let hits = events.iter().filter(|e| e.kind == Kind::Hit).count();
    print(&format!(
        "t  {} on · {} muted · {hits} heard\n\n",
        state.on.len(),
        state.muted.len()
    ))?;
    for s in signals::SIGNALS
        .iter()
        .filter(|s| state.on.contains_key(s.name))
    {
        print(&format!("  ● {:<9} {}\n", s.name, s.rule))?;
    }
    if state.on.is_empty() {
        print(&format!(
            "  ○ nothing learned yet. {HITS} corrections of one kind switch on a rule\n"
        ))?;
    }
    print("\n")?;
    for t in tools::check() {
        print(&format!(
            "  {} {:<9} {}\n",
            if t.ready { "✓" } else { "○" },
            t.name,
            t.detail
        ))?;
    }
    Ok(())
}

/// One row of a section: glyph, name, detail.
type Row = (Style, String, String);

/// Bare `t` on a terminal: the same facts in sections, with state glyphs and color,
/// plus what is counting and what needs him. Never more than `ROWS` rows.
fn status_text(out: &Out) -> io::Result<()> {
    let events = Store::open()?.events()?;
    let tools: Vec<Row> = tools::check()
        .into_iter()
        .map(|t| {
            let style = match (t.ready, t.found) {
                (true, _) => Style::Done,
                (false, true) => Style::Waiting,
                (false, false) => Style::Missing,
            };
            (style, t.name.into(), t.detail)
        })
        .collect();
    print(&status_view(out, &events, store::now(), &tools, &needs()))
}

fn status_view(out: &Out, events: &[Event], now: u64, tools: &[Row], needs: &[Row]) -> String {
    let state = store::replay(events);
    let counting = store::counting(events, now);
    let hits = events.iter().filter(|e| e.kind == Kind::Hit).count();
    let mut s = out.fit(&format!(
        "t  {} on · {} counting · {} muted · {hits} heard",
        state.on.len(),
        counting.len(),
        state.muted.len()
    ));
    s.push_str("\n\n");
    let mut fixed = 2;
    if state.on.is_empty() {
        let hint = format!("nothing learned yet. {HITS} corrections of one kind switch on a rule");
        // 4 cells: indent, glyph, space.
        let rest = out.fit(&format!("    {hint}"));
        s.push_str(&format!(
            "  {} {}\n\n",
            out.mark(Style::Missing),
            rest.trim_start()
        ));
        fixed += 2;
    }
    let learned: Vec<Row> = signals::SIGNALS
        .iter()
        .filter(|g| state.on.contains_key(g.name))
        .map(|g| (Style::On, g.name.into(), g.rule.into()))
        .collect();
    let counting: Vec<Row> = counting
        .iter()
        .map(|(name, n)| {
            let more = match HITS - n {
                1 => format!("one more in {DAYS} days switches it on"),
                k => format!("{} more in {DAYS} days switch it on", words(k)),
            };
            (
                Style::Counting,
                (*name).into(),
                format!("{n}/{HITS} · {more}"),
            )
        })
        .collect();
    let muted: Vec<Row> = state
        .muted
        .iter()
        .map(|name| {
            (
                Style::Muted,
                name.clone(),
                format!("t redo {name} lets it learn again"),
            )
        })
        .collect();
    fixed += 1 + tools.len() + if needs.is_empty() { 0 } else { 2 + needs.len() };

    // Title, rows, blank line. Cut the longest list a row at a time until all of it fits.
    let lists = [
        ("LEARNED", learned, "t learned"),
        ("COUNTING", counting, "t signals"),
        ("MUTED", muted, "t signals"),
    ];
    let mut caps = lists.each_ref().map(|l| l.1.len());
    loop {
        let used: usize = fixed
            + caps
                .iter()
                .filter(|c| **c > 0)
                .map(|c| c + 2)
                .sum::<usize>();
        let longest = (0..caps.len())
            .filter(|i| caps[*i] > 1)
            .max_by_key(|i| caps[*i]);
        match longest {
            Some(i) if used > ROWS => caps[i] -= 1,
            _ => break,
        }
    }
    for ((title, rows, all), cap) in lists.iter().zip(caps) {
        if rows.is_empty() {
            continue;
        }
        s.push_str(&out.title(title, Some(rows.len())));
        let shown = if cap < rows.len() { cap - 1 } else { cap };
        for (style, name, detail) in &rows[..shown] {
            s.push_str(&out.row("  ", Some(*style), name, detail));
        }
        if shown < rows.len() {
            let more = format!("+{}", rows.len() - shown);
            s.push_str(&out.row("  ", None, &more, &format!("more. {all} lists them")));
        }
        s.push('\n');
    }
    s.push_str(&out.title("TOOLS", None));
    for (style, name, detail) in tools {
        s.push_str(&out.row("  ", Some(*style), name, detail));
    }
    if !needs.is_empty() {
        s.push('\n');
        s.push_str(&out.title("NEEDS YOU", None));
        for (style, name, detail) in needs {
            s.push_str(&out.row("  ", Some(*style), name, detail));
        }
    }
    s
}

fn words(n: usize) -> String {
    match n {
        1 => "one".into(),
        2 => "two".into(),
        n => n.to_string(),
    }
}

/// What only he can fix: a link something else holds.
/// What only he can fix: rules newer than the build, stale refine answers,
/// a link something else holds. A missing link is not one: `t link` makes it.
fn needs() -> Vec<Row> {
    let row = |name: &str, what: String| (Style::Needs, name.to_string(), what);
    let mut rows: Vec<Row> = browse::needs()
        .map(|w| row("build", w))
        .into_iter()
        .collect();
    rows.extend(refine::needs().map(|w| row("refine", w)));
    let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from) else {
        return rows;
    };
    rows.extend(link::taken(&home, &link::source()).into_iter().map(|p| {
        let shown = p
            .strip_prefix(&home)
            .map_or(p.display().to_string(), |r| format!("~/{}", r.display()));
        row(
            "link",
            format!("{shown} is something else. Move it, then: t link"),
        )
    }));
    rows
}

/// `t signals <name>`: state, count, the hits behind it, phrases, opposite, how long it stays.
fn signal(out: &Out, sig: &signals::Signal, events: &[Event], now: u64) -> String {
    let name = sig.name;
    let state = store::replay(events);
    let window = store::window(events, name, now);
    let n = window.len();
    let muted = state.muted.iter().any(|m| m == name);
    let (style, head, hits) = if let Some(at) = state.on.get(name) {
        let head = format!("on since {} · {n}/{HITS} in {DAYS} days", store::day(*at));
        (Some(Style::On), head, store::did(events, name))
    } else if muted {
        let head = format!("muted · t redo {name} lets it learn again");
        (Some(Style::Muted), head, window)
    } else if n > 0 {
        let head = format!("counting · {n}/{HITS} in {DAYS} days");
        (Some(Style::Counting), head, window)
    } else {
        (None, format!("listening · 0/{HITS} in {DAYS} days"), window)
    };
    let mut s = out.row("", style, name, &head);
    s.push_str(&out.row("", None, "rule", sig.rule));
    if !hits.is_empty() {
        let hits: Vec<String> = hits
            .iter()
            .map(|h| {
                let day = store::day(h.at);
                h.source.map_or(day.clone(), |src| format!("{day} {src}"))
            })
            .collect();
        s.push_str(&out.row("", None, "hits", &hits.join(" · ")));
    }
    // 12 cells: indent, name column, space.
    s.push_str(&out.row("", None, "hears", &out.list(12, sig.phrases)));
    if let Some(o) = sig.opposite {
        s.push_str(&out.row(
            "",
            None,
            "opposite",
            &format!("{o}. it switches this one off"),
        ));
    }
    if state.on.contains_key(name) {
        let until = sig.opposite.map_or(format!("until t undo {name}"), |o| {
            format!("until {o} switches on, or t undo {name}")
        });
        s.push_str(&out.row("", None, "stays on", &until));
    }
    s
}

/// `t log [n]`: the last n events, newest first. Time is UTC.
fn log(out: &Out, events: &[Event], n: usize) -> String {
    let mut s = String::new();
    for e in events.iter().rev().take(n) {
        let time = store::stamp(e.at);
        let rest = format!(
            "{:<6}  {:<9} {}",
            e.kind.word(),
            e.signal,
            e.source.unwrap_or("")
        );
        let rest = rest.trim_end();
        let line = format!("{time}  {rest}");
        let cut = out.fit(&line);
        if cut == line {
            s.push_str(&format!("{}  {rest}\n", out.paint(Style::Dim, &time)));
        } else {
            s.push_str(&format!("{cut}\n"));
        }
    }
    s
}

/// A signal's state glyph: on, counting or muted.
fn state_of(state: &store::State, counting: &[(&str, usize)], name: &str) -> Option<Style> {
    if state.on.contains_key(name) {
        Some(Style::On)
    } else if state.muted.iter().any(|m| m == name) {
        Some(Style::Muted)
    } else if counting.iter().any(|(c, _)| *c == name) {
        Some(Style::Counting)
    } else {
        None
    }
}

/// An agent's prompt hook sends {"prompt": "..."} for every prompt he types.
/// Prints nothing: a hook's stdout can land in the agent's context.
fn hook() -> io::Result<()> {
    // Nothing waits for a key: a terminal on stdin is not a hook.
    if io::stdin().is_terminal() {
        return Ok(());
    }
    let mut raw = String::new();
    io::stdin().take(1 << 20).read_to_string(&mut raw)?;
    let event: serde_json::Value = serde_json::from_str(&raw)?;
    let heard = signals::hear(event["prompt"].as_str().unwrap_or(""));
    if !heard.is_empty() {
        Store::open()?.record(store::now(), &Kind::Hit, &heard, Some("hook"))?;
    }
    Ok(())
}

fn report(out: &Out, name: &str, text: &str) -> io::Result<ExitCode> {
    let found = lint::lint(text);
    for f in &found {
        let at = out.paint(Style::Dim, &format!("{name}:{}:", f.line));
        print(&format!("{at} {}. {}\n", f.what, f.fix))?;
    }
    Ok(if found.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// `t lint`'s input: the file, or stdin without one.
fn lint_input(file: Option<&str>) -> io::Result<(String, String)> {
    let not_text =
        |name: &str| io::Error::other(format!("{name}: not UTF-8 text. Lint a text file"));
    let Some(file) = file else {
        // Nothing waits for a key: with no file and no pipe, say what to do.
        if io::stdin().is_terminal() {
            return Err(usage(
                "t lint needs a file, or text on stdin. Try: t lint draft.txt".into(),
            ));
        }
        let mut raw = Vec::new();
        io::stdin().read_to_end(&mut raw)?;
        let text = String::from_utf8(raw).map_err(|_| not_text("stdin"))?;
        return Ok(("stdin".into(), text));
    };
    let raw = std::fs::read(file)
        .map_err(|e| io::Error::other(format!("{file}: {e}. Check the path")))?;
    let text = String::from_utf8(raw).map_err(|_| not_text(file))?;
    Ok((file.into(), text))
}

/// `t log`'s n.
fn count(n: &str) -> io::Result<usize> {
    n.parse()
        .map_err(|_| usage(format!("\"{n}\" is not a count. Try: t log 20")))
}

fn known(name: &str) -> io::Result<&'static str> {
    signals::find(name)
        .map(|s| s.name)
        .ok_or_else(|| usage(format!("no signal \"{name}\". List them: t signals")))
}

fn doc(name: &str) -> io::Result<&'static str> {
    docs::get(name).ok_or_else(|| usage(format!("no file \"{name}\". List them: t doc")))
}

fn usage(msg: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, msg)
}

fn print(s: &str) -> io::Result<()> {
    io::stdout().write_all(s.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_766_759_340; // Dec 26 14:29 UTC
    const DAY: u64 = 86_400;

    fn tty(vars: &[(&str, &str)]) -> Out {
        let vars: Vec<(String, String)> = vars
            .iter()
            .map(|(k, v)| ((*k).into(), (*v).into()))
            .collect();
        Out::new(true, &move |k| {
            vars.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone())
        })
    }

    fn ev(at: u64, kind: Kind, signal: &str, source: Option<&'static str>) -> Event {
        Event {
            at,
            kind,
            signal: signal.into(),
            source,
        }
    }

    fn events() -> Vec<Event> {
        vec![
            ev(NOW - 7 * DAY, Kind::Mute, "human", None),
            ev(NOW - 6 * DAY, Kind::Hit, "pick", Some("note")),
            ev(NOW - 5 * DAY, Kind::Hit, "why", Some("hook")),
            ev(NOW - 4 * DAY, Kind::Hit, "why", None),
            ev(NOW - 3 * DAY, Kind::Hit, "shorter", Some("hook")),
            ev(NOW - 2 * DAY, Kind::Hit, "shorter", Some("note")),
            ev(NOW - DAY, Kind::Hit, "shorter", Some("hook")),
        ]
    }

    fn sgr(code: &str) -> String {
        format!("{}[{code}m", char::from(27))
    }

    #[test]
    fn no_color_keeps_glyphs_and_weight() {
        let o = tty(&[("NO_COLOR", "1"), ("COLUMNS", "120")]);
        let tools = [(Style::Done, "rex".to_string(), "rex 2.3.0".to_string())];
        let needs = [(
            Style::Needs,
            "link".to_string(),
            "~/.claude/skills/t is something else".to_string(),
        )];
        let s = status_view(&o, &events(), NOW, &tools, &needs);
        assert!(!s.contains("38;"));
        assert!(s.contains(&format!("{}⚑", sgr("1"))) && s.contains(&format!("{}◌", sgr("2"))));
        assert!(s.contains("  ● shorter   MUST cut") && s.contains("  ✓ rex"));
        assert!(s.contains(&format!(
            "{}◌{} why       2/3 · one more in 30 days switches it on\n",
            sgr("2"),
            sgr("0")
        )));

        let sig = signals::find("shorter").unwrap();
        let v = signal(&o, sig, &events(), NOW);
        assert!(
            v.starts_with("● shorter   on since Dec 25 · 3/3 in 30 days\n"),
            "{v}"
        );
        assert!(
            v.contains("  hits      Dec 23 hook · Dec 24 note · Dec 25 hook\n"),
            "{v}"
        );
        let why = signal(&o, signals::find("why").unwrap(), &events(), NOW);
        assert!(
            why.starts_with(&format!(
                "{}◌{} why       counting · 2/3 in 30 days\n",
                sgr("2"),
                sgr("0")
            )),
            "{why}"
        );
        // A 3-field line has no source to show.
        assert!(why.contains("  hits      Dec 21 hook · Dec 22\n"), "{why}");

        let l = log(&o, &events(), 3);
        assert_eq!(
            l,
            "Dec 25 14:29  hit     shorter   hook\nDec 24 14:29  hit     shorter   note\nDec 23 14:29  hit     shorter   hook\n"
        );
    }

    #[test]
    fn ascii_and_width_on_a_terminal() {
        let o = tty(&[("T_ASCII", "1"), ("NO_COLOR", "1"), ("COLUMNS", "50")]);
        let s = status_view(&o, &events(), NOW, &[], &[]);
        let plain = s
            .replace(&sgr("1"), "")
            .replace(&sgr("2"), "")
            .replace(&sgr("0"), "");
        assert!(
            plain.contains("  . pick ")
                && plain.contains("  - human")
                && plain.contains("  o shorter"),
            "{plain}"
        );
        assert!(plain.lines().all(|l| l.chars().count() <= 50), "{plain}");
        let v = signal(&o, signals::find("shorter").unwrap(), &events(), NOW);
        assert!(v.lines().all(|l| l.chars().count() <= 50), "{v}");
        assert!(v.starts_with("o shorter"));
        // Very narrow: a log line is cut, never wrapped.
        let o = tty(&[("COLUMNS", "20")]);
        assert_eq!(log(&o, &events(), 1), "Dec 25 14:29  hit…\n");
    }

    #[test]
    fn every_needs_row_still_fits_in_24_rows() {
        let o = tty(&[("NO_COLOR", "1"), ("COLUMNS", "80")]);
        let mut e = vec![ev(NOW - 20 * DAY, Kind::Mute, "human", None)];
        for (i, s) in signals::SIGNALS.iter().enumerate() {
            for k in 0..3 {
                e.push(ev(
                    NOW - 10 * DAY + i as u64 * 600 + k * 150,
                    Kind::Hit,
                    s.name,
                    None,
                ));
            }
        }
        let tools = [
            (Style::Done, "rex".to_string(), "rex 2.3.0".to_string()),
            (Style::Waiting, "mill".to_string(), "mill 0.4.2".to_string()),
        ];
        let needs: Vec<Row> = ["build", "refine", "link", "link"]
            .iter()
            .map(|n| (Style::Needs, (*n).to_string(), "x".to_string()))
            .collect();
        let s = status_view(&o, &e, NOW, &tools, &needs);
        assert!(s.lines().count() <= ROWS, "{s}");
        assert_eq!(s.matches("NEEDS YOU").count(), 1);
        assert!(s.contains("more. t learned lists them"), "{s}");
        assert!(
            s.ends_with(&format!("{}⚑{} link      x\n", sgr("1"), sgr("0"))),
            "{s}"
        );
    }

    #[test]
    fn idle_and_muted_signals() {
        let o = tty(&[("NO_COLOR", "1"), ("COLUMNS", "120")]);
        let idle = signal(&o, signals::find("metaphor").unwrap(), &events(), NOW);
        assert_eq!(
            idle,
            "  metaphor  listening · 0/3 in 30 days\n  \
             rule      MUST explain each new idea with one physical metaphor, then the plain fact\n  \
             hears     metaphor, analogy, what is it like, like i'm five\n"
        );
        let human = signal(&o, signals::find("human").unwrap(), &events(), NOW);
        assert!(human.starts_with("⊘ human     muted · t redo human lets it learn again\n"));
        // Without an opposite, only undo ends a rule.
        let mut e = events();
        e.extend((0..3).map(|i| ev(NOW - 1000 + i, Kind::Hit, "pick", None)));
        let pick = signal(&o, signals::find("pick").unwrap(), &e, NOW);
        assert!(pick.ends_with("  stays on  until t undo pick\n"), "{pick}");
    }
}
