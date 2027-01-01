//! `--json`: one document, `{"v":1,"cmd":"...","data":...}`, built whole before a byte goes out.
//! An error is `{"v":1,"error":{"code":N,"msg":"..."}}` on stderr with nothing on stdout.
//! No mode, theme or setting reaches here: an agent gets the same bytes everywhere.

use crate::store::{self, Event, HITS, Kind, Store};
use crate::{browse, lint, refine, signals, tools};
use serde_json::{Value, json};
use std::io::{self, Write};
use std::process::ExitCode;

/// Runs `args` (the flag already taken out) and prints the document or the error.
pub fn main(args: &[&str]) -> ExitCode {
    let (doc, code) = match run(args) {
        // Written by hand so `v` leads, as the plan shows: serde_json sorts object keys.
        Ok((cmd, data, code)) => (
            format!("{{\"v\":1,\"cmd\":\"{cmd}\",\"data\":{data}}}"),
            code,
        ),
        Err(e) => {
            let code = if e.kind() == io::ErrorKind::InvalidInput {
                2
            } else {
                1
            };
            let err = json!({ "code": code, "msg": e.to_string() });
            eprintln!("{{\"v\":1,\"error\":{err}}}");
            return ExitCode::from(code);
        }
    };
    match io::stdout().write_all(format!("{doc}\n").as_bytes()) {
        Ok(()) => ExitCode::from(code),
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

fn run(args: &[&str]) -> io::Result<(&'static str, Value, u8)> {
    Ok(match args {
        [] => ("status", status(&Store::open()?.events()?, store::now()), 0),
        ["signals"] => ("signals", list(&Store::open()?.events()?, store::now()), 0),
        ["signals", name] => {
            let sig = signals::find(crate::known(name)?).expect("known signal");
            (
                "signals",
                one(sig, &Store::open()?.events()?, store::now()),
                0,
            )
        }
        ["learned"] => {
            let state = store::replay(&Store::open()?.events()?);
            ("learned", on(&state), 0)
        }
        ["log"] => ("log", log(&Store::open()?.events()?, 20), 0),
        ["log", n] => {
            let n = crate::count(n)?;
            ("log", log(&Store::open()?.events()?, n), 0)
        }
        ["find", words @ ..] => {
            let hits: Vec<Value> = browse::search(words)?
                .iter()
                .map(|(at, text)| {
                    let (file, line) = at.rsplit_once(':').expect("name:line");
                    json!({ "file": file, "line": line.parse::<u64>().unwrap_or(0), "text": text })
                })
                .collect();
            ("find", hits.into(), 0)
        }
        ["lint"] | ["lint", _] => {
            let (name, text) = crate::lint_input(args.get(1).copied())?;
            let found: Vec<Value> = lint::lint(&text)
                .iter()
                .map(|f| json!({ "line": f.line, "what": f.what, "fix": f.fix }))
                .collect();
            let code = u8::from(!found.is_empty());
            ("lint", json!({ "file": name, "findings": found }), code)
        }
        ["refine"] => ("refine", refine::json()?, 0),
        [cmd, ..] if KNOWN.contains(cmd) || *cmd == "refine" => {
            let shown = if *cmd == "refine" {
                format!("refine {}", args[1])
            } else {
                (*cmd).to_string()
            };
            return Err(crate::usage(format!(
                "t {shown} has no --json. Run: t --help"
            )));
        }
        _ => {
            return Err(crate::usage(format!(
                "unknown command \"{}\". Run: t --help",
                args.join(" ")
            )));
        }
    })
}

/// Commands that exist but print no JSON.
const KNOWN: [&str; 15] = [
    "-h",
    "--help",
    "help",
    "-V",
    "--version",
    "link",
    "prompt",
    "note",
    "undo",
    "redo",
    "quote",
    "doc",
    "hook",
    "config",
    "check",
];

fn status(events: &[Event], now: u64) -> Value {
    let state = store::replay(events);
    let counting: Vec<Value> = store::counting(events, now)
        .iter()
        .map(|(name, n)| json!({ "name": name, "hits": n }))
        .collect();
    let tools: Vec<Value> = tools::check()
        .iter()
        .map(|t| json!({ "name": t.name, "ready": t.ready, "found": t.found, "detail": t.detail }))
        .collect();
    let needs: Vec<Value> = crate::needs()
        .iter()
        .map(|(_, name, detail)| json!({ "name": name, "detail": detail }))
        .collect();
    json!({
        "heard": events.iter().filter(|e| e.kind == Kind::Hit).count(),
        "on": on(&state),
        "counting": counting,
        "muted": state.muted,
        "tools": tools,
        "needs": needs,
    })
}

/// The learned rules, in signal order, with the time each switched on.
fn on(state: &store::State) -> Value {
    signals::SIGNALS
        .iter()
        .filter_map(|s| {
            let at = state.on.get(s.name)?;
            Some(json!({ "name": s.name, "rule": s.rule, "since": at }))
        })
        .collect::<Vec<Value>>()
        .into()
}

fn list(events: &[Event], now: u64) -> Value {
    let state = store::replay(events);
    let counting = store::counting(events, now);
    signals::SIGNALS
        .iter()
        .map(|s| {
            let word = match crate::state_of(&state, &counting, s.name) {
                Some(crate::Style::On) => "on",
                Some(crate::Style::Muted) => "muted",
                Some(_) => "counting",
                None => "listening",
            };
            json!({ "name": s.name, "state": word, "phrases": s.phrases,
                    "rule": s.rule, "opposite": s.opposite })
        })
        .collect::<Vec<Value>>()
        .into()
}

/// `t signals <name>`: the same facts and states as the text view.
fn one(sig: &signals::Signal, events: &[Event], now: u64) -> Value {
    let state = store::replay(events);
    let window = store::window(events, sig.name, now);
    let since = state.on.get(sig.name);
    let (word, hits) = if since.is_some() {
        ("on", store::did(events, sig.name))
    } else if state.muted.iter().any(|m| m == sig.name) {
        ("muted", window.clone())
    } else if !window.is_empty() {
        ("counting", window.clone())
    } else {
        ("listening", window.clone())
    };
    let hits: Vec<Value> = hits
        .iter()
        .map(|h| json!({ "at": h.at, "source": h.source }))
        .collect();
    json!({
        "name": sig.name, "state": word, "rule": sig.rule, "window": window.len(),
        "needed": HITS, "since": since, "hits": hits, "phrases": sig.phrases,
        "opposite": sig.opposite,
    })
}

fn log(events: &[Event], n: usize) -> Value {
    events
        .iter()
        .rev()
        .take(n)
        .map(|e| json!({ "at": e.at, "kind": e.kind.word(), "signal": e.signal, "source": e.source }))
        .collect::<Vec<Value>>()
        .into()
}
