//! `t config`, rex style, and the views it picks for `t doc` and `t prompt`.
//!
//! First that is set wins: the flag, then env (`T_ASCII`), then `~/.config/t/config.lua`
//! (by hand, for logic, sandboxed), then `~/.config/t/config.toml` (written by
//! `t config set`), then the default. The hook never comes here.

use crate::docs;
use crate::out::{Out, Style};
use crate::render::{self, View};
use crate::store::{self, Store};
use mlua::{Function, HookTriggers, Lua, LuaOptions, StdLib, Value};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// A config.lua value: a plain setting, or `format` as a function.
enum Lv {
    Str(String),
    Fn(Function),
}

struct Settings {
    dir: Option<PathBuf>,
    toml: RefCell<BTreeMap<String, String>>,
    lua: BTreeMap<String, Lv>,
    /// Keeps the VM alive for `format` when it is a function.
    _vm: Option<Lua>,
    warned: Cell<bool>,
}

thread_local! {
    // Loaded once per run, so a broken config.lua warns once.
    static SETTINGS: OnceCell<Settings> = const { OnceCell::new() };
}

fn with<R>(out: &Out, f: impl FnOnce(&Settings) -> R) -> R {
    SETTINGS.with(|c| f(c.get_or_init(|| Settings::load(out))))
}

/// The output switches, with the `ascii` setting on a terminal. A pipe reads no config.
pub fn out() -> Out {
    let out = Out::detect();
    if !out.text() {
        return out;
    }
    let on = with(&out, |s| s.resolve(&out, "ascii", "").0 == "on");
    out.with_ascii(on)
}

/// `t config ...`, `t check [folder]`, and `t doc` or `t prompt` in a view that is not
/// today's. `None` hands the command back to main, where today's bytes come from.
pub fn dispatch(out: &Out, args: &[&str]) -> io::Result<Option<ExitCode>> {
    let (flag, args) = take_format(args)?;
    let done = |ok: bool| {
        Some(if ok {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        })
    };
    match (args.as_slice(), flag) {
        (["config"], None) => list(out)?,
        (["config", "get", key], None) => {
            let key = known(key)?;
            let (v, src) = with(out, |s| s.resolve(out, key, "doc"));
            crate::print(&row(out, "", &v, src, 0, None))?;
        }
        (["config", "set", key, value], None) => set(out, known(key)?, value)?,
        (["config", "unset", key], None) => unset(out, known(key)?)?,
        (["check"], None) => return Ok(done(render::check(out, &crate::link::source())?)),
        (["check", dir], None) => return Ok(done(render::check(out, Path::new(dir))?)),
        (["prompt"], f) => {
            let view = f.unwrap_or_else(|| with(out, |s| s.view(out, "main", "prompt")));
            if f.is_none() && view == View::Hmn {
                return Ok(None);
            }
            let learned = store::render(&store::replay(&Store::open()?.events()?));
            let text = format!("{}\n{learned}", docs::prompt().trim_end());
            crate::print(&render::render(&text, view))?;
        }
        (["doc", name, rest @ ..], f) if rest.len() <= 1 => {
            let Some(text) = docs::get(name) else {
                if f.is_none() {
                    return Ok(None);
                }
                return Err(crate::usage(format!(
                    "no file \"{name}\". List them: t doc"
                )));
            };
            let view = f.unwrap_or_else(|| with(out, |s| s.view(out, name, "doc")));
            if f.is_none() && view == View::Hmn {
                return Ok(None);
            }
            let text = render::render(text, view);
            if let [query] = rest {
                let lines = docs::search(&text, query);
                if lines.is_empty() {
                    eprintln!("t: no \"{query}\" in {name}. Read it all: t doc {name}");
                    return Ok(done(false));
                }
                crate::print(&format!("{}\n", lines.join("\n")))?;
            } else {
                crate::print(&text)?;
            }
        }
        (_, Some(_)) => {
            let cmd = args.first().map_or("t".into(), |c| format!("t {c}"));
            return Err(crate::usage(format!(
                "{cmd} has no --format. Run: t --help"
            )));
        }
        _ => return Ok(None),
    }
    Ok(done(true))
}

/// `--format <view>` anywhere in the arguments, taken out.
fn take_format<'a>(args: &[&'a str]) -> io::Result<(Option<View>, Vec<&'a str>)> {
    let mut rest = args.to_vec();
    let Some(i) = rest.iter().position(|a| *a == "--format") else {
        return Ok((None, rest));
    };
    let view = rest
        .get(i + 1)
        .and_then(|v| View::parse(v))
        .ok_or_else(|| crate::usage("--format is hmn, md or english".into()))?;
    rest.drain(i..=i + 1);
    Ok((Some(view), rest))
}

