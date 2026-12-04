//! The shell's `/`: Galaxia's home, and paths resolved chroot-style inside it, as `DianaShSandbox.TryResolve`
//! resolves them. A walled garden, not a security boundary: see `man hier` and EmuSen_DianaSh.md §12.1.

use dianash_module::abi::{RESOLVE_READ, RESOLVE_REMOVE, RESOLVE_WRITE};
use emusen_galaxia::path_key;
use emusen_galaxia::tree;
use std::collections::VecDeque;
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

const MAX_SYMLINK_HOPS: u32 = 40;

/// Where `/` is: the host's root when it named one, else Galaxia's home, read on every call so that a moved override takes effect at once.
#[derive(Clone, Debug, Default)]
pub struct Sandbox {
    pub root: Option<String>,
}

impl Sandbox {
    pub fn root(&self) -> String {
        self.root.clone().unwrap_or_else(|| tree::tree().home().to_string_lossy().into_owned())
    }

    /// A path as the shell takes it: a leading `/` is the sandbox's root unless the path is already a real one inside it.
    pub fn resolve(&self, requested: &str) -> (bool, String) {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from(self.root()));
        self.resolve_from(requested, &cwd, RESOLVE_READ)
    }

    /// Resolves `requested` against an explicit working directory and `RESOLVE_{READ,WRITE,REMOVE}` flags.
    pub fn resolve_from(&self, requested: &str, cwd: &Path, flags: u32) -> (bool, String) {
        let root = self.root();
        let follow_final = (flags & (RESOLVE_READ | RESOLVE_WRITE)) != 0 || (flags & RESOLVE_REMOVE) == 0;
        let looks_rooted = requested.starts_with('/') || requested.starts_with('\\');
        if looks_rooted {
            let as_is = path_key::key_from(Path::new(requested), Path::new(&root)).to_string_lossy().into_owned();
            if self.within(&as_is, &root).is_some() {
                let ok = self.canonical_within(&as_is, &root, follow_final);
                return (ok, as_is);
            }
        }
        let base = if looks_rooted { PathBuf::from(&root) } else { cwd.to_path_buf() };
        let mut effective = if looks_rooted { requested.trim_start_matches(['/', '\\']) } else { requested };
        if effective.is_empty() {
            effective = ".";
        }
        let candidate = path_key::key_from(Path::new(effective), &base).to_string_lossy().into_owned();
        let ok = self.within(&candidate, &root).is_some() && self.canonical_within(&candidate, &root, follow_final);
        (ok, candidate)
    }

    /// Verifies that the canonical target of `candidate` stays inside the canonical sandbox `root`.
    fn canonical_within(&self, candidate: &str, root: &str, follow_final: bool) -> bool {
        let Some(canon_root) = canonicalize_deepest(Path::new(root), true) else {
            return false;
        };
        let Some(canon_cand) = canonicalize_deepest(Path::new(candidate), follow_final) else {
            return false;
        };
        inside(&canon_cand, &canon_root)
    }

    /// The root with every link along it followed, where that differs from the root as spelled (§13.11).
    fn resolved(root: &str) -> Option<String> {
        let real = strip_verbatim(std::fs::canonicalize(root).ok()?);
        (real != root).then_some(real)
    }

    /// Whether a real path lies under the root as spelled, or as the system resolves its links: a working directory
    /// reached through a link reads resolved (`/var` is `/private/var` on macOS), and is the same directory.
    fn within(&self, candidate: &str, root: &str) -> Option<String> {
        if inside(candidate, root) {
            return Some(root.to_string());
        }
        Self::resolved(root).filter(|real| inside(candidate, real))
    }

    /// A real path back to the shell's `/` form; one outside the root is given as it is.
    pub fn display(&self, real: &str) -> String {
        let root = self.root();
        let Some(root) = self.within(real, &root) else { return real.to_string() };
        if real.eq_ignore_ascii_case(&root) {
            return "/".to_string();
        }
        let rest: String = real.chars().skip(root.chars().count() + 1).collect();
        format!("/{}", rest.replace(std::path::MAIN_SEPARATOR, "/"))
    }

    /// The words a path above the root is refused with.
    pub fn outside(&self, requested: &str) -> String {
        format!("'{requested}' is outside the project sandbox ({})", self.root())
    }
}

