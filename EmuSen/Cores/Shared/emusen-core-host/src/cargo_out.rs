//! Locates Cargo build outputs across pre-1.100 (`deps/`, `examples/`) and 1.100+ (`build/<pkg>/<hash>/out/`) layouts.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Platform shared-library filename for `stem` (`lib<stem>.so`, `lib<stem>.dylib`, `<stem>.dll`).
pub fn cdylib_filename(stem: &str) -> String {
    emusen_core_entry::built_name(stem)
}

/// Returns Cargo's active `<profile>` directory for a running test or example binary.
pub fn profile_dir(exe: &Path) -> PathBuf {
    let parent = exe.parent().unwrap_or(exe);
    match parent.file_name().and_then(OsStr::to_str) {
        Some("deps" | "examples") => parent.parent().unwrap_or(parent).to_path_buf(),
        Some("out") => parent
            .parent()
            .and_then(Path::parent)
            .and_then(Path::parent)
            .filter(|dir| dir.file_name().and_then(OsStr::to_str) == Some("build"))
            .and_then(Path::parent)
            .unwrap_or(parent)
            .to_path_buf(),
        _ => parent.to_path_buf(),
    }
}

fn mtime(path: &Path) -> SystemTime {
    std::fs::metadata(path).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH)
}

fn newest_in_build(profile: &Path, pkg: &str, filename: &str, hashed: bool) -> Option<(PathBuf, SystemTime)> {
    let entries = std::fs::read_dir(profile.join("build").join(pkg)).ok()?;
    let split = filename.rsplit_once('.');
    let mut best: Option<(PathBuf, SystemTime)> = None;
    for entry in entries.flatten() {
        let out = entry.path().join("out");
        let candidate = if !hashed {
            out.join(filename)
        } else if let (Some((base, ext)), Some(hash)) = (split, entry.file_name().to_str()) {
            out.join(format!("{base}-{hash}.{ext}"))
        } else {
            continue;
        };
        if !candidate.is_file() {
            continue;
        }
        let stamp = mtime(&candidate);
        if best.as_ref().is_none_or(|(_, t)| stamp > *t) {
            best = Some((candidate, stamp));
        }
    }
    best
}

/// Searches Cargo output directories for `filename` belonging to `pkg`, picking the newest build on mtime.
pub fn try_find_cdylib(exe: &Path, pkg: &str, filename: &str) -> Option<PathBuf> {
    let profile = profile_dir(exe);
    let mut best: Option<(PathBuf, SystemTime)> = None;
    let mut consider = |path: PathBuf, stamp: SystemTime| {
        if best.as_ref().is_none_or(|(_, t)| stamp > *t) {
            best = Some((path, stamp));
        }
    };
    let mut fixed = vec![profile.join(filename), profile.join("examples").join(filename)];
    if let Some(sibling) = exe.parent().map(|d| d.join(filename)) {
        fixed.push(sibling);
    }
    fixed.push(profile.join("deps").join(filename));
    for path in fixed {
        if path.is_file() {
            let stamp = mtime(&path);
            consider(path, stamp);
        }
    }
    for hashed in [false, true] {
        if let Some((path, stamp)) = newest_in_build(&profile, pkg, filename, hashed) {
            consider(path, stamp);
        }
    }
    best.map(|(path, _)| path)
}