fn valid(key: &str) -> bool {
    matches!(key, "format" | "ascii")
        || key
            .strip_prefix("format.")
            .is_some_and(|n| docs::get(n).is_some())
}

fn known(key: &str) -> io::Result<&str> {
    if valid(key) {
        Ok(key)
    } else {
        Err(crate::usage(format!(
            "no setting \"{key}\". List them: t config"
        )))
    }
}

/// The value is one the key takes, or the message that says which.
fn check_value(key: &str, v: &str) -> Result<(), String> {
    if key == "ascii" {
        matches!(v, "on" | "off")
            .then_some(())
            .ok_or_else(|| "ascii is on or off".into())
    } else {
        View::parse(v)
            .map(|_| ())
            .ok_or_else(|| format!("{key} is hmn, md or english"))
    }
}

impl Settings {
    fn load(out: &Out) -> Self {
        let dir = std::env::var_os("HOME")
            .filter(|h| !h.is_empty())
            .map(|h| PathBuf::from(h).join(".config/t"));
        let toml = dir
            .as_ref()
            .and_then(|d| std::fs::read_to_string(d.join("config.toml")).ok())
            .map(|t| parse_toml(&t))
            .unwrap_or_default();
        let mut s = Settings {
            dir,
            toml: RefCell::new(toml),
            lua: BTreeMap::new(),
            _vm: None,
            warned: Cell::new(false),
        };
        let src = s
            .dir
            .as_ref()
            .map(|d| std::fs::read_to_string(d.join("config.lua")));
        match src {
            Some(Ok(src)) => match run_lua(&src) {
                Ok((vm, map)) => {
                    s.lua = map;
                    s._vm = Some(vm);
                }
                Err(e) => s.warn(out, &e),
            },
            Some(Err(e)) if e.kind() != io::ErrorKind::NotFound => s.warn(out, &e.to_string()),
            _ => {}
        }
        s
    }

    /// One yellow line on stderr, the first time only. The defaults hold.
    fn warn(&self, out: &Out, msg: &str) {
        if self.warned.replace(true) {
            return;
        }
        let path = self.dir.as_ref().map_or("config.lua".into(), |d| {
            d.join("config.lua").display().to_string()
        });
        // config.lua writes its own error text: keep escape codes out of the terminal.
        let msg: String = msg
            .lines()
            .next()
            .unwrap_or("")
            .chars()
            .filter(|c| !c.is_control())
            .collect();
        let msg = msg.trim_end_matches('.');
        eprintln!(
            "{}",
            out.paint(Style::Warn, &format!("t: {path}: {msg}. Skipped it"))
        );
    }

    /// A key's value and where it came from. `format.<file>` falls back to `format`.
    fn resolve(&self, out: &Out, key: &str, cmd: &str) -> (String, &'static str) {
        if key == "ascii"
            && let Some(v) = std::env::var("T_ASCII").ok().filter(|v| !v.is_empty())
        {
            return (if v == "0" { "off" } else { "on" }.into(), "T_ASCII");
        }
        let file = key.strip_prefix("format.");
        match self.lua.get(key) {
            Some(Lv::Str(v)) => return (v.clone(), "config.lua"),
            Some(Lv::Fn(_)) => return ("function".into(), "config.lua"),
            None => {}
        }
        if let Some(file) = file {
            match self.lua.get("format") {
                Some(Lv::Str(v)) => return (v.clone(), "config.lua"),
                Some(Lv::Fn(f)) => {
                    if let Some(v) = self.call(out, f, file, cmd) {
                        return (v, "config.lua");
                    }
                }
                None => {}
            }
        }
        let toml = self.toml.borrow();
        if let Some(v) = toml.get(key).or_else(|| file.and(toml.get("format"))) {
            return (v.clone(), "config.toml");
        }
        let default = if key == "ascii" { "off" } else { "hmn" };
        (default.into(), "default")
    }

    /// `format(file, cmd)`. Nil means no answer; anything but a view warns.
    fn call(&self, out: &Out, f: &Function, file: &str, cmd: &str) -> Option<String> {
        match f.call::<Value>((file, cmd)) {
            Ok(Value::Nil) => None,
            Ok(Value::String(s)) if View::parse(&s.to_string_lossy()).is_some() => {
                Some(s.to_string_lossy())
            }
            Ok(v) => {
                let got = v.to_string().unwrap_or_default();
                self.warn(
                    out,
                    &format!("format returned \"{got}\". Use hmn, md or english"),
                );
                None
            }
            Err(e) => {
                self.warn(out, &e.to_string());
                None
            }
        }
    }