/// Strips Windows extended verbatim prefix (`\\?\`) so paths compare cleanly.
fn strip_verbatim(path: PathBuf) -> String {
    let text = path.to_string_lossy().into_owned();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => rest.to_string(),
        _ => text,
    }
}

/// Drops trailing path separators while preserving a bare filesystem root.
fn trim_trailing_sep(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    let trimmed = text.trim_end_matches(['/', '\\']);
    if trimmed.is_empty() {
        path.to_path_buf()
    } else if cfg!(windows) && trimmed.len() == 2 && trimmed.as_bytes()[1] == b':' {
        PathBuf::from(format!("{trimmed}\\"))
    } else {
        PathBuf::from(trimmed)
    }
}

enum Step {
    Prefix(OsString),
    Root,
    Parent,
    Normal(OsString),
}

fn path_steps(path: &Path) -> Vec<Step> {
    let mut out = Vec::new();
    for comp in path.components() {
        match comp {
            Component::Prefix(p) => out.push(Step::Prefix(p.as_os_str().to_os_string())),
            Component::RootDir => out.push(Step::Root),
            Component::CurDir => {}
            Component::ParentDir => out.push(Step::Parent),
            Component::Normal(s) => out.push(Step::Normal(s.to_os_string())),
        }
    }
    out
}

/// Walks components left-to-right in POSIX VFS order so `..` pops only after symlink expansion.
fn canonicalize_deepest(path: &Path, follow_final: bool) -> Option<String> {
    let clean = trim_trailing_sep(path);
    let mut queue: VecDeque<Step> = path_steps(&clean).into();
    let mut acc = PathBuf::new();
    let mut hops = 0u32;
    while let Some(step) = queue.pop_front() {
        match step {
            Step::Prefix(p) => {
                acc = PathBuf::from(p);
            }
            Step::Root => {
                let prefix = acc.components().next().and_then(|c| match c {
                    Component::Prefix(p) => Some(p.as_os_str().to_os_string()),
                    _ => None,
                });
                acc = prefix.map(PathBuf::from).unwrap_or_default();
                acc.push(std::path::MAIN_SEPARATOR_STR);
            }
            Step::Parent => {
                acc.pop();
            }
            Step::Normal(seg) => {
                acc.push(&seg);
                let should_follow = follow_final || !queue.is_empty();
                if should_follow {
                    if let Ok(meta) = std::fs::symlink_metadata(&acc) {
                        if meta.file_type().is_symlink() {
                            hops += 1;
                            if hops > MAX_SYMLINK_HOPS {
                                return None;
                            }
                            let target = std::fs::read_link(&acc).ok()?;
                            acc.pop();
                            for next in path_steps(&target).into_iter().rev() {
                                queue.push_front(next);
                            }
                        }
                    }
                }
            }
        }
    }
    Some(strip_verbatim(acc))
}

/// Whether paths that differ only by case name one file: the file systems Windows and macOS make by default; not Linux's.
pub const IGNORES_CASE: bool = cfg!(any(windows, target_os = "macos"));

