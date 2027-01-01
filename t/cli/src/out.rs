//! How t looks on a terminal. Every glyph and every SGR code t prints lives here.
//!
//! Two modes. `Txt` is today's bytes, for pipes and agents: nothing here touches it.
//! `Text` is for a terminal: state glyphs, weight, theme colors, rows cut to the width.
//! Colors come from the active dotfiles theme; a state the theme has no usable color
//! for falls back to rex's default for it. Glyph and weight carry the state too.

use std::collections::HashMap;
use std::io::IsTerminal;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    /// Not a terminal: today's bytes, exactly.
    Txt,
    /// A terminal, or `CLICOLOR_FORCE`: glyphs, weight, color, width.
    Text,
}

/// What a glyph or a piece of text means. Phases 2 to 4 print the ones phase 1 doesn't.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Style {
    On,
    Counting,
    Muted,
    Needs,
    Done,
    Failed,
    Waiting,
    Missing,
    Warn,
    /// `file:line`, section titles.
    Dim,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Depth {
    True,
    C256,
    C16,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Weight {
    Normal,
    Bold,
    Faint,
}

/// One color per slot. Theme key, rex `default` token value, 16-color SGR.
const SLOTS: [(&str, &str, u8); 6] = [
    ("blue", "#6EA8FE", 34),         // rex working
    ("bright_green", "#4BE37F", 92), // rex needs
    ("green", "#4E9E6E", 32),        // rex done
    ("red", "#F26B6B", 31),          // rex failed
    ("yellow", "#F5B94A", 33),       // rex warn
    ("fg_dim", "#8B91A1", 90),       // rex fg_dim
];
const BLUE: usize = 0;
const NEEDS: usize = 1;
const DONE: usize = 2;
const FAILED: usize = 3;
const WARN: usize = 4;
const DIM: usize = 5;

type Rgb = [u8; 3];

/// Glyph, ASCII form, color slot, weight.
fn look(s: Style) -> (&'static str, &'static str, usize, Weight) {
    match s {
        Style::On => ("●", "o", BLUE, Weight::Normal),
        Style::Counting => ("◌", ".", BLUE, Weight::Faint),
        Style::Muted => ("⊘", "-", DIM, Weight::Normal),
        Style::Needs => ("⚑", "!", NEEDS, Weight::Bold),
        Style::Done => ("✓", "v", DONE, Weight::Normal),
        Style::Failed => ("✗", "x", FAILED, Weight::Bold),
        Style::Waiting => ("◷", "w", BLUE, Weight::Normal),
        Style::Missing => ("○", "_", DIM, Weight::Normal),
        Style::Warn => ("", "", WARN, Weight::Normal),
        Style::Dim => ("", "", DIM, Weight::Normal),
    }
}

pub struct Out {
    pub mode: Mode,
    /// Any SGR at all. Off for `TERM=dumb`.
    sgr: bool,
    color: Option<Depth>,
    ascii: bool,
    width: usize,
    palette: [Rgb; 6],
}

impl Out {
    pub fn detect() -> Self {
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        Self::new(std::io::stdout().is_terminal(), &get)
    }

    pub(crate) fn new(tty: bool, env: &dyn Fn(&str) -> Option<String>) -> Self {
        let on = |k: &str| env(k).is_some_and(|v| v != "0");
        let no_color = env("NO_COLOR").is_some();
        // For `less -R`: color through a pipe. NO_COLOR still wins.
        let force = on("CLICOLOR_FORCE") && !no_color;
        let mode = if tty || force { Mode::Text } else { Mode::Txt };
        let term = env("TERM").unwrap_or_default();
        let sgr = mode == Mode::Text && (force || term != "dumb");
        let color = (sgr && !no_color).then(|| {
            // A 16-color TERM wins over an inherited COLORTERM: the Linux console has no 24-bit.
            match env("COLORTERM").as_deref() {
                _ if term == "linux" || term.ends_with("-16color") => Depth::C16,
                Some("truecolor" | "24bit") => Depth::True,
                _ => Depth::C256,
            }
        });
        let mut palette = SLOTS.map(|(_, hex, _)| rgb(hex).expect("rex fallback is #rrggbb"));
        // The theme is read only when a color will be printed from it.
        if matches!(color, Some(Depth::True | Depth::C256))
            && let Some(home) = env("HOME")
        {
            palette = theme_palette(&theme(Path::new(&home)));
        }
        Out {
            mode,
            sgr,
            color,
            ascii: mode == Mode::Text && on("T_ASCII"),
            // shortcut: COLUMNS or 80. No ioctl under unsafe_code = "forbid"; a terminal-size crate if this proves weak.
            // A pipe is never cut: an agent reads every word.
            width: if mode == Mode::Txt {
                usize::MAX
            } else {
                env("COLUMNS")
                    .and_then(|c| c.trim().parse().ok())
                    .filter(|&w| w > 0)
                    .unwrap_or(80)
            },
            palette,
        }
    }

    /// ASCII glyphs from the `ascii` setting. A pipe stays today's bytes.
    pub fn with_ascii(mut self, on: bool) -> Self {
        self.ascii = self.mode == Mode::Text && on;
        self
    }

    pub fn text(&self) -> bool {
        self.mode == Mode::Text
    }

    pub fn glyph(&self, s: Style) -> &'static str {
        let (g, a, _, _) = look(s);
        if self.ascii { a } else { g }
    }

    /// `s` in the style's weight and color. Plain when SGR is off.
    pub fn paint(&self, style: Style, s: &str) -> String {
        let (_, _, slot, weight) = look(style);
        let mut codes = Vec::new();
        if self.sgr {
            match weight {
                Weight::Bold => codes.push("1".to_string()),
                Weight::Faint => codes.push("2".to_string()),
                Weight::Normal => {}
            }
        }
        let [r, g, b] = self.palette[slot];
        match self.color {
            Some(Depth::True) => codes.push(format!("38;2;{r};{g};{b}")),
            Some(Depth::C256) => codes.push(format!("38;5;{}", ansi256([r, g, b]))),
            Some(Depth::C16) => codes.push(SLOTS[slot].2.to_string()),
            None => {}
        }
        if codes.is_empty() || s.is_empty() {
            return s.into();
        }
        format!("\x1b[{}m{s}\x1b[0m", codes.join(";"))
    }

    /// The state glyph, painted.
    pub fn mark(&self, s: Style) -> String {
        self.paint(s, self.glyph(s))
    }

    /// A row: `<indent><glyph> <name padded to 9> <detail>`, cut to the width.
    /// `None` leaves the glyph cell blank.
    pub fn row(&self, indent: &str, s: Option<Style>, name: &str, detail: &str) -> String {
        let head = format!("{indent}  {name:<9} ");
        let cut = fit(&format!("{head}{detail}"), self.width);
        let rest = cut.strip_prefix(head.as_str()).unwrap_or("");
        let g = s.map_or(" ".into(), |s| self.mark(s));
        format!("{indent}{g} {name:<9} {rest}\n")
    }

    /// A section title in capitals, with a count when there is one.
    pub fn title(&self, name: &str, count: Option<usize>) -> String {
        let t = count.map_or(name.to_string(), |n| format!("{name}  {n}"));
        format!("  {}\n", self.paint(Style::Dim, &t))
    }

    pub fn fit(&self, line: &str) -> String {
        fit(line, self.width)
    }

    /// `items` joined by `, `, dropping from the end with `+n` until `used` cells and the list fit.
    pub fn list(&self, used: usize, items: &[&str]) -> String {
        let room = self.width.saturating_sub(used);
        for keep in (1..=items.len()).rev() {
            let mut s = items[..keep].join(", ");
            if keep < items.len() {
                s.push_str(&format!(", +{}", items.len() - keep));
            }
            if s.chars().count() <= room {
                return s;
            }
        }
        self.fit(&items.join(", "))
    }
}

