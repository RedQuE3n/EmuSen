// An installed libretro entry through the Rust runtime: listed as waiting, approved by its core's hash (which writes the
// proxy's sidecar), opened on a game, run, its state taken and loaded; and each refusal before anything of it starts
// (EmuSen_LibretroHost.md §10k).

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use emusen_core_host::cargo_out::{cdylib_filename, find_cdylib};
use emusen_core_host::entry::Entry;
use emusen_core_host::trust::{MANIFEST, Standing};
use emusen_crystal::abi::emusen_crystal_frame_info;
use emusen_crystal::open::Asked;
use emusen_crystal::runtime::{Config, Runtime};
use emusen_crystal::session::OpenedWith;
use emusen_galaxia::tree::{Override, tree_mut};

static TURN: Mutex<()> = Mutex::new(());
const SUFFIX: &str = if cfg!(target_os = "macos") { "dylib" } else { "so" };

fn turn() -> MutexGuard<'static, ()> {
    TURN.lock().unwrap_or_else(|e| e.into_inner())
}

fn built(pkg: &str, stem: &str) -> PathBuf {
    let exe = std::env::current_exe().unwrap();
    find_cdylib(&exe, pkg, &cdylib_filename(stem))
}

fn hash(path: &Path) -> String {
    emusen_core_host::sha256::file_hex(path).unwrap()
}

/// An installation directory whose manifest vouches for this build's proxy and libretro host, a player's cores
/// directory holding the test core's entry as Cores lays one out, and the data and config folders pointed under `root`.
struct Layout {
    root: PathBuf,
    installation: PathBuf,
    cores: PathBuf,
    entry: Entry,
}