/// Locates `filename` for `pkg` beside `exe` or under its profile directory, panicking with context if missing.
pub fn find_cdylib(exe: &Path, pkg: &str, filename: &str) -> PathBuf {
    try_find_cdylib(exe, pkg, filename).unwrap_or_else(|| panic!("missing cdylib {filename} for package {pkg} under {}", profile_dir(exe).display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Duration;

    fn temp_dir(tag: &str) -> PathBuf {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("emusen-cargo-out-{tag}-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn touch(path: &Path, content: &[u8]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    fn set_mtime(path: &Path, secs: u64) {
        std::fs::File::options().write(true).open(path).unwrap().set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(secs)).unwrap();
    }

    #[test]
    fn profile_dir_handles_pre_1100_and_1100_layouts() {
        assert_eq!(profile_dir(Path::new("/t/test-fast/deps/cards-1234")), PathBuf::from("/t/test-fast"));
        assert_eq!(profile_dir(Path::new("/t/test-fast/examples/measure_ring")), PathBuf::from("/t/test-fast"));
        assert_eq!(profile_dir(Path::new("/t/test-fast/runner")), PathBuf::from("/t/test-fast"));
        assert_eq!(profile_dir(Path::new("/t/test-fast/build/emusen-libretro-host/205db144/out/cards-205db144")), PathBuf::from("/t/test-fast"));
        assert_eq!(profile_dir(Path::new("/build/repo/target/debug/deps/unit-abcd")), PathBuf::from("/build/repo/target/debug"));
        assert_eq!(profile_dir(Path::new("/build/repo/target/test-fast/runner")), PathBuf::from("/build/repo/target/test-fast"));
        assert_eq!(profile_dir(Path::new("/build/repo/target/test-fast/build/pkg/1234/out/t-1234")), PathBuf::from("/build/repo/target/test-fast"));
    }

    #[test]
    fn find_cdylib_resolves_pre_1100_deps_and_examples() {
        let root = temp_dir("pre1100");
        let lib = cdylib_filename("sample_core");
        let ex_lib = cdylib_filename("sample_example");
        let exe = root.join("test-fast/deps/cards-1111");
        let dep_path = root.join("test-fast/deps").join(&lib);
        let ex_path = root.join("test-fast/examples").join(&ex_lib);
        touch(&exe, b"exe");
        touch(&dep_path, b"dep");
        touch(&ex_path, b"ex");
        assert_eq!(find_cdylib(&exe, "sample-pkg", &lib), dep_path);
        assert_eq!(find_cdylib(&exe, "sample-pkg", &ex_lib), ex_path);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn find_cdylib_picks_newest_across_build_deps_and_profile() {
        let root = temp_dir("cargo1100");
        let lib = cdylib_filename("sample_host");
        let exe = root.join("test-fast/runner");
        let stale_profile = root.join("test-fast").join(&lib);
        let stale_dep = root.join("test-fast/deps").join(&lib);
        let older = root.join("test-fast/build/sample-host/bbbb2222/out").join(&lib);
        let newer = root.join("test-fast/build/sample-host/cccc3333/out").join(&lib);
        touch(&exe, b"exe");
        touch(&stale_profile, b"stale-profile");
        touch(&stale_dep, b"stale-dep");
        touch(&older, b"old");
        touch(&newer, b"new");
        set_mtime(&stale_profile, 1_700_000_000);
        set_mtime(&stale_dep, 1_700_000_010);
        set_mtime(&older, 1_700_000_020);
        set_mtime(&newer, 1_700_000_060);
        assert_eq!(find_cdylib(&exe, "sample-host", &lib), newer);
        set_mtime(&stale_dep, 1_700_000_120);
        assert_eq!(find_cdylib(&exe, "sample-host", &lib), stale_dep);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn find_cdylib_resolves_examples_and_hashed_build_examples_in_cargo_1100() {
        let root = temp_dir("examples1100");
        let ex_lib = cdylib_filename("device_core");
        let exe = root.join("test-fast/build/sample-host/aaaa1111/out/ring-aaaa1111");
        let (base, ext) = ex_lib.rsplit_once('.').unwrap();
        let hashed = root.join("test-fast/build/sample-host/dddd4444/out").join(format!("{base}-dddd4444.{ext}"));
        touch(&exe, b"exe");
        touch(&hashed, b"hashed");
        assert_eq!(find_cdylib(&exe, "sample-host", &ex_lib), hashed);
        let uplifted = root.join("test-fast/examples").join(&ex_lib);
        touch(&uplifted, b"uplifted");
        set_mtime(&hashed, 1_700_000_500);
        set_mtime(&uplifted, 1_700_000_500);
        assert_eq!(find_cdylib(&exe, "sample-host", &ex_lib), uplifted);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn find_cdylib_reports_missing_with_context() {
        let root = temp_dir("missing");
        let exe = root.join("test-fast/build/sample-host/aaaa1111/out/cards-aaaa1111");
        touch(&exe, b"exe");
        let lib = cdylib_filename("absent_core");
        assert!(try_find_cdylib(&exe, "sample-host", &lib).is_none());
        let err = std::panic::catch_unwind(|| find_cdylib(&exe, "sample-host", &lib)).unwrap_err();
        let msg = err.downcast_ref::<String>().map(String::as_str).unwrap_or("");
        assert!(msg.contains("sample-host") && msg.contains(&lib) && msg.contains("test-fast"), "{msg}");
        let _ = std::fs::remove_dir_all(&root);
    }
}