/// Cut a line to `width` cells on a word, with `…`. Rows never wrap.
// shortcut: one char is one cell. True for t's glyphs and rules; a wide char in a tool's version line would overrun.
fn fit(line: &str, width: usize) -> String {
    if line.chars().count() <= width {
        return line.into();
    }
    let hard: String = line.chars().take(width.saturating_sub(1)).collect();
    let soft = match hard.rfind(' ') {
        Some(i) if !hard[..i].trim().is_empty() => hard[..i].trim_end(),
        _ => hard.as_str(),
    };
    format!("{soft}…")
}

fn rgb(hex: &str) -> Option<Rgb> {
    let h = hex.strip_prefix('#')?;
    if h.len() != 6 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let ch = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some([ch(0)?, ch(2)?, ch(4)?])
}

/// The active theme's `colors.env` as key -> raw value. Empty when anything is missing.
fn theme(home: &Path) -> HashMap<String, String> {
    let dir = home.join("dotfiles/theme");
    let Ok(active) = std::fs::read_to_string(dir.join("active")) else {
        return HashMap::new();
    };
    let name = active.trim();
    if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') {
        return HashMap::new();
    }
    std::fs::read_to_string(dir.join("themes").join(name).join("colors.env"))
        .map(|t| parse_theme(&t))
        .unwrap_or_default()
}