fn layout(name: &str) -> Layout {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("runtime-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (installation, cores) = (root.join("lib"), root.join("Cores"));
    std::fs::create_dir_all(&installation).unwrap();
    let (proxy, host) = (built("emusen-libretro-proxy", "emusen_libretro_proxy"), built("emusen-libretro-host", "emusen_libretro_host"));
    let manifest = format!("{}  libemusen_libretro_proxy.{SUFFIX}\n{}  libemusen_libretro_host.{SUFFIX}\n", hash(&proxy), hash(&host));
    std::fs::write(installation.join(MANIFEST), manifest).unwrap();
    let entry = Entry::new(&cores, "testcore").unwrap();
    std::fs::create_dir_all(&entry.folder).unwrap();
    std::fs::copy(&proxy, entry.broker_path()).unwrap();
    std::fs::copy(&host, entry.adapter_path()).unwrap();
    std::fs::copy(built("emusen-libretro-testcore", "emusen_libretro_testcore"), entry.core_path()).unwrap();
    std::fs::write(entry.info_path(), "display_name = \"EmuSen - Test Core\"\ncorename = \"TestCore\"\nlicense = \"GPLv3\"\nsystemid = \"\"\n").unwrap();
    {
        let mut t = tree_mut();
        t.set_override(Override::Data, Some(root.join("Home")));
        t.set_override(Override::Config, Some(root.join("Config")));
    }
    unsafe { std::env::set_var("EMUSEN_CORE_RUNNER", env!("CARGO_BIN_EXE_emusen-core-runner")) };
    Layout { root, installation, cores, entry }
}

fn runtime(l: &Layout) -> Runtime {
    let dir = |p: &Path| vec![p.to_string_lossy().into_owned()];
    Runtime::new(&Config { cores: Some(dir(&l.installation)), player_cores: Some(dir(&l.cores)), development: Some(false), sqlite: None, lender: None, fetch: None })
}

fn frame(s: &emusen_crystal::session::Session) -> emusen_crystal_frame_info {
    let mut info = emusen_crystal_frame_info { size: size_of::<emusen_crystal_frame_info>() as u32, ..Default::default() };
    s.frame(Some(&mut info)).unwrap();
    info
}

fn picture(s: &emusen_crystal::session::Session) -> Vec<u8> {
    let mut out = vec![0u8; 4 << 20];
    let n = s.copy_picture(&mut out).unwrap();
    out.truncate(n);
    out
}

#[test]
fn an_approved_entry_opens_on_the_rust_runtime_runs_and_takes_and_loads_a_state() {
    let _t = turn();
    let l = layout("open");
    let core = hash(&l.entry.core_path());
    let rt = runtime(&l);
    let d = rt.discovery();
    assert!(d.found().is_empty(), "an entry with no sidecar is no engine yet");
    assert_eq!(d.waiting().iter().map(|w| w.sha256.as_str()).collect::<Vec<_>>(), [core.as_str()]);
    rt.approve(&core).unwrap();
    let d = rt.discovery();
    let found = d.found().iter().find(|c| c.entry.is_some()).expect("the approved entry is listed");
    assert_eq!(found.sidecar.info.libretro.as_ref().map(|l| (l.file.as_str(), l.sha256.as_str())), Some((format!("testcore_libretro.{SUFFIX}").as_str(), core.as_str())));
    assert_eq!(found.standing(&rt.trust()), Standing::Approved);
    assert!(d.waiting().is_empty());
    let engine = found.engine_name().to_string();
    drop(d);

    let game = l.root.join("game.tcg");
    std::fs::write(&game, b"TCG1 a test game").unwrap();
    let game = game.to_string_lossy().into_owned();
    let id = rt.open(&Asked { path: Some(&game), console: None, engine: None, opened: OpenedWith { flags: emusen_crystal::abi::OPEN_NO_BATTERY, ..OpenedWith::default() } }).unwrap();
    let s = rt.sessions.get(id).unwrap();
    assert!(s.info_json().contains(&format!("\"engine\":\"{engine}\"")), "{}", s.info_json());
    s.button(0, 3, true).unwrap();
    let mut f = frame(&s);
    for _ in 0..19 {
        f = frame(&s);
    }
    assert_eq!((f.ran, f.width, f.height), (1, 320, 240));
    // The core claims IMAGE_PATH, and the game is an unaltered file, so its path is given beside the bytes (core ABI 1.16).
    let log: Vec<String> = s.change(|e, _| Ok(e.recent_log().iter().cloned().collect())).unwrap();
    assert!(log.iter().any(|l| l.contains(&format!("game path: {game}"))), "{log:?}");
    let state = l.root.join("game.state").to_string_lossy().into_owned();
    s.save_state(&state, None, false).unwrap();
    let after_save = {
        frame(&s);
        picture(&s)
    };
    for _ in 0..10 {
        frame(&s);
    }
    assert_ne!(picture(&s), after_save, "the picture moves on");
    rt.with_ctx(|ctx| s.load_state(&state, None, ctx)).unwrap();
    frame(&s);
    assert_eq!(picture(&s), after_save, "the state loaded brings the picture back");
    drop(s);
    rt.close(id).unwrap();
}

#[test]
fn an_entry_starts_nothing_while_unapproved_rebuilt_or_its_copies_stale() {
    let _t = turn();
    let l = layout("refusals");
    let core = hash(&l.entry.core_path());
    let rt = runtime(&l);
    rt.approve(&core).unwrap();
    rt.revoke(&core).unwrap();
    let d = rt.discovery();
    let c = d.found().iter().find(|c| c.entry.is_some()).unwrap();
    assert_eq!(c.standing(&rt.trust()), Standing::NeedsApproval);
    assert!(c.open(&rt.trust()).err().unwrap().contains("has not been approved"));
    assert!(c.awaits_approval());

    // Another build of the core, and a libretro host copy that is not this installation's: each refused before loading.
    let rebuilt = layout("rebuilt");
    let rt2 = runtime(&rebuilt);
    let approved = hash(&rebuilt.entry.core_path());
    rt2.approve(&approved).unwrap();
    let mut bytes = std::fs::read(rebuilt.entry.core_path()).unwrap();
    bytes.extend_from_slice(b"a rebuilt core");
    std::fs::write(rebuilt.entry.core_path(), &bytes).unwrap();
    rt2.rescan();
    let d2 = rt2.discovery();
    let c2 = d2.found().iter().find(|c| c.entry.is_some()).unwrap();
    assert_eq!(c2.standing(&rt2.trust()), Standing::NeedsApproval);
    assert!(c2.open(&rt2.trust()).err().unwrap().contains("is not the build that was approved"));
    assert_eq!(d2.waiting().len(), 1, "the new build waits for its approval");

    let stale = layout("stale");
    let rt3 = runtime(&stale);
    rt3.approve(&hash(&stale.entry.core_path())).unwrap();
    std::fs::write(stale.entry.adapter_path(), b"not the installation's").unwrap();
    rt3.rescan();
    let d3 = rt3.discovery();
    let c3 = d3.found().iter().find(|c| c.entry.is_some()).unwrap();
    assert_eq!(c3.standing(&rt3.trust()), Standing::NeedsRefresh);
    let why = c3.open(&rt3.trust()).err().unwrap().to_string();
    assert!(why.contains("needs refresh") && !c3.awaits_approval(), "{why}");
}

#[test]
fn a_console_setting_stored_through_a_session_reaches_the_next_machines_creation() {
    let _t = turn();
    let l = layout("stored");
    let rt = runtime(&l);
    rt.approve(&hash(&l.entry.core_path())).unwrap();
    let game = l.root.join("game.tcg");
    std::fs::write(&game, b"TCG1 a test game").unwrap();
    let game = game.to_string_lossy().into_owned();
    let asked = Asked { path: Some(&game), console: None, engine: None, opened: OpenedWith { flags: emusen_crystal::abi::OPEN_NO_BATTERY, ..OpenedWith::default() } };
    let id = rt.open(&asked).unwrap();
    assert_eq!(frame(&rt.sessions.get(id).unwrap()).audio_rate, 48_000);
    rt.settings_set(id, emusen_crystal::abi::SCOPE_CONSOLE, None, "tc_rate", Some("44100")).unwrap();
    rt.close(id).unwrap();
    // The test core reads tc_rate when it loads, so only the creation values can carry it.
    let id = rt.open(&asked).unwrap();
    assert_eq!(frame(&rt.sessions.get(id).unwrap()).audio_rate, 44_100);
    rt.close(id).unwrap();
}

/// The listing's rows that are libretro entries, each as (engine or none, row trust, its `libretro` member's hash and trust).
fn entry_rows(rt: &Runtime) -> Vec<(Option<String>, String, String, String)> {
    let listing = serde_json::from_str::<serde_json::Value>(&rt.cores_json()).unwrap();
    let text = |v: &serde_json::Value, k: &str| v.get(k).and_then(|x| x.as_str()).map(str::to_owned);
    listing
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|row| {
            let l = row.get("libretro").filter(|l| l.get("folder").is_some())?;
            Some((text(row, "engine"), text(row, "trust")?, text(l, "sha256")?, text(l, "trust")?))
        })
        .collect()
}

