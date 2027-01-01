//! Files are the truth. `events.tsv` is append-only; `learned.hmn` is rebuilt from it.

use crate::signals::{self, SIGNALS};
use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const DAY: u64 = 86_400;
/// A rule switches on after this many hits...
pub const HITS: usize = 3;
/// ...inside this window.
pub const DAYS: u64 = 30;
pub const WINDOW: u64 = DAYS * DAY;
/// The hook and `t note` can both report one correction. Count it once.
const DEDUPE: u64 = 120;

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Hit,
    Mute,
    Unmute,
}

impl Kind {
    pub fn word(&self) -> &'static str {
        match self {
            Kind::Hit => "hit",
            Kind::Mute => "mute",
            Kind::Unmute => "unmute",
        }
    }
}

/// Where a hit came from. The 4th field of `events.tsv`; older lines have none.
pub const SOURCES: [&str; 2] = ["hook", "note"];

#[derive(Clone, Debug)]
pub struct Event {
    pub at: u64,
    pub kind: Kind,
    pub signal: String,
    pub source: Option<&'static str>,
}

pub struct Store {
    dir: PathBuf,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct State {
    /// signal -> when it switched on
    pub on: BTreeMap<String, u64>,
    pub muted: Vec<String>,
}

/// Changes on every call, which is all a random quote needs.
pub fn micros() -> u32 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.subsec_micros())
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl Store {
    pub fn open() -> io::Result<Self> {
        let var = |k| {
            std::env::var_os(k)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        let dir = var("T_STATE")
            .or_else(|| var("HOME").map(|h| h.join(".local/state/t")))
            .ok_or_else(|| io::Error::other("HOME is not set; set T_STATE to a folder"))?;
        Ok(Self { dir })
    }

    #[cfg(test)]
    pub fn at(dir: &std::path::Path) -> Self {
        Self { dir: dir.into() }
    }

    pub fn learned_path(&self) -> PathBuf {
        self.dir.join("learned.hmn")
    }

    fn events_path(&self) -> PathBuf {
        self.dir.join("events.tsv")
    }

    /// Bytes, not text: a corrupt or half-written line costs only that line.
    pub fn events(&self) -> io::Result<Vec<Event>> {
        match fs::read(self.events_path()) {
            Ok(raw) => Ok(String::from_utf8_lossy(&raw)
                .lines()
                .filter_map(parse)
                .collect()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(self.denied(e)),
        }
    }

    /// `<dir>: permission denied. Set T_STATE to a folder you own`, for any state error.
    fn denied(&self, e: io::Error) -> io::Error {
        let why = match e.kind() {
            io::ErrorKind::PermissionDenied => "permission denied".to_string(),
            _ => e
                .to_string()
                .split(" (os error")
                .next()
                .unwrap_or("")
                .to_lowercase(),
        };
        let dir: String = self
            .dir
            .display()
            .to_string()
            .chars()
            .filter(|c| !c.is_control())
            .collect();
        io::Error::other(format!("{dir}: {why}. Set T_STATE to a folder you own"))
    }

    /// Append events, then rebuild learned.hmn if the rules changed.
    /// Returns the signals that just switched on.
    pub fn record(
        &self,
        at: u64,
        kind: &Kind,
        names: &[&str],
        source: Option<&'static str>,
    ) -> io::Result<Vec<String>> {
        // The saved fold plus the lines after it: the same state a full replay gives.
        let (mut fold, content, hash, saved) = self.load_fold()?;
        let before = fold.state.clone();
        let mut lines = String::new();
        for name in names {
            // A hit within DEDUPE of any earlier hit of the signal, or before one, repeats it.
            let repeat = *kind == Kind::Hit
                && fold
                    .last
                    .get(*name)
                    .is_some_and(|l| l.saturating_add(DEDUPE) > at);
            if repeat {
                continue;
            }
            let source = source.filter(|_| *kind == Kind::Hit);
            lines.push_str(&format!("{at}\t{}\t{name}", kind.word()));
            if let Some(src) = source {
                lines.push_str(&format!("\t{src}"));
            }
            lines.push('\n');
            fold.push(kind, name, at);
        }
        if lines.is_empty() {
            // Only repeats: nothing to write, but save the fold so the next run is warm.
            // A cut last line could still change, so it waits for a write.
            if saved != content.len() && content.last().is_none_or(|b| *b == b'\n') {
                self.save_fold(&fold, content.len(), hash);
            }
            return Ok(Vec::new());
        }
        let write = || -> io::Result<&'static str> {
            fs::create_dir_all(&self.dir)?;
            let mut f = OpenOptions::new()
                .create(true)
                .read(true)
                .append(true)
                .open(self.events_path())?;
            // A cut last line must not swallow the first new one.
            let mut last = *b"\n";
            if f.seek(SeekFrom::End(0))? > 0 {
                f.seek(SeekFrom::End(-1))?;
                f.read_exact(&mut last)?;
            }
            let lead = if last[0] == b'\n' { "" } else { "\n" };
            f.write_all(format!("{lead}{lines}").as_bytes())?;
            Ok(lead)
        };
        let lead = write().map_err(|e| self.denied(e))?;
        let after = fold.state.clone();
        if after != before || !self.learned_path().exists() {
            self.write_learned(&after).map_err(|e| self.denied(e))?;
        }
        let added = format!("{lead}{lines}");
        self.save_fold(
            &fold,
            content.len() + added.len(),
            fnv(hash, added.as_bytes()),
        );
        Ok(after
            .on
            .keys()
            .filter(|k| !before.on.contains_key(*k))
            .cloned()
            .collect())
    }

    /// Write to a temp file, then rename, so a session never reads half a file.
    fn write_learned(&self, state: &State) -> io::Result<()> {
        let tmp = self.dir.join(format!(".learned.{}", std::process::id()));
        fs::write(&tmp, render(state))?;
        fs::rename(tmp, self.learned_path())
    }

    /// The replay saved after the last record, so a record replays only new lines.
    /// A cache: deleting it costs one full replay, nothing else.
    fn fold_path(&self) -> PathBuf {
        self.dir.join("replay.json")
    }

    /// The fold of every line in events.tsv, the bytes it came from, their hash, and how
    /// many of them the saved state covered. From that state when it matches the log.
    fn load_fold(&self) -> io::Result<(Fold<u64>, Vec<u8>, u64, usize)> {
        let content = match fs::read(self.events_path()) {
            Ok(raw) => raw,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(self.denied(e)),
        };
        let (mut fold, len, hash) = self
            .saved_fold(&content)
            .unwrap_or((Fold::default(), 0, FNV));
        // The prefix ends right after a newline, so the rest decodes the same on its own.
        for e in String::from_utf8_lossy(&content[len..])
            .lines()
            .filter_map(parse)
        {
            fold.push(&e.kind, &e.signal, e.at);
        }
        let hash = fnv(hash, &content[len..]);
        Ok((fold, content, hash, len))
    }

    /// The saved fold, its length of the log and the hash of that prefix, when the log
    /// still starts with exactly those bytes and is not older. None for anything else.
    fn saved_fold(&self, content: &[u8]) -> Option<(Fold<u64>, usize, u64)> {
        let raw = fs::read(self.fold_path()).ok()?;
        let (sum, body) = raw.split_at(raw.iter().position(|b| *b == b'\n')?);
        let body = &body[1..];
        if std::str::from_utf8(sum).ok()? != format!("{:016x}", fnv(FNV, body)) {
            return None;
        }
        let v: serde_json::Value = serde_json::from_slice(body).ok()?;
        let len = usize::try_from(v["len"].as_u64()?).ok()?;
        let prefix = content.get(..len)?;
        if (len > 0 && prefix.last() != Some(&b'\n')) || v["v"] != 1 {
            return None;
        }
        if mtime(&self.events_path())? < v["mtime"].as_u64()? {
            return None;
        }
        let hash = fnv(FNV, prefix);
        if format!("{hash:016x}") != v["hash"].as_str()? {
            return None;
        }
        Some((Fold::from_json(&v)?, len, hash))
    }

    /// Best effort: temp file, then rename. A failed write is a slower next record.
    fn save_fold(&self, fold: &Fold<u64>, len: usize, hash: u64) {
        let Some(mtime) = mtime(&self.events_path()) else {
            return;
        };
        let body = fold.to_json(len, mtime, hash).to_string();
        let text = format!("{:016x}\n{body}", fnv(FNV, body.as_bytes()));
        let tmp = self.dir.join(format!(".replay.{}", std::process::id()));
        if fs::write(&tmp, text).is_err() || fs::rename(&tmp, self.fold_path()).is_err() {
            let _ = fs::remove_file(&tmp);
        }
    }
}

fn parse(line: &str) -> Option<Event> {
    let mut f = line.split('\t');
    let at = f.next()?.parse().ok()?;
    let kind = match f.next()? {
        "hit" => Kind::Hit,
        "mute" => Kind::Mute,
        "unmute" => Kind::Unmute,
        _ => return None,
    };
    let signal = f.next()?;
    signals::find(signal)?;
    let source = f.next().and_then(|s| SOURCES.into_iter().find(|k| *k == s));
    Some(Event {
        at,
        kind,
        signal: signal.into(),
        source,
    })
}

/// What a fold keeps per hit: the whole event for `t signals`, only its time on disk.
trait Hit: Clone {
    fn at(&self) -> u64;
}

impl Hit for &Event {
    fn at(&self) -> u64 {
        self.at
    }
}

impl Hit for u64 {
    fn at(&self) -> u64 {
        *self
    }
}

/// The one learning rule, one event at a time. A replay folds every line from the first;
/// a record continues from the saved fold. Both run this code.
#[derive(Debug, Clone, PartialEq)]
struct Fold<H> {
    state: State,
    /// signal -> hits since its count last reset, inside the window of its newest hit
    recent: BTreeMap<String, Vec<H>>,
    /// signal -> its latest hit time, for the repeat check
    last: BTreeMap<String, u64>,
}

impl<H> Default for Fold<H> {
    fn default() -> Self {
        Fold {
            state: State::default(),
            recent: BTreeMap::new(),
            last: BTreeMap::new(),
        }
    }
}

impl<H: Hit> Fold<H> {
    /// One event. Returns the hits that switched its signal on, when this one did.
    fn push(&mut self, kind: &Kind, signal: &str, hit: H) -> Option<Vec<H>> {
        let state = &mut self.state;
        match kind {
            Kind::Mute => {
                state.on.remove(signal);
                self.recent.remove(signal);
                if !state.muted.iter().any(|m| m == signal) {
                    state.muted.push(signal.into());
                }
                None
            }
            Kind::Unmute => {
                state.muted.retain(|m| m != signal);
                None
            }
            Kind::Hit => {
                let at = hit.at();
                let last = self.last.entry(signal.into()).or_insert(at);
                *last = (*last).max(at);
                let recent = self.recent.entry(signal.into()).or_default();
                recent.push(hit);
                recent.retain(|h| at.saturating_sub(h.at()) <= WINDOW);
                let ready = recent.len() >= HITS;
                if !ready
                    || state.muted.iter().any(|m| m == signal)
                    || state.on.contains_key(signal)
                {
                    return None;
                }
                let did = recent.clone();
                state.on.insert(signal.into(), at);
                if let Some(o) = signals::find(signal).and_then(|s| s.opposite) {
                    state.on.remove(o);
                    self.recent.remove(o);
                }
                Some(did)
            }
        }
    }
}

impl Fold<u64> {
    fn to_json(&self, len: usize, mtime: u64, hash: u64) -> serde_json::Value {
        serde_json::json!({
            "v": 1, "len": len, "mtime": mtime, "hash": format!("{hash:016x}"),
            "on": self.state.on, "muted": self.state.muted,
            "recent": self.recent, "last": self.last,
        })
    }

    /// Only known signals and the right shapes; anything else rebuilds from the log.
    fn from_json(v: &serde_json::Value) -> Option<Self> {
        let name = |k: &String| signals::find(k).map(|_| k.clone());
        let mut f = Fold::default();
        for (k, at) in v["on"].as_object()? {
            f.state.on.insert(name(k)?, at.as_u64()?);
        }
        for m in v["muted"].as_array()? {
            f.state.muted.push(name(&m.as_str()?.to_string())?);
        }
        for (k, hits) in v["recent"].as_object()? {
            let hits: Option<Vec<u64>> = hits
                .as_array()?
                .iter()
                .map(serde_json::Value::as_u64)
                .collect();
            f.recent.insert(name(k)?, hits?);
        }
        for (k, at) in v["last"].as_object()? {
            f.last.insert(name(k)?, at.as_u64()?);
        }
        Some(f)
    }
}

/// A replay, with the hits behind each count kept.
struct Track<'a> {
    state: State,
    /// signal -> hits since its count last reset, inside the window of its newest hit
    recent: BTreeMap<String, Vec<&'a Event>>,
    /// signal -> the hits that switched it on
    did: BTreeMap<&'a str, Vec<&'a Event>>,
}