    fn view(&self, out: &Out, file: &str, cmd: &str) -> View {
        View::parse(&self.resolve(out, &format!("format.{file}"), cmd).0).unwrap_or(View::Hmn)
    }

    fn save(&self) -> io::Result<()> {
        let dir = self
            .dir
            .as_ref()
            .ok_or_else(|| io::Error::other("HOME is not set"))?;
        std::fs::create_dir_all(dir)?;
        let text: String = self
            .toml
            .borrow()
            .iter()
            .map(|(k, v)| {
                if k.contains('.') {
                    format!("\"{k}\" = \"{v}\"\n")
                } else {
                    format!("{k} = \"{v}\"\n")
                }
            })
            .collect();
        let tmp = dir.join("config.toml.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(tmp, dir.join("config.toml"))
    }
}

/// Flat `key = "value"` lines, keys bare or quoted. Anything else, or a value the key
/// doesn't take, is skipped: t is the only writer.
fn parse_toml(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter_map(|l| {
            let (k, v) = l.trim().split_once('=')?;
            let k = k.trim().trim_matches('"');
            let v = v.trim().strip_prefix('"')?.strip_suffix('"')?;
            (valid(k) && check_value(k, v).is_ok()).then(|| (k.into(), v.into()))
        })
        .collect()
}

/// A Lua with base, string, table and math only: no io, os, require or load. Memory
/// and run time are capped, so config.lua can't hang or swamp a command.
fn sandbox() -> mlua::Result<Lua> {
    let lua = Lua::new_with(
        StdLib::STRING | StdLib::TABLE | StdLib::MATH,
        LuaOptions::default(),
    )?;
    let g = lua.globals();
    // Base functions that read files, load code or print into t's output.
    for k in [
        "load",
        "loadfile",
        "dofile",
        "require",
        "print",
        "warn",
        "collectgarbage",
    ] {
        g.raw_set(k, Value::Nil)?;
    }
    // The instruction cap can't stop one C call, and a backtracking pattern runs for
    // ever inside one: find matches plain text only, and the pattern functions are gone.
    lua.load(
        "local find = string.find \
         string.find = function(s, p, i) return find(s, p, i, true) end \
         string.match, string.gmatch, string.gsub = nil, nil, nil",
    )
    .exec()?;
    lua.set_memory_limit(16 << 20)?;
    lua.set_hook(
        HookTriggers::new().every_nth_instruction(10_000_000),
        |_, _| Err(mlua::Error::runtime("ran too long")),
    )?;
    Ok(lua)
}

/// Run config.lua; it returns a table of settings.
fn run_lua(src: &str) -> Result<(Lua, BTreeMap<String, Lv>), String> {
    let lua = sandbox().map_err(|e| e.to_string())?;
    let v: Value = lua
        .load(src)
        .set_name("=config.lua")
        .eval()
        .map_err(|e| e.to_string())?;
    let Value::Table(t) = v else {
        return Err("it must return a table of settings".into());
    };
    let mut map = BTreeMap::new();
    for pair in t.pairs::<Value, Value>() {
        let (k, v) = pair.map_err(|e| e.to_string())?;
        let Value::String(k) = k else {
            return Err("a setting name is not a string".into());
        };
        let k = k.to_string_lossy();
        if !valid(&k) {
            return Err(format!("no setting \"{k}\""));
        }
        let v = match (k.as_str(), v) {
            ("format", Value::Function(f)) => Lv::Fn(f),
            ("ascii", Value::Boolean(b)) => Lv::Str(if b { "on" } else { "off" }.into()),
            (_, Value::String(s)) => {
                let s = s.to_string_lossy();
                check_value(&k, &s)?;
                Lv::Str(s)
            }
            _ => return Err(format!("{k} has the wrong type")),
        };
        map.insert(k, v);
    }
    Ok((lua, map))
}

/// `name  value  source`, with the source dim and an override in yellow. Cut to width.
fn row(out: &Out, key: &str, value: &str, src: &str, w: usize, warn: Option<&str>) -> String {
    let head = if key.is_empty() {
        format!("{value:<9}")
    } else {
        format!("{key:<w$}{value:<9}")
    };
    let tail = warn.map_or(src.to_string(), |x| format!("{src}  {x}"));
    let line = render::cut(out, &format!("{head}{tail}"));
    let Some(rest) = line.strip_prefix(head.as_str()) else {
        return format!("{line}\n");
    };
    let Some(after) = rest.strip_prefix(src) else {
        return format!("{head}{}\n", out.paint(Style::Dim, rest));
    };
    let gap = &after[..after.len() - after.trim_start().len()];
    format!(
        "{head}{}{gap}{}\n",
        out.paint(Style::Dim, src),
        out.paint(Style::Warn, after.trim_start())
    )
}

fn width(keys: &[&str]) -> usize {
    keys.iter().map(|k| k.len() + 2).max().unwrap_or(0).max(16)
}

fn list(out: &Out) -> io::Result<()> {
    let rows: Vec<(String, (String, &str))> = with(out, |s| {
        let toml = s.toml.borrow().clone();
        let files = docs::CORE
            .iter()
            .chain(docs::LIBRARY)
            .map(|(n, _)| format!("format.{n}"));
        std::iter::once("format".to_string())
            .chain(files.filter(|k| toml.contains_key(k) || s.lua.contains_key(k)))
            .chain(["ascii".to_string()])
            .map(|k| {
                let v = s.resolve(out, &k, "doc");
                (k, v)
            })
            .collect()
    });
    let w = width(&rows.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>());
    let text: String = rows
        .iter()
        .map(|(k, (v, src))| row(out, k, v, src, w, None))
        .collect();
    crate::print(&text)
}

fn set(out: &Out, key: &str, value: &str) -> io::Result<()> {
    check_value(key, value).map_err(crate::usage)?;
    let (_, src) = with(out, |s| {
        s.toml.borrow_mut().insert(key.into(), value.into());
        s.save()?;
        Ok::<_, io::Error>(s.resolve(out, key, "doc"))
    })?;
    let warn = (src != "config.toml").then(|| format!("{src} sets this"));
    crate::print(&row(
        out,
        key,
        value,
        "config.toml",
        width(&[key]),
        warn.as_deref(),
    ))
}

fn unset(out: &Out, key: &str) -> io::Result<()> {
    let (v, src) = with(out, |s| {
        if s.toml.borrow_mut().remove(key).is_some() {
            s.save()?;
        }
        Ok::<_, io::Error>(s.resolve(out, key, "doc"))
    })?;
    crate::print(&row(out, key, &v, src, width(&[key]), None))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toml_is_flat_and_checked() {
        let m = parse_toml(
            "# by hand\nformat = \"md\"\n\"format.voice\" = \"english\"\nascii = \"maybe\"\n\
             nope = \"x\"\nformat.biz = \"hmn\"\nbroken\n\"format.nope\" = \"md\"\n",
        );
        let want: Vec<(&str, &str)> = vec![
            ("format", "md"),
            ("format.biz", "hmn"),
            ("format.voice", "english"),
        ];
        assert_eq!(
            m.iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect::<Vec<_>>(),
            want
        );
    }

    #[test]
    fn the_sandbox_has_no_way_out() {
        let lua = sandbox().unwrap();
        let gone: String = lua
            .load(
                "local t = {} for _, k in ipairs({'io', 'os', 'require', 'load', 'loadfile', \
                 'dofile', 'print', 'warn', 'package', 'debug', 'collectgarbage', 'utf8', \
                 'coroutine'}) do t[#t + 1] = type(_G[k]) end return table.concat(t, ' ')",
            )
            .eval()
            .unwrap();
        assert_eq!(gone, ["nil"; 13].join(" "));
        let kept: String = lua
            .load("return _VERSION .. ' ' .. type(string.rep) .. type(table.concat) .. type(math.max) .. type(pairs) .. type(pcall)")
            .eval()
            .unwrap();
        assert_eq!(kept, "Lua 5.4 functionfunctionfunctionfunctionfunction");
    }

    #[test]
    fn lua_settings_are_checked() {
        assert!(
            run_lua("return { format = 'md', ascii = true, ['format.biz'] = 'english' }").is_ok()
        );
        for (src, msg) in [
            ("return 1", "it must return a table of settings"),
            ("return { colour = 'red' }", "no setting \"colour\""),
            ("return { format = 'pdf' }", "format is hmn, md or english"),
            ("return { ascii = 3 }", "ascii has the wrong type"),
            (
                "return { ['format.biz'] = function() end }",
                "format.biz has the wrong type",
            ),
            ("return { [1] = 'md' }", "a setting name is not a string"),
        ] {
            assert_eq!(run_lua(src).err().as_deref(), Some(msg), "{src}");
        }
        assert!(
            run_lua("while true do end")
                .err()
                .unwrap_or_default()
                .contains("ran too long")
        );
        assert!(run_lua("return { s = string.rep('x', 1 << 30) }").is_err());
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

    /// Generated config.toml text: never a panic, and only checked keys and values survive.
    #[test]
    fn fuzzed_toml_never_panics() {
        let words = [
            "format",
            "ascii",
            "\"format.voice\"",
            "format.biz",
            "=",
            "\"",
            "md",
            "\"md\"",
            "\"on\"",
            "\"off\"",
            "#",
            " ",
            "\n",
            char::from(27).to_string().leak(),
            "\u{e9}",
            "\"\"",
            "==",
            "format.",
            "\"format.\"",
            "\t",
            "\"english\"",
            "\r",
        ];
        let mut seed = 0x2545_f491_4f6c_dd1d;
        for _ in 0..5000 {
            let text: String = (0..1 + next(&mut seed) % 30)
                .map(|_| pick(&mut seed, &words))
                .collect();
            for (k, v) in parse_toml(&text) {
                assert!(valid(&k) && check_value(&k, &v).is_ok(), "{text:?}");
            }
        }
    }

    /// Generated config.lua: never a panic, never an unknown key, and the caps hold.
    #[test]
    fn fuzzed_lua_never_panics() {
        let words = [
            "return",
            "{",
            "}",
            "format",
            "=",
            "'md'",
            "ascii",
            "true",
            "function",
            "end",
            "(",
            ")",
            ",",
            "[",
            "]",
            "'format.voice'",
            "nil",
            "1",
            "..",
            "string.rep('x', 100)",
            "error('x')",
            "while",
            "do",
            "local",
            "x",
            "io",
            "os",
            "require",
            "load",
            ";",
            "\n",
            char::from(27).to_string().leak(),
            "#",
            "setmetatable",
            "rawget",
            "_G",
            "string.dump",
            "pcall",
            "'english'",
            "'pdf'",
        ];
        let mut seed = 0x1234_5678_9abc_def1;
        for _ in 0..600 {
            let src: Vec<&str> = (0..1 + next(&mut seed) % 25)
                .map(|_| pick(&mut seed, &words))
                .collect();
            let src = src.join(" ");
            if let Ok((_, map)) = run_lua(&src) {
                assert!(map.keys().all(|k| valid(k)), "{src}");
            }
        }
    }

    /// The instruction cap can't stop one C call, and a backtracking pattern hung t for good.
    /// Patterns are gone: find is plain text only, match, gmatch and gsub are nil.
    #[test]
    fn a_pattern_cannot_hang_the_sandbox() {
        let start = std::time::Instant::now();
        let src = "local s = string.rep('a', 40) \
                   local hit = string.find(s, string.rep('a*', 12) .. 'b') \
                   return { format = hit and 'md' or 'english' }";
        let (_, map) = run_lua(src).unwrap();
        assert!(matches!(map.get("format"), Some(Lv::Str(v)) if v == "english"));
        assert!(start.elapsed() < std::time::Duration::from_secs(2));
        let lua = sandbox().unwrap();
        let gone: String = lua
            .load("return type(string.match) .. type(string.gmatch) .. type(string.gsub) .. type(('x').match)")
            .eval()
            .unwrap();
        assert_eq!(gone, "nilnilnilnil");
        let plain: String = lua
            .load("return tostring(string.find('a.b', '.', 1)) .. ' ' .. tostring(('voice'):find('oi'))")
            .eval()
            .unwrap();
        assert_eq!(plain, "2 2");
    }

    /// A `format` function that errors, loops, swamps memory or answers nonsense is skipped.
    #[test]
    fn a_format_function_that_misbehaves_is_skipped() {
        for body in [
            "return 1",
            "return {}",
            "return 'pdf'",
            "error('boom')",
            "while true do end",
            "return string.rep('x', 1 << 30)",
            "return nil",
            "return load",
        ] {
            let src = format!("return {{ format = function(file, cmd) {body} end }}");
            let (vm, lua) = run_lua(&src).unwrap();
            let s = Settings {
                dir: None,
                toml: RefCell::new(BTreeMap::new()),
                lua,
                _vm: Some(vm),
                warned: Cell::new(true),
            };
            let out = Out::new(false, &|_| None);
            assert_eq!(s.view(&out, "voice", "doc"), View::Hmn, "{body}");
        }
    }
}