#[test]
fn a_waiting_entry_is_a_row_of_the_listing_whose_libretro_hash_is_the_one_approved() {
    let _t = turn();
    let l = layout("listing");
    std::fs::write(l.entry.folder.join("NOTICE"), format!("format: 1\nstem: testcore\nname: EmuSen - Test Core\ncorename: TestCore\nauthors: EmuSen\nlicense: GPLv3\nsource: https://example.invalid/testcore_libretro.so.zip\nbuild: 2026-11-01\nindex_crc32: 00000000\nsha256: {}\nfetched: 2026-11-01\n", hash(&l.entry.core_path()))).unwrap();
    let rt = runtime(&l);
    let rows = entry_rows(&rt);
    assert_eq!(rows.len(), 1, "{}", rt.cores_json());
    let (engine, trust, sha256, own) = rows[0].clone();
    assert_eq!((engine, trust.as_str(), own.as_str()), (None, "needs_approval", "needs_approval"));
    assert_eq!(sha256, hash(&l.entry.core_path()));
    assert!(rt.cores_json().contains(r#""name":"EmuSen - Test Core""#), "{}", rt.cores_json());
    rt.approve(&sha256).unwrap();
    let rows = entry_rows(&rt);
    assert_eq!(rows.len(), 1, "the read entry is one row, not two");
    assert!(rows[0].0.is_some(), "an engine once read");
    assert_eq!((rows[0].1.as_str(), rows[0].3.as_str()), ("approved", "approved"));
    // Revoked, the read entry's core hash is still one the listing offers to approve again.
    rt.revoke(&sha256).unwrap();
    assert_eq!(entry_rows(&rt)[0].1, "needs_approval");
    rt.approve(&sha256).unwrap();
    assert_eq!(entry_rows(&rt)[0].1, "approved");
}

#[test]
fn a_refreshed_proxy_copy_is_read_again_and_the_cores_approval_stands() {
    let _t = turn();
    let l = layout("refreshed");
    let core = hash(&l.entry.core_path());
    runtime(&l).approve(&core).unwrap();
    // An update of EmuSen: a new build of the proxy in the installation's manifest, and `cores verify` refreshing the copy.
    let mut proxy = std::fs::read(l.entry.broker_path()).unwrap();
    proxy.extend_from_slice(b"\0a newer build");
    // Replaced by a rename, as a refresh replaces a library this process may have mapped.
    let fresh = l.entry.folder.join("refresh.tmp");
    std::fs::write(&fresh, &proxy).unwrap();
    std::fs::rename(&fresh, l.entry.broker_path()).unwrap();
    let host = hash(&l.entry.adapter_path());
    let manifest = format!("{}  libemusen_libretro_proxy.{SUFFIX}\n{host}  libemusen_libretro_host.{SUFFIX}\n", emusen_core_host::sha256::sha256_hex(&proxy));
    std::fs::write(l.installation.join(MANIFEST), manifest).unwrap();
    let rt = runtime(&l);
    let d = rt.discovery();
    assert!(d.waiting().is_empty(), "read again at the start, since its core stays approved");
    let found = d.found().iter().find(|c| c.entry.is_some()).unwrap();
    assert_eq!(found.sidecar.sha256, emusen_core_host::sha256::sha256_hex(&proxy));
    assert_eq!(found.standing(&rt.trust()), Standing::Approved);
    drop(d);
    rt.approve(&core).unwrap();
    let game = l.root.join("game.tcg");
    std::fs::write(&game, b"TCG1 a test game").unwrap();
    let game = game.to_string_lossy().into_owned();
    let id = rt.open(&Asked { path: Some(&game), console: None, engine: None, opened: OpenedWith { flags: emusen_crystal::abi::OPEN_NO_BATTERY, ..OpenedWith::default() } }).unwrap();
    assert_eq!(frame(&rt.sessions.get(id).unwrap()).ran, 1);
    rt.close(id).unwrap();
}

#[test]
fn a_core_that_cannot_start_is_refused_through_the_runtime_in_its_own_words() {
    let _t = turn();
    let l = layout("not-started");
    let rt = runtime(&l);
    rt.approve(&hash(&l.entry.core_path())).unwrap();
    let game = l.root.join("game.tcg");
    std::fs::write(&game, b"TCG1 a test game").unwrap();
    let game = game.to_string_lossy().into_owned();
    let asked = Asked { path: Some(&game), console: None, engine: None, opened: OpenedWith { flags: emusen_crystal::abi::OPEN_NO_BATTERY, ..OpenedWith::default() } };
    let id = rt.open(&asked).unwrap();
    rt.settings_set(id, emusen_crystal::abi::SCOPE_CONSOLE, None, "tc_fail", Some("first_frame")).unwrap();
    rt.close(id).unwrap();
    let words = match rt.open(&asked) {
        Err((_, words)) => words,
        Ok(id) => {
            let s = rt.sessions.get(id).unwrap();
            let mut info = emusen_crystal_frame_info { size: size_of::<emusen_crystal_frame_info>() as u32, ..Default::default() };
            s.frame(Some(&mut info)).err().map(|(_, w)| w).unwrap_or_default()
        }
    };
    assert!(words.contains(emusen_libretro_testcore::FAIL_AT_FIRST_FRAME), "{words}");
}

/// The copies an earlier build of EmuSen installed: a proxy this installation's manifest does not list; and the
/// installation holding this build's libraries beside its manifest, as a published one does.
fn an_earlier_builds_proxy(l: &Layout) {
    for (pkg, library) in [("emusen-libretro-proxy", "emusen_libretro_proxy"), ("emusen-libretro-host", "emusen_libretro_host")] {
        std::fs::copy(built(pkg, library), l.installation.join(cdylib_filename(library))).unwrap();
    }
    let mut earlier = std::fs::read(l.entry.broker_path()).unwrap();
    earlier.extend_from_slice(b"\0an earlier build");
    std::fs::write(l.entry.broker_path(), &earlier).unwrap();
}

// The tester's run on 2026-11-01: PCEE2 installed by an earlier build and approved after an update, then never read (EmuSen_LibretroHost.md §10v).
#[test]
fn an_entry_whose_copies_are_an_earlier_builds_is_refreshed_when_its_core_is_approved_and_opens() {
    let _t = turn();
    let l = layout("earlier");
    an_earlier_builds_proxy(&l);
    let core = hash(&l.entry.core_path());
    let rt = runtime(&l);
    assert_eq!(rt.discovery().waiting().len(), 1);
    rt.approve(&core).unwrap();
    let d = rt.discovery();
    assert!(d.waiting().is_empty(), "read once refreshed: {:?}", rt.held("testcore"));
    assert_eq!(hash(&l.entry.broker_path()), hash(&built("emusen-libretro-proxy", "emusen_libretro_proxy")));
    let found = d.found().iter().find(|c| c.entry.is_some()).unwrap();
    assert_eq!(found.standing(&rt.trust()), Standing::Approved);
    drop(d);
    let game = l.root.join("game.tcg");
    std::fs::write(&game, b"TCG1 a test game").unwrap();
    let game = game.to_string_lossy().into_owned();
    let id = rt.open(&Asked { path: Some(&game), console: None, engine: None, opened: OpenedWith { flags: emusen_crystal::abi::OPEN_NO_BATTERY, ..OpenedWith::default() } }).unwrap();
    assert_eq!(frame(&rt.sessions.get(id).unwrap()).ran, 1);
    rt.close(id).unwrap();
}

#[cfg(unix)]
#[test]
fn an_approved_entry_that_cannot_be_refreshed_is_held_with_why() {
    use std::os::unix::fs::PermissionsExt;
    let _t = turn();
    let l = layout("held");
    an_earlier_builds_proxy(&l);
    let core = hash(&l.entry.core_path());
    let rt = runtime(&l);
    std::fs::set_permissions(&l.entry.folder, std::fs::Permissions::from_mode(0o555)).unwrap();
    let approved = rt.approve(&core);
    std::fs::set_permissions(&l.entry.folder, std::fs::Permissions::from_mode(0o755)).unwrap();
    approved.unwrap();
    assert_eq!(rt.discovery().waiting().len(), 1, "still waiting");
    let why = rt.held("testcore").expect("the reason kept");
    assert!(why.contains("needs refresh") && why.contains("refreshing it failed"), "{why}");
    rt.rescan();
    assert!(rt.held("testcore").is_none(), "refreshed at the next rescan once the folder can be written");
}