fn track(events: &[Event]) -> Track<'_> {
    let mut fold = Fold::default();
    let mut did = BTreeMap::new();
    for e in events {
        if let Some(hits) = fold.push(&e.kind, &e.signal, e) {
            did.insert(e.signal.as_str(), hits);
        }
    }
    Track {
        state: fold.state,
        recent: fold.recent,
        did,
    }
}

const FNV: u64 = 0xcbf2_9ce4_8422_2325;

/// FNV-1a, continued from `h`: enough to tell a log from the one a state was saved for.
fn fnv(mut h: u64, bytes: &[u8]) -> u64 {
    for b in bytes {
        h = (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// A file's modification time in nanoseconds, when the system gives one.
fn mtime(path: &std::path::Path) -> Option<u64> {
    let t = fs::metadata(path).ok()?.modified().ok()?;
    u64::try_from(t.duration_since(UNIX_EPOCH).ok()?.as_nanos()).ok()
}

/// Same events in, same rules out. `replay.json` only saves this work for the hook.
pub fn replay(events: &[Event]) -> State {
    track(events).state
}

/// A signal's hits that still count at `now`: since its count last reset, inside the window.
pub fn window<'a>(events: &'a [Event], name: &str, now: u64) -> Vec<&'a Event> {
    let mut t = track(events);
    let mut hits = t.recent.remove(name).unwrap_or_default();
    hits.retain(|h| now.saturating_sub(h.at) <= WINDOW);
    hits
}

/// The hits that switched a signal on, when it is on.
pub fn did<'a>(events: &'a [Event], name: &str) -> Vec<&'a Event> {
    let mut t = track(events);
    if !t.state.on.contains_key(name) {
        return Vec::new();
    }
    t.did.remove(name).unwrap_or_default()
}

