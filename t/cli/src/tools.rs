//! Which of his own tools the agent may rely on right now.

use std::process::Command;

pub struct Tool {
    pub name: &'static str,
    pub ready: bool,
    /// On PATH, ready or not.
    pub found: bool,
    pub detail: String,
}

/// rex is in use today. mill counts only once v1 is out.
pub fn check() -> Vec<Tool> {
    [("rex", 0), ("mill", 1)]
        .into_iter()
        .map(|(name, min)| judge(name, min, version(name)))
        .collect()
}

fn judge(name: &'static str, min: u64, found: Option<String>) -> Tool {
    let on_path = found.is_some();
    let (ready, detail) = match found.as_deref().map(|v| (v, major(v))) {
        None => (false, "not on PATH; do the work without it".into()),
        Some((v, Some((m, pre)))) if m >= min && !(pre && m == min && min > 0) => (true, v.into()),
        Some((v, _)) if min > 0 => (false, format!("{v}; wait for v{min}.0.0")),
        Some((v, _)) => (true, v.into()),
    };
    Tool {
        name,
        ready,
        found: on_path,
        detail,
    }
}

fn version(name: &str) -> Option<String> {
    let out = Command::new(name).arg("--version").output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let first = text.lines().next().unwrap_or("").trim();
    Some(if first.is_empty() {
        "unknown version".into()
    } else {
        first.into()
    })
}

/// Major number of the first x.y.z in the text, and whether it is a pre-release.
fn major(text: &str) -> Option<(u64, bool)> {
    text.split_whitespace().find_map(|w| {
        let w = w.trim_start_matches('v').trim_end_matches([',', ')']);
        let (core, pre) = w.split_once('-').map_or((w, false), |(c, _)| (c, true));
        let parts: Vec<u64> = core
            .split('.')
            .map(str::parse)
            .collect::<Result<_, _>>()
            .ok()?;
        (parts.len() == 3).then(|| (parts[0], pre))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mill_waits_for_v1() {
        let ready = |v: Option<&str>| judge("mill", 1, v.map(Into::into)).ready;
        assert!(!ready(None));
        assert!(!ready(Some("mill 0.4.2")));
        assert!(!ready(Some("mill v1.0.0-rc.1")));
        assert!(!ready(Some("mill dev")));
        assert!(ready(Some("mill v1.0.0")));
        assert!(ready(Some("mill 1.2.0 (abc123)")));
    }

    #[test]
    fn rex_works_at_any_version() {
        assert!(judge("rex", 0, Some("rex 2.3.0".into())).ready);
        assert!(judge("rex", 0, Some("rex dev".into())).ready);
        assert!(!judge("rex", 0, None).ready);
        assert!(!judge("rex", 0, None).found);
        assert!(judge("mill", 1, Some("mill 0.4.2".into())).found);
    }
}