/// Lines of `key=value`, value up to the first space. Comments and the rest are skipped.
fn parse_theme(text: &str) -> HashMap<String, String> {
    text.lines()
        .filter_map(|l| {
            let (k, v) = l.trim().split_once('=')?;
            let v = v.split_whitespace().next()?;
            (!k.starts_with('#')).then(|| (k.trim().into(), v.into()))
        })
        .collect()
}

/// Each slot's theme color when it resolves to `#rrggbb` (one `$key` hop), else rex's.
fn theme_palette(theme: &HashMap<String, String>) -> [Rgb; 6] {
    SLOTS.map(|(key, fallback, _)| {
        theme
            .get(key)
            .map(|v| v.strip_prefix('$').map_or(Some(v), |r| theme.get(r)))
            .and_then(|v| rgb(v?))
            .or_else(|| rgb(fallback))
            .expect("rex fallback is #rrggbb")
    })
}

/// Nearest of the 256 colors: the 6x6x6 cube or the gray ramp.
fn ansi256(c: Rgb) -> u8 {
    const LV: [u8; 6] = [0, 95, 135, 175, 215, 255];
    let near = |v: u8| (0..6).min_by_key(|&i| LV[i].abs_diff(v)).unwrap_or(0);
    let dist =
        |a: Rgb, b: Rgb| -> u32 { (0..3).map(|i| u32::from(a[i].abs_diff(b[i])).pow(2)).sum() };
    let (r, g, b) = (near(c[0]), near(c[1]), near(c[2]));
    let cube = 16 + 36 * r + 6 * g + b;
    let avg = (u32::from(c[0]) + u32::from(c[1]) + u32::from(c[2])) / 3;
    let gi = (avg.saturating_sub(3) / 10).min(23) as u8;
    let gv = 8 + 10 * gi;
    if dist([gv; 3], c) < dist([LV[r], LV[g], LV[b]], c) {
        232 + gi
    } else {
        cube as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Style; 10] = [
        Style::On,
        Style::Counting,
        Style::Muted,
        Style::Needs,
        Style::Done,
        Style::Failed,
        Style::Waiting,
        Style::Missing,
        Style::Warn,
        Style::Dim,
    ];

    fn out(tty: bool, vars: &[(&str, &str)]) -> Out {
        let map: HashMap<String, String> = vars
            .iter()
            .map(|(k, v)| ((*k).into(), (*v).into()))
            .collect();
        Out::new(tty, &|k| map.get(k).cloned().filter(|v| !v.is_empty()))
    }

    /// Every ESC must start a whole SGR sequence: ESC [ digits and ; then m.
    fn only_sgr(s: &str) -> bool {
        let b = s.as_bytes();
        let mut i = 0;
        while i < b.len() {
            if b[i] == 0x1b {
                let mut j = i + 1;
                if b.get(j) != Some(&b'[') {
                    return false;
                }
                j += 1;
                while b.get(j).is_some_and(|c| c.is_ascii_digit() || *c == b';') {
                    j += 1;
                }
                if b.get(j) != Some(&b'm') {
                    return false;
                }
                i = j;
            }
            i += 1;
        }
        true
    }

    #[test]
    fn mode_follows_the_terminal_and_the_switches() {
        assert_eq!(out(false, &[]).mode, Mode::Txt);
        assert_eq!(out(true, &[]).mode, Mode::Text);
        let forced = out(false, &[("CLICOLOR_FORCE", "1")]);
        assert_eq!(forced.mode, Mode::Text);
        assert!(forced.color.is_some());
        assert_eq!(out(false, &[("CLICOLOR_FORCE", "0")]).mode, Mode::Txt);
        // NO_COLOR beats CLICOLOR_FORCE; in a pipe that is today's bytes.
        assert_eq!(
            out(false, &[("CLICOLOR_FORCE", "1"), ("NO_COLOR", "1")]).mode,
            Mode::Txt
        );
        let nc = out(true, &[("NO_COLOR", "1")]);
        assert_eq!((nc.mode, nc.sgr, nc.color), (Mode::Text, true, None));
        let dumb = out(true, &[("TERM", "dumb")]);
        assert_eq!((dumb.mode, dumb.sgr, dumb.color), (Mode::Text, false, None));
        assert!(
            out(true, &[("TERM", "dumb"), ("CLICOLOR_FORCE", "1")])
                .color
                .is_some()
        );
        // T_ASCII never changes piped bytes.
        assert!(!out(false, &[("T_ASCII", "1")]).ascii);
        assert!(out(true, &[("T_ASCII", "1")]).ascii);
        assert!(!out(true, &[("T_ASCII", "0")]).ascii);
    }

    #[test]
    fn color_depth_follows_the_terminal() {
        let d = |v: &[(&str, &str)]| out(true, v).color;
        assert_eq!(d(&[("COLORTERM", "truecolor")]), Some(Depth::True));
        assert_eq!(d(&[("COLORTERM", "24bit")]), Some(Depth::True));
        assert_eq!(d(&[("TERM", "xterm-256color")]), Some(Depth::C256));
        assert_eq!(d(&[("TERM", "linux")]), Some(Depth::C16));
        assert_eq!(d(&[("TERM", "xterm-16color")]), Some(Depth::C16));
        assert_eq!(
            d(&[("TERM", "linux"), ("COLORTERM", "truecolor")]),
            Some(Depth::C16)
        );
        let slots: Vec<String> = [
            Style::On,
            Style::Needs,
            Style::Done,
            Style::Failed,
            Style::Warn,
            Style::Dim,
        ]
        .iter()
        .map(|s| out(true, &[("TERM", "linux")]).paint(*s, "x"))
        .collect();
        assert_eq!(
            slots,
            [
                "\x1b[34mx\x1b[0m",
                "\x1b[1;92mx\x1b[0m",
                "\x1b[32mx\x1b[0m",
                "\x1b[1;31mx\x1b[0m",
                "\x1b[33mx\x1b[0m",
                "\x1b[90mx\x1b[0m"
            ]
        );
    }

    #[test]
    fn rex_fallbacks_are_pinned() {
        let o = out(true, &[("COLORTERM", "truecolor")]);
        assert_eq!(o.palette, theme_palette(&HashMap::new()));
        assert_eq!(rgb(SLOTS[NEEDS].1), Some([0x4B, 0xE3, 0x7F]));
        let hex: Vec<&str> = SLOTS.iter().map(|s| s.1).collect();
        assert_eq!(
            hex,
            [
                "#6EA8FE", "#4BE37F", "#4E9E6E", "#F26B6B", "#F5B94A", "#8B91A1"
            ]
        );
        assert_eq!(
            o.paint(Style::Needs, "⚑"),
            "\x1b[1;38;2;75;227;127m⚑\x1b[0m"
        );
        assert_eq!(o.paint(Style::Done, "✓"), "\x1b[38;2;78;158;110m✓\x1b[0m");
    }

    #[test]
    fn theme_colors_win_per_state() {
        let home = std::env::temp_dir().join(format!("t-theme-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let dir = home.join("dotfiles/theme/themes/fixture");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(home.join("dotfiles/theme/active"), "fixture\n").unwrap();
        std::fs::write(
            dir.join("colors.env"),
            "# comment\nblue=#7A99AC  # 5425 C\nlime=#C2E189\nbright_green=$lime\n\
             green=$nothing\nred=#E04E3\nyellow=$fg_dim\nfg_dim=#83786F\n",
        )
        .unwrap();
        let o = out(
            true,
            &[("COLORTERM", "truecolor"), ("HOME", home.to_str().unwrap())],
        );
        assert_eq!(o.palette[BLUE], [0x7A, 0x99, 0xAC]);
        // One $key hop resolves.
        assert_eq!(o.palette[NEEDS], [0xC2, 0xE1, 0x89]);
        // A reference to nothing and a bad hex fall back to rex for that state alone.
        assert_eq!(o.palette[DONE], rgb("#4E9E6E").unwrap());
        assert_eq!(o.palette[FAILED], rgb("#F26B6B").unwrap());
        assert_eq!(o.palette[WARN], [0x83, 0x78, 0x6F]);
        assert_eq!(o.palette[DIM], [0x83, 0x78, 0x6F]);
        // No color, no theme read; the 16 named slots ignore it.
        assert_eq!(
            out(true, &[("NO_COLOR", "1"), ("HOME", home.to_str().unwrap())]).palette,
            theme_palette(&HashMap::new())
        );
        // A missing folder falls back for all.
        std::fs::remove_dir_all(&home).unwrap();
        let o = out(
            true,
            &[("COLORTERM", "truecolor"), ("HOME", home.to_str().unwrap())],
        );
        assert_eq!(o.palette, theme_palette(&HashMap::new()));
    }

    #[test]
    fn glyphs_are_one_cell_and_never_emoji() {
        let o = out(true, &[]);
        let a = out(true, &[("T_ASCII", "1")]);
        let mut seen = Vec::new();
        for s in ALL {
            for g in [o.glyph(s), a.glyph(s)] {
                if g.is_empty() {
                    continue;
                }
                let c: Vec<char> = g.chars().collect();
                assert_eq!(c.len(), 1, "{s:?} {g}");
                let u = c[0] as u32;
                // East Asian wide and fullwidth blocks, emoji blocks and the emoji selector.
                let wide = matches!(u, 0x1100..=0x115F | 0x2E80..=0xA4CF | 0xAC00..=0xD7A3
                    | 0xF900..=0xFAFF | 0xFE00..=0xFE6F | 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6 | 0x1F000..=0x1FAFF);
                // Unicode emoji with a default emoji form in these blocks.
                let emoji = matches!(
                    u,
                    0x2614 | 0x2615 | 0x2648
                        ..=0x2653
                            | 0x267F
                            | 0x2693
                            | 0x26A1
                            | 0x26AA
                            | 0x26AB
                            | 0x26BD
                            | 0x26BE
                            | 0x2705
                            | 0x270A
                            | 0x270B
                            | 0x2728
                            | 0x274C
                );
                assert!(!wide && !emoji, "{s:?} {g}");
                assert!(!seen.contains(&g), "{s:?} reuses {g}");
                seen.push(g);
            }
        }
        assert_eq!(seen.len(), 16);
        // East Asian width per UAX 11: neutral, except v1's ● and ○, which are ambiguous (one cell outside CJK).
        let ambiguous = ['●', '○'];
        for s in ALL {
            if let Some(c) = o.glyph(s).chars().next() {
                assert!(
                    c.is_ascii()
                        || ambiguous.contains(&c)
                        || matches!(c, '◌' | '⊘' | '⚑' | '✓' | '✗' | '◷')
                );
            }
        }
    }

    #[test]
    fn state_shows_without_color() {
        let o = out(true, &[("NO_COLOR", "1")]);
        for s in ALL {
            assert!(!o.paint(s, "x").contains("38;"), "{s:?}");
        }
        assert_eq!(o.paint(Style::Needs, "⚑"), "\x1b[1m⚑\x1b[0m");
        assert_eq!(o.paint(Style::Failed, "✗"), "\x1b[1m✗\x1b[0m");
        assert_eq!(o.paint(Style::Done, "✓"), "✓");
        assert_eq!(o.mark(Style::Muted), "⊘");
        let dumb = out(true, &[("TERM", "dumb")]);
        assert!(ALL.iter().all(|s| !dumb.paint(*s, "x").contains('\x1b')));
        assert_eq!(dumb.glyph(Style::Needs), "⚑");
        let ascii = out(true, &[("T_ASCII", "1"), ("NO_COLOR", "1")]);
        assert_eq!(ascii.mark(Style::Needs), "\x1b[1m!\x1b[0m");
    }

    #[test]
    fn output_is_sgr_only() {
        for vars in [
            &[("COLORTERM", "truecolor")][..],
            &[],
            &[("TERM", "linux")],
            &[("NO_COLOR", "1")],
        ] {
            let o = out(true, vars);
            for s in ALL {
                let row = o.row("  ", Some(s), "name", "detail");
                assert!(
                    only_sgr(&row) && only_sgr(&o.title("TOOLS", None)),
                    "{vars:?} {s:?} {row:?}"
                );
            }
        }
        assert!(!only_sgr("\x1b]0;title\x07"));
        assert!(!only_sgr("\x1b[2J"));
    }

    #[test]
    fn rows_are_cut_on_a_word() {
        assert_eq!(fit("short", 80), "short");
        assert_eq!(
            fit("  ● shorter   MUST cut the reply", 26),
            "  ● shorter   MUST cut…"
        );
        assert_eq!(fit("abcdefghij", 5), "abcd…");
        let o = out(true, &[("COLUMNS", "40"), ("NO_COLOR", "1")]);
        let row = o.row(
            "  ",
            Some(Style::On),
            "shorter",
            "MUST cut the reply to half of what you planned",
        );
        assert_eq!(row, "  ● shorter   MUST cut the reply to…\n");
        assert!(row.trim_end().chars().count() <= 40);
        assert_eq!(out(true, &[("COLUMNS", "x")]).width, 80);
        assert_eq!(out(true, &[]).row("", None, "why", "a"), "  why       a\n");
    }

    #[test]
    fn a_pipe_is_never_cut_and_lists_drop_from_the_end() {
        let long = "x ".repeat(200);
        assert_eq!(out(false, &[("COLUMNS", "20")]).fit(&long), long);
        let o = out(true, &[("COLUMNS", "33")]);
        let items = ["shorter", "too long", "tldr", "condense", "less words"];
        assert_eq!(o.list(12, &items), "shorter, too long, +3");
        assert_eq!(out(true, &[]).list(12, &items), items.join(", "));
        assert_eq!(out(false, &[]).list(12, &items), items.join(", "));
    }

    #[test]
    fn nearest_256() {
        assert_eq!(ansi256([0, 0, 0]), 16);
        assert_eq!(ansi256([255, 255, 255]), 231);
        assert_eq!(ansi256([128, 128, 128]), 244);
        assert_eq!(ansi256([0x4B, 0xE3, 0x7F]), 78);
    }

    /// Escape codes live in this file only.
    #[test]
    fn no_escape_code_outside_out_rs() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let esc = ["\\x1b", "\\u{1b}", "\\033", "\\u001b", "\\e[", "\u{1b}"];
        for dir in ["src", "tests"] {
            let Ok(files) = std::fs::read_dir(root.join(dir)) else {
                continue;
            };
            for f in files.flatten() {
                let p = f.path();
                if p.extension().is_some_and(|e| e == "rs") && !p.ends_with("src/out.rs") {
                    let text = std::fs::read_to_string(&p).unwrap();
                    for e in esc {
                        assert!(!text.contains(e), "{} has {e:?}", p.display());
                    }
                }
            }
        }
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

    /// Generated lines and widths: a cut row never runs past the width and never panics.
    #[test]
    fn fuzzed_cuts_stay_inside_the_width() {
        let words = [
            "a",
            "word",
            " ",
            "  ",
            "\u{e9}",
            "\u{25cf}",
            "\u{2026}",
            "x".repeat(30).leak(),
            "\u{4e2d}",
        ];
        let mut seed = 0xfeed_beef_cafe_f00d;
        for _ in 0..5000 {
            let line: String = (0..next(&mut seed) % 40)
                .map(|_| pick(&mut seed, &words))
                .collect();
            let w = (next(&mut seed) % 90) as usize;
            assert!(fit(&line, w).chars().count() <= w.max(1), "{line:?} at {w}");
            let cols = w.to_string();
            let out = Out::new(true, &|k| (k == "COLUMNS").then(|| cols.clone()));
            let items: Vec<&str> = line.split(' ').collect();
            let _ = out.list((next(&mut seed) % 100) as usize, &items);
            let _ = out.row("  ", Some(Style::Needs), &line, &line);
        }
    }
}