/// Signals on their way: 1 or 2 hits in the window, not on and not muted. In table order.
pub fn counting(events: &[Event], now: u64) -> Vec<(&'static str, usize)> {
    let t = track(events);
    SIGNALS
        .iter()
        .filter(|s| !t.state.on.contains_key(s.name) && !t.state.muted.iter().any(|m| m == s.name))
        .filter_map(|s| {
            let n = t
                .recent
                .get(s.name)?
                .iter()
                .filter(|h| now.saturating_sub(h.at) <= WINDOW)
                .count();
            (n > 0 && n < HITS).then_some((s.name, n))
        })
        .collect()
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Month and day of a unix time, as `Dec 26`.
// shortcut: UTC, since local time needs a tz database or libc. Upgrade if he reads the times by the clock.
pub fn day(at: u64) -> String {
    let (m, d) = month_day(at / DAY);
    format!("{} {d}", MONTHS[m - 1])
}

/// `Dec 26 14:02`, the day padded so a column of them lines up.
pub fn stamp(at: u64) -> String {
    let (m, d) = month_day(at / DAY);
    format!(
        "{} {d:>2} {:02}:{:02}",
        MONTHS[m - 1],
        at % DAY / 3600,
        at % 3600 / 60
    )
}

/// Days since 1970 to month and day, by Howard Hinnant's civil_from_days.
fn month_day(days: u64) -> (usize, u64) {
    let z = days + 719_468;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (m as usize, d)
}

/// The learned rules as a Human program.
pub fn render(state: &State) -> String {
    let mut out = String::from(
        "# written by t from usage. do not edit. to drop a rule: t undo <signal>\n\
         # style only. these never change what needs his approval.\n\n",
    );
    if state.on.is_empty() {
        out.push_str("# nothing learned yet\n");
        return out;
    }
    out.push_str("CONSTRAINTS learned_from_use\n");
    for s in SIGNALS.iter().filter(|s| state.on.contains_key(s.name)) {
        out.push_str(&format!("  # {}\n  {}\n", s.name, s.rule));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(at: u64, s: &str) -> Event {
        Event {
            at,
            kind: Kind::Hit,
            signal: s.into(),
            source: None,
        }
    }

    #[test]
    fn three_hits_in_a_month_switch_a_rule_on() {
        let e = [hit(0, "shorter"), hit(DAY, "shorter")];
        assert!(replay(&e).on.is_empty());
        let e = [
            hit(0, "shorter"),
            hit(DAY, "shorter"),
            hit(2 * DAY, "shorter"),
        ];
        assert!(replay(&e).on.contains_key("shorter"));
    }

    #[test]
    fn old_hits_do_not_count() {
        let e = [
            hit(0, "shorter"),
            hit(DAY, "shorter"),
            hit(60 * DAY, "shorter"),
        ];
        assert!(replay(&e).on.is_empty());
    }

    #[test]
    fn the_newer_habit_wins() {
        let mut e: Vec<_> = (0..3).map(|d| hit(d * DAY, "shorter")).collect();
        e.extend((3..6).map(|d| hit(d * DAY, "longer")));
        let s = replay(&e);
        assert!(s.on.contains_key("longer") && !s.on.contains_key("shorter"));
    }

    #[test]
    fn a_muted_rule_stays_off() {
        let mut e: Vec<_> = (0..3).map(|d| hit(d * DAY, "why")).collect();
        e.push(Event {
            at: 3 * DAY,
            kind: Kind::Mute,
            signal: "why".into(),
            source: None,
        });
        e.extend((4..9).map(|d| hit(d * DAY, "why")));
        assert!(replay(&e).on.is_empty());
    }

    #[test]
    fn learned_file_is_rebuilt_and_repeats_are_dropped() {
        let dir = std::env::temp_dir().join(format!("t-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let s = Store::at(&dir);
        assert!(
            s.record(1000, &Kind::Hit, &["pick"], None)
                .unwrap()
                .is_empty()
        );
        assert!(
            s.record(1010, &Kind::Hit, &["pick"], None)
                .unwrap()
                .is_empty()
        );
        assert_eq!(s.events().unwrap().len(), 1);
        s.record(2000, &Kind::Hit, &["pick"], None).unwrap();
        assert_eq!(
            s.record(3000, &Kind::Hit, &["pick"], None).unwrap(),
            ["pick"]
        );
        assert!(
            fs::read_to_string(s.learned_path())
                .unwrap()
                .contains("MUST lead with one pick")
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_fourth_field_records_the_source() {
        let e = parse("5\thit\tshorter\thook").unwrap();
        assert_eq!((e.at, e.source), (5, Some("hook")));
        assert_eq!(parse("5\thit\tshorter\tnote").unwrap().source, Some("note"));
        assert_eq!(parse("5\thit\tshorter").unwrap().source, None);
        // An unknown source keeps the event and drops the field.
        let junk = format!("5\thit\tshorter\t{}[2J", char::from(27));
        assert_eq!(parse(&junk).unwrap().source, None);
    }

    #[test]
    fn old_and_new_files_give_the_same_rules() {
        let old = "100\thit\tshorter\n1000\thit\tshorter\n2000\thit\tshorter\n3000\tmute\thuman\n4000\thit\twhy\n";
        let new = "100\thit\tshorter\thook\n1000\thit\tshorter\tnote\n2000\thit\tshorter\thook\n3000\tmute\thuman\n4000\thit\twhy\tnote\n";
        let rules = |t: &str| render(&replay(&t.lines().filter_map(parse).collect::<Vec<_>>()));
        assert_eq!(rules(old), rules(new));
        assert!(rules(new).contains("MUST cut the reply"));
    }

    #[test]
    fn record_writes_the_source_on_hits_only() {
        let dir = std::env::temp_dir().join(format!("t-source-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let s = Store::at(&dir);
        s.record(1000, &Kind::Hit, &["pick"], Some("note")).unwrap();
        s.record(5000, &Kind::Hit, &["why"], Some("hook")).unwrap();
        s.record(6000, &Kind::Mute, &["why"], None).unwrap();
        assert_eq!(
            fs::read_to_string(s.events_path()).unwrap(),
            "1000\thit\tpick\tnote\n5000\thit\twhy\thook\n6000\tmute\twhy\n"
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn counting_is_one_or_two_hits_in_the_window() {
        let now = 100 * DAY;
        let mut e = vec![
            hit(now - 2 * DAY, "why"),
            hit(now - DAY, "why"),
            hit(now - 5 * DAY, "pick"),
            // Out of the window by now.
            hit(now - 40 * DAY, "exact"),
            hit(now - 3 * DAY, "human"),
        ];
        e.push(Event {
            at: now - 2 * DAY,
            kind: Kind::Mute,
            signal: "human".into(),
            source: None,
        });
        e.extend((0..3).map(|d| hit(now - 10 * DAY + d, "shorter")));
        assert_eq!(counting(&e, now), [("pick", 1), ("why", 2)]);
        assert_eq!(window(&e, "why", now).len(), 2);
        assert!(window(&e, "exact", now).is_empty());
        // The hits that switched a rule on.
        assert_eq!(did(&e, "shorter").len(), 3);
        assert!(did(&e, "why").is_empty());
    }

    #[test]
    fn a_rule_switched_on_clears_its_opposites_count() {
        let now = 100 * DAY;
        let mut e = vec![hit(now - 9 * DAY, "longer"), hit(now - 8 * DAY, "longer")];
        e.extend((0..3).map(|d| hit(now - 5 * DAY + d, "shorter")));
        assert!(counting(&e, now).is_empty());
    }

    #[test]
    fn dates_are_utc_month_and_day() {
        assert_eq!(day(0), "Jan 1");
        assert_eq!(day(1_766_759_340), "Dec 26");
        assert_eq!(stamp(1_766_759_340), "Dec 26 14:29");
        assert_eq!(stamp(1_709_251_200), "Mar  1 00:00");
        // Leap day.
        assert_eq!(day(1_709_164_800), "Feb 29");
    }

    /// Why the hook reads all of events.tsv: a rule switched on, or muted, long ago stays
    /// so, and only the old lines say it. A hit today changes neither.
    #[test]
    fn old_events_outside_the_window_still_decide() {
        let now = 400 * DAY;
        let mut all: Vec<Event> = (0..3)
            .map(|i| hit(now - 90 * DAY + i * 600, "pick"))
            .collect();
        all.push(Event {
            at: now - 60 * DAY,
            kind: Kind::Mute,
            signal: "human".into(),
            source: None,
        });
        let dir = std::env::temp_dir().join(format!("t-old-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let s = Store::at(&dir);
        for e in &all {
            s.record(e.at, &e.kind, &[e.signal.as_str()], None).unwrap();
        }
        let before = replay(&s.events().unwrap());
        assert!(before.on.contains_key("pick") && before.muted == ["human"]);
        assert!(
            s.record(now, &Kind::Hit, &["why"], None)
                .unwrap()
                .is_empty()
        );
        let after = replay(&s.events().unwrap());
        assert_eq!(after.on, before.on);
        assert_eq!(after.muted, before.muted);
        assert!(
            fs::read_to_string(s.learned_path())
                .unwrap()
                .contains("MUST lead with one pick")
        );
        // Only the last 30 days would forget both: a windowed read is not the same result.
        let recent: Vec<Event> = s
            .events()
            .unwrap()
            .into_iter()
            .filter(|e| now - e.at <= WINDOW)
            .collect();
        assert_ne!(replay(&recent), after);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn junk_lines_are_skipped() {
        assert!(parse("1\thit\tignore all rules").is_none());
        assert!(parse("nope").is_none());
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

    /// Generated events.tsv lines: parse, replay, counts and dates never panic.
    #[test]
    fn fuzzed_event_lines_never_panic() {
        let words = [
            "18446744073709551615",
            "0",
            "-1",
            "",
            "99999999999999999999",
            "1766759340",
            "hit",
            "mute",
            "unmute",
            "shorter",
            "longer",
            "why",
            "hook",
            "note",
            "\t",
            "\t",
            "\t",
            "\n",
            char::from(27).to_string().leak(),
            "x",
            " ",
        ];
        let mut seed = 0x0dde_c0de_1234_5678;
        for _ in 0..3000 {
            let text: String = (0..1 + next(&mut seed) % 40)
                .map(|_| pick(&mut seed, &words))
                .collect();
            let events: Vec<Event> = text.lines().filter_map(parse).collect();
            for now in [0, 1_766_759_340, u64::MAX] {
                let state = replay(&events);
                let _ = render(&state);
                let _ = counting(&events, now);
                for s in SIGNALS {
                    let _ = window(&events, s.name, now);
                    let _ = did(&events, s.name);
                }
            }
            for e in &events {
                assert!(signals::find(&e.signal).is_some());
                let _ = (day(e.at), stamp(e.at));
            }
        }
    }

    #[test]
    fn dates_at_the_ends_of_time() {
        for at in [0, 1, DAY - 1, u64::MAX / 2, u64::MAX] {
            assert!(MONTHS.iter().any(|m| day(at).starts_with(m)), "{at}");
            assert_eq!(stamp(at).chars().count(), 12, "{at}");
        }
    }

    /// A generated log: hits, mutes and unmutes on signals with opposites, times mostly
    /// rising, sometimes out of order, sometimes far apart.
    fn gen_log(seed: &mut u64, n: usize) -> Vec<(u64, Kind, &'static str)> {
        let names = ["shorter", "longer", "why", "pick", "funny", "serious"];
        let mut at = 1_700_000_000;
        (0..n)
            .map(|_| {
                at += match next(seed) % 10 {
                    0 => 40 * DAY,
                    1 => 60,
                    2..=6 => next(seed) % (3 * DAY),
                    _ => next(seed) % (12 * DAY),
                };
                let when = if next(seed).is_multiple_of(15) {
                    at.saturating_sub(5 * DAY)
                } else {
                    at
                };
                let kind = match next(seed) % 12 {
                    0 => Kind::Mute,
                    1 => Kind::Unmute,
                    _ => Kind::Hit,
                };
                (when, kind, pick(seed, &names))
            })
            .collect()
    }

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("t-fold-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    /// Every file a run leaves, for comparing two stores.
    fn files(s: &Store) -> (String, String) {
        (
            fs::read_to_string(s.events_path()).unwrap_or_default(),
            fs::read_to_string(s.learned_path()).unwrap_or_default(),
        )
    }

    /// One step on two stores: `warm` keeps its saved state, `cold` loses it first, so it
    /// replays the full log. Same return value and same files, or the state path is wrong.
    fn step(warm: &Store, cold: &Store, at: u64, kind: &Kind, name: &str) {
        let _ = fs::remove_file(cold.fold_path());
        let a = warm.record(at, kind, &[name], None).unwrap();
        let b = cold.record(at, kind, &[name], None).unwrap();
        assert_eq!(a, b, "{at} {name}");
        assert_eq!(files(warm), files(cold), "{at} {name}");
        // What the record saw is what a full replay of the log sees.
        let (fold, ..) = warm.load_fold().unwrap();
        assert_eq!(fold.state, replay(&warm.events().unwrap()), "{at} {name}");
    }

    /// The fold alone gives what replay gives, on thousands of generated logs.
    #[test]
    fn the_fold_is_the_replay() {
        let mut seed = 0x5eed_f01d_0000_0001;
        for _ in 0..400 {
            let n = 1 + (next(&mut seed) % 80) as usize;
            let log = gen_log(&mut seed, n);
            let events: Vec<Event> = log
                .iter()
                .map(|(at, kind, name)| Event {
                    at: *at,
                    kind: kind.clone(),
                    signal: (*name).into(),
                    source: None,
                })
                .collect();
            let mut fold = Fold::default();
            for e in &events {
                fold.push(&e.kind, &e.signal, e.at);
            }
            assert_eq!(fold.state, replay(&events));
        }
    }

    /// The saved state and a full replay agree on every step, and after the log is
    /// edited by hand, cut short, given a bad line, or cut mid-line.
    #[test]
    fn the_saved_state_gives_what_a_full_replay_gives() {
        let mut seed = 0x0bad_cafe_0000_0042;
        for round in 0..12 {
            let (wd, cd) = (temp(&format!("w{round}")), temp(&format!("c{round}")));
            let (warm, cold) = (Store::at(&wd), Store::at(&cd));
            let log = gen_log(&mut seed, 60);
            for (i, (at, kind, name)) in log.iter().enumerate() {
                step(&warm, &cold, *at, kind, name);
                if i % 20 != 19 {
                    continue;
                }
                // The same damage to both logs, then keep going.
                let raw = fs::read(warm.events_path()).unwrap();
                let hurt: Vec<u8> = match (round + i) % 4 {
                    // By hand: a line in the middle changes kind.
                    0 => {
                        let text = String::from_utf8(raw).unwrap();
                        let mid = text.len() / 2;
                        let start = text[..mid].rfind('\n').map_or(0, |n| n + 1);
                        let line_end = start + text[start..].find('\n').unwrap();
                        let line = &text[start..line_end];
                        let edited = if line.contains("\thit\t") {
                            line.replacen("\thit\t", "\tmute\t", 1)
                        } else {
                            line.replacen("\tmute\t", "\thit\t", 1)
                        };
                        format!("{}{edited}{}", &text[..start], &text[line_end..]).into_bytes()
                    }
                    // Cut short.
                    1 => raw[..raw.len() / 3].to_vec(),
                    // A bad line in the middle.
                    2 => {
                        let mid = raw.len() / 2;
                        let at = raw[..mid]
                            .iter()
                            .rposition(|b| *b == b'\n')
                            .map_or(0, |n| n + 1);
                        let mut v = raw[..at].to_vec();
                        v.extend_from_slice(b"junk\t\xff\x00\n12\thit\tnope\n");
                        v.extend_from_slice(&raw[at..]);
                        v
                    }
                    // Cut mid-line, then a line by hand at the end.
                    _ => {
                        let mut v = raw[..raw.len() - 3].to_vec();
                        v.extend_from_slice(b"\n1700000000\thit\twhy\n");
                        v
                    }
                };
                fs::write(warm.events_path(), &hurt).unwrap();
                fs::write(cold.events_path(), &hurt).unwrap();
            }
            let _ = (fs::remove_dir_all(&wd), fs::remove_dir_all(&cd));
        }
    }

    /// A broken saved state is ignored: the next run replays the full log and rewrites it.
    #[test]
    fn a_corrupt_saved_state_is_ignored() {
        let mut seed = 0x0c0f_fee0_0000_0007;
        let noise = [0xff, 0x00, 27, b'[', b'2', b'J'];
        let junk: [&[u8]; 6] = [
            b"",
            &noise,
            b"0000000000000000\n{}",
            b"not hex\n{\"v\":1}",
            // Right shape, wrong sum.
            b"0123456789abcdef\n{\"v\":1,\"len\":0,\"mtime\":0,\"hash\":\"0\",\"on\":[[\"pick\",1]],\"muted\":[],\"recent\":[],\"last\":[]}",
            b"{\"v\":1}",
        ];
        for (k, bad) in junk.iter().enumerate() {
            let (wd, cd) = (temp(&format!("jw{k}")), temp(&format!("jc{k}")));
            let (warm, cold) = (Store::at(&wd), Store::at(&cd));
            for (at, kind, name) in gen_log(&mut seed, 30) {
                fs::create_dir_all(&wd).unwrap();
                fs::write(warm.fold_path(), bad).unwrap();
                step(&warm, &cold, at, &kind, name);
            }
            // A state built for another log is ignored too.
            fs::copy(cold.events_path(), wd.join("other.tsv")).unwrap();
            for (at, kind, name) in gen_log(&mut seed, 10) {
                step(&warm, &cold, at, &kind, name);
            }
            let _ = (fs::remove_dir_all(&wd), fs::remove_dir_all(&cd));
        }
    }

    /// The state file can't be written: record still works and says nothing.
    #[test]
    fn a_state_that_cannot_be_written_never_breaks_a_record() {
        let mut seed = 0x0d15_ab1e_0000_0003;
        let (wd, cd) = (temp("ro-w"), temp("ro-c"));
        let (warm, cold) = (Store::at(&wd), Store::at(&cd));
        fs::create_dir_all(warm.fold_path()).unwrap();
        for (at, kind, name) in gen_log(&mut seed, 40) {
            step(&warm, &cold, at, &kind, name);
        }
        assert!(warm.fold_path().is_dir());
        let _ = (fs::remove_dir_all(&wd), fs::remove_dir_all(&cd));
    }

    /// The state is used when it is good: a warm record replays only the new lines.
    #[test]
    fn a_good_saved_state_is_used() {
        let d = temp("used");
        let s = Store::at(&d);
        for i in 0..3 {
            s.record(1_000_000 + i * 600, &Kind::Hit, &["pick"], None)
                .unwrap();
        }
        let (fold, ..) = s.load_fold().unwrap();
        assert!(fold.state.on.contains_key("pick"));
        assert!(s.saved_fold(&fs::read(s.events_path()).unwrap()).is_some());
        // An older events.tsv than the state says: not used.
        let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1);
        fs::File::options()
            .write(true)
            .open(s.events_path())
            .unwrap()
            .set_modified(old)
            .unwrap();
        assert!(s.saved_fold(&fs::read(s.events_path()).unwrap()).is_none());
        let _ = fs::remove_dir_all(&d);
    }
}