/// `IsInsideRoot`: the root itself or below it, ignoring case only where the file system does (§16 Q15).
pub fn inside(candidate: &str, root: &str) -> bool {
    let below = format!("{root}{}", std::path::MAIN_SEPARATOR);
    if IGNORES_CASE {
        candidate.eq_ignore_ascii_case(&root) || candidate.to_uppercase().starts_with(&below.to_uppercase())
    } else {
        candidate == root || candidate.starts_with(&below)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_working_directory_reached_through_a_link_to_the_root_is_inside_it() {
        let temp = std::env::temp_dir().join(format!("dianash-link-root-{}", std::process::id()));
        let real = temp.join("real");
        std::fs::create_dir_all(real.join("home/sub")).unwrap();
        std::os::unix::fs::symlink(&real, temp.join("link")).unwrap();
        let spelled = temp.join("link/home").to_string_lossy().into_owned();
        let resolved = std::fs::canonicalize(real.join("home")).unwrap().to_string_lossy().into_owned();
        let sandbox = Sandbox { root: Some(spelled.clone()) };
        // The system names a directory entered through the link by its resolved path, as getcwd does.
        assert_eq!(sandbox.resolve(&format!("{resolved}/sub/a.txt")), (true, format!("{resolved}/sub/a.txt")));
        assert_eq!(sandbox.display(&format!("{resolved}/sub")), "/sub");
        assert_eq!(sandbox.display(&resolved), "/");
        assert_eq!(sandbox.resolve(&format!("{spelled}/sub")), (true, format!("{spelled}/sub")));
        // A sibling of the resolved root is still outside.
        let sibling = std::fs::canonicalize(&real).unwrap().join("other").to_string_lossy().into_owned();
        assert!(!sandbox.within(&sibling, &spelled).is_some());
        let _ = std::fs::remove_dir_all(&temp);
    }

    #[test]
    fn a_rooted_path_is_the_sandbox_root_unless_it_is_already_inside() {
        let sandbox = Sandbox { root: Some("/r/home".to_string()) };
        assert_eq!(sandbox.resolve("/Logs/a.txt"), (true, "/r/home/Logs/a.txt".to_string()));
        assert_eq!(sandbox.resolve("/r/home/Logs"), (true, "/r/home/Logs".to_string()));
        assert_eq!(sandbox.resolve("/"), (true, "/r/home".to_string()));
        assert_eq!(sandbox.resolve("/../x"), (false, "/r/x".to_string()));
        assert_eq!(sandbox.display("/r/home/Logs/a.txt"), "/Logs/a.txt");
        assert_eq!(sandbox.display("/r/home"), "/");
    }

    #[test]
    fn a_sibling_differing_from_the_root_only_by_case_is_outside_it() {
        assert_eq!(inside("/r/HOME/x", "/r/home"), IGNORES_CASE);
        assert_eq!(inside("/r/HOME", "/r/home"), IGNORES_CASE);
        assert!(inside("/r/home/x", "/r/home"));
        assert!(!inside("/r/homex", "/r/home"));
        // Refused as it is, the path is read chroot-style, inside the root, and never reaches the sibling.
        let sandbox = Sandbox { root: Some("/r/home".to_string()) };
        let expected = if IGNORES_CASE { "/r/HOME/secret" } else { "/r/home/r/HOME/secret" };
        assert_eq!(sandbox.resolve("/r/HOME/secret"), (true, expected.to_string()));
    }

    #[test]
    fn symlinks_escaping_sandbox_and_dangling_targets_are_rejected() {
        let temp = std::env::temp_dir().join(format!("dianash-symlink-sec-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp);
        let root = temp.join("home");
        let outside = temp.join("outside");
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("data.txt"), "top").unwrap();
        std::os::unix::fs::symlink(&outside, root.join("esc_dir")).unwrap();
        std::os::unix::fs::symlink(outside.join("new.txt"), root.join("dangling_out")).unwrap();
        std::os::unix::fs::symlink(root.join("sub/new.txt"), root.join("dangling_in")).unwrap();
        std::os::unix::fs::symlink(root.join("loop_a"), root.join("loop_b")).unwrap();
        std::os::unix::fs::symlink(root.join("loop_b"), root.join("loop_a")).unwrap();
        std::os::unix::fs::symlink("/tmp", root.join("sub/shallow")).unwrap();
        std::os::unix::fs::symlink("shallow/../escaped.txt", root.join("sub/trick")).unwrap();
        let sandbox = Sandbox { root: Some(root.to_string_lossy().into_owned()) };

        assert!(!sandbox.resolve_from("/esc_dir/data.txt", &root, RESOLVE_READ).0);
        assert!(!sandbox.resolve_from("/esc_dir/new.txt", &root, RESOLVE_WRITE).0);
        assert!(!sandbox.resolve_from(&format!("{}/esc_dir/data.txt", root.display()), &root, RESOLVE_READ).0);
        assert!(!sandbox.resolve_from("/dangling_out", &root, RESOLVE_WRITE).0);
        assert!(!sandbox.resolve_from("/dangling_out/", &root, RESOLVE_WRITE).0);
        assert!(!sandbox.resolve_from("/dangling_out", &root, RESOLVE_READ).0);
        assert!(sandbox.resolve_from("/dangling_out", &root, RESOLVE_REMOVE).0);
        assert!(sandbox.resolve_from("/dangling_in", &root, RESOLVE_WRITE).0);
        assert!(!sandbox.resolve_from("/loop_a", &root, RESOLVE_READ).0);
        assert!(!sandbox.resolve_from("/sub/trick", &root, RESOLVE_WRITE).0);
        assert!(!sandbox.resolve_from("/sub/trick", &root, RESOLVE_READ).0);
        let _ = std::fs::remove_dir_all(&temp);
    }
}
