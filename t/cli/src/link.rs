//! Point every agent at the one copy of the t skill.

use std::io;
use std::path::{Path, PathBuf};

/// Where agents look for skills, under the home folder.
/// `.agents` is the shared location (Codex, pi and others). Claude Code reads its own.
pub const FOLDERS: &[&str] = &[".agents/skills", ".claude/skills"];

pub enum Link {
    Made(PathBuf),
    Already(PathBuf),
    /// Something else is there. It is his, so it stays.
    Taken(PathBuf),
}

pub fn source() -> PathBuf {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../skills/t");
    path.canonicalize().unwrap_or(path)
}

pub fn link(home: &Path, source: &Path) -> io::Result<Vec<Link>> {
    if !source.join("SKILL.md").is_file() {
        return Err(io::Error::other(format!(
            "no t skill at {}. Put the repo back there, or reinstall t from where it is now",
            source.display()
        )));
    }
    FOLDERS
        .iter()
        .map(|folder| {
            let dir = home.join(folder);
            let at = dir.join("t");
            if at.symlink_metadata().is_ok() {
                return Ok(if same(&at, source) {
                    Link::Already(at)
                } else {
                    Link::Taken(at)
                });
            }
            std::fs::create_dir_all(&dir)?;
            symlink(source, &at)?;
            Ok(Link::Made(at))
        })
        .collect()
}

/// Links that something else holds, a dangling link included. Changes nothing.
pub fn taken(home: &Path, source: &Path) -> Vec<PathBuf> {
    FOLDERS
        .iter()
        .map(|f| home.join(f).join("t"))
        .filter(|at| at.symlink_metadata().is_ok() && !same(at, source))
        .collect()
}

fn same(at: &Path, source: &Path) -> bool {
    at.canonicalize().is_ok_and(|p| p == source)
}

#[cfg(unix)]
fn symlink(from: &Path, to: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(from, to)
}

#[cfg(windows)]
fn symlink(from: &Path, to: &Path) -> io::Result<()> {
    std::os::windows::fs::symlink_dir(from, to)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_once_and_never_overwrites() {
        let home = std::env::temp_dir().join(format!("t-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join(".claude/skills/t")).unwrap();
        let src = source();
        assert_eq!(src.file_name().unwrap(), "t");
        let first = link(&home, &src).unwrap();
        assert!(matches!(&first[0], Link::Made(p) if *p == home.join(".agents/skills/t")));
        assert!(matches!(&first[1], Link::Taken(p) if *p == home.join(".claude/skills/t")));
        assert_eq!(home.join(".agents/skills/t").canonicalize().unwrap(), src);
        assert!(home.join(".agents/skills/t/SKILL.md").is_file());
        assert!(!home.join(".agents/skills/clone").exists());
        assert!(matches!(link(&home, &src).unwrap()[0], Link::Already(_)));
        assert_eq!(taken(&home, &src), [home.join(".claude/skills/t")]);
        std::fs::remove_dir_all(&home).unwrap();
    }
}
