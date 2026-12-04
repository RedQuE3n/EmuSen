//! Security and shell-safety regression tests covering DIANASH-01 through DIANASH-11.

use dianash_module::{Answer, Call, Manifest, Module};
use emusen_dianash::shell::{Config, Shell};
use std::path::{Path, PathBuf};
use std::time::Instant;

fn scratch(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dianash-hardening-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn make_shell(root: &Path, sessions: bool, interactive: bool) -> Shell {
    let mut sh = Shell::new(Config { sessions, interactive, root: Some(root.to_string_lossy().into_owned()), ..Config::default() });
    sh.add_module(&dianash_text::MODULE).unwrap();
    if sessions {
        let id = sh.session_new().unwrap();
        sh.session_attach(id, Some("main")).unwrap();
    }
    sh
}

fn run(sh: &mut Shell, line: &str) -> (String, i32) {
    sh.submit(0, line).unwrap();
    (sh.take_output(), sh.last_status(0).unwrap())
}

#[cfg(unix)]
#[test]
fn dianash_01_symlink_escape_and_loops_are_blocked() {
    let dir = scratch("d01");
    let root = dir.join("home");
    let outside = dir.join("outside");
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("host.txt"), "host-only").unwrap();
    std::fs::write(outside.join("script.sh"), "echo escaped").unwrap();
    std::fs::write(root.join("a.txt"), "inside").unwrap();
    std::fs::write(root.join("src/ok.txt"), "ok").unwrap();
    std::os::unix::fs::symlink(&outside, root.join("esc")).unwrap();
    std::os::unix::fs::symlink(outside.join("new.txt"), root.join("dangling_out")).unwrap();
    std::os::unix::fs::symlink(".", root.join("src/loop")).unwrap();
    std::os::unix::fs::symlink(outside.join("host.txt"), root.join("src/leak")).unwrap();
    std::fs::create_dir_all(root.join("sub")).unwrap();
    std::os::unix::fs::symlink("/tmp", root.join("sub/shallow")).unwrap();
    std::os::unix::fs::symlink("shallow/../escaped.txt", root.join("sub/trick")).unwrap();

    let mut sh = make_shell(&root, false, false);
    assert_eq!(run(&mut sh, "cat /esc/host.txt").1, 1);
    assert_eq!(run(&mut sh, "source /esc/script.sh").1, 1);
    let (out, _) = run(&mut sh, "echo pwn > /dangling_out");
    assert!(out.contains("outside the project sandbox"), "{out}");
    assert!(!outside.join("new.txt").exists());
    let (out, _) = run(&mut sh, "echo pwn >> /dangling_out");
    assert!(out.contains("outside the project sandbox"), "{out}");
    assert!(!outside.join("new.txt").exists());
    assert_eq!(run(&mut sh, "touch /dangling_out").1, 1);
    assert!(!outside.join("new.txt").exists());
    assert_eq!(run(&mut sh, "cp /a.txt /dangling_out").1, 1);
    assert!(!outside.join("new.txt").exists());
    assert!(run(&mut sh, "echo pwn > /sub/trick").0.contains("outside the project sandbox"));
    assert_eq!(run(&mut sh, "touch /sub/trick").1, 1);
    assert_eq!(run(&mut sh, "cp /a.txt /sub/trick").1, 1);

    let (found, status) = run(&mut sh, "find /src");
    assert_eq!(status, 0);
    assert!(found.contains("/src/ok.txt"), "{found}");
    let (_, cp_status) = run(&mut sh, "cp -r /src /dst");
    assert_eq!(cp_status, 0);
    assert!(root.join("dst/ok.txt").is_file());
    assert!(!root.join("dst/leak").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn dianash_02_subshell_depth_and_source_depth_inheritance_stop_recursion() {
    let dir = scratch("d02");
    let root = dir.join("home");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("self.sh"), "echo $(source /self.sh)\n").unwrap();

    let mut sh = make_shell(&root, false, false);
    let (out, _) = run(&mut sh, "source /self.sh");
    assert!(out.contains("Too many nested command substitutions") || out.contains("too many nested source calls"), "{out}");

    let mut nested = "echo ok".to_string();
    for _ in 0..20 {
        nested = format!("echo $({nested})");
    }
    let (out, _) = run(&mut sh, &nested);
    assert!(out.contains("Too many nested command substitutions (>16)"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

struct ReadOnlyProbe;

impl Module for ReadOnlyProbe {
    fn manifest(&self) -> &'static str {
        static M: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        M.get_or_init(|| Manifest { id: "test.ro", version: "1", services: &[], commands: &[("roprobe", true, "roprobe")], aliases: &[], jobs: &[], settings: &[], approvals: false }.json())
    }

    fn run(&self, call: &Call) -> i32 {
        call.answer(Answer::ok(format!("ro={}", call.read_only_context())))
    }
}

static RO_PROBE: ReadOnlyProbe = ReadOnlyProbe;

#[test]
fn dianash_03_read_only_context_blocks_mutations_and_sets_abi_flag() {
    let dir = scratch("d03");
    let root = dir.join("home");
    std::fs::create_dir_all(root.join("Logs")).unwrap();
    std::fs::write(root.join("s.sh"), "echo hi\n").unwrap();

    let mut sh = make_shell(&root, false, false);
    sh.add_module(&RO_PROBE).unwrap();

    sh.submit_read_only(0, "roprobe").unwrap();
    assert_eq!(sh.take_output(), "ro=true");
    assert_eq!(sh.last_status(0).unwrap(), 0);

    sh.submit(0, "roprobe").unwrap();
    assert_eq!(sh.take_output(), "ro=false");

    sh.submit(0, "export KEEP=orig").unwrap();
    let hist_before = sh.history(0).unwrap().len();
    for line in [
        "echo x > /blocked.txt",
        "echo x >> /blocked.txt",
        "touch /blocked.txt",
        "cd /Logs",
        "export A=1",
        "unset A",
        "source /s.sh",
        "KEEP=mutated",
        "KEEP=mutated echo ok",
        "for KEEP in a b; do echo $KEEP; done",
        "echo \"unclosed",
        "if true; then echo hi",
    ] {
        sh.submit_read_only(0, line).unwrap();
        let out = sh.take_output();
        assert!(out.contains("read-only context"), "{line}: {out}");
    }
    assert!(!sh.awaiting(0).unwrap(), "read-only incomplete input must not wedge pending_input");
    assert_eq!(sh.history(0).unwrap().len(), hist_before, "read-only calls must not append history");
    assert_eq!(run(&mut sh, "echo $KEEP").0, "orig");
    assert!(!root.join("blocked.txt").exists());
    assert_eq!(run(&mut sh, "pwd").0, "/");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn dianash_04_per_session_virtual_cwd_isolates_sessions_and_never_chdirs_process() {
    let dir = scratch("d04");
    let root = dir.join("home");
    std::fs::create_dir_all(root.join("Logs")).unwrap();
    std::fs::write(root.join("Logs/a.txt"), "hello").unwrap();

    let before_os_cwd = std::env::current_dir().unwrap();
    let mut sh = make_shell(&root, true, false);
    assert_eq!(run(&mut sh, "pwd"), ("/".to_string(), 0));
    assert_eq!(run(&mut sh, "cd Logs"), (String::new(), 0));
    assert_eq!(run(&mut sh, "pwd"), ("/Logs".to_string(), 0));
    assert_eq!(run(&mut sh, "cat a.txt"), ("hello".to_string(), 0));
    assert_eq!(std::env::current_dir().unwrap(), before_os_cwd);

    assert_eq!(run(&mut sh, "tmux new second").1, 0);
    assert_eq!(run(&mut sh, "pwd"), ("/".to_string(), 0));
    assert_eq!(run(&mut sh, "echo $(cd Logs; pwd)"), ("/Logs".to_string(), 0));
    assert_eq!(run(&mut sh, "pwd"), ("/".to_string(), 0));
    assert_eq!(run(&mut sh, "tmux switch main").1, 0);
    assert_eq!(run(&mut sh, "pwd"), ("/Logs".to_string(), 0));
    assert_eq!(std::env::current_dir().unwrap(), before_os_cwd);
    let _ = std::fs::remove_dir_all(&dir);
}

struct BigEmitter;

impl Module for BigEmitter {
    fn manifest(&self) -> &'static str {
        static M: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        M.get_or_init(|| Manifest { id: "test.big", version: "1", services: &[], commands: &[("spew", true, "spew")], aliases: &[], jobs: &[], settings: &[], approvals: false }.json())
    }

    fn run(&self, call: &Call) -> i32 {
        let block = "A".repeat(1024 * 1024);
        for _ in 0..20 {
            call.out(&block);
            if call.cancelled() {
                break;
            }
        }
        0
    }
}

static BIG_EMITTER: BigEmitter = BigEmitter;

#[test]
fn dianash_05_streaming_text_tools_xxd_offsets_and_output_cap() {
    let dir = scratch("d05");
    let root = dir.join("home");
    std::fs::create_dir_all(&root).unwrap();

    let mut mixed = b"first line\n".to_vec();
    mixed.extend_from_slice(&[0xFF, 0xFE, 0x00, 0xFF]);
    std::fs::write(root.join("mixed.bin"), &mixed).unwrap();

    let seq: Vec<u8> = (0u8..64).collect();
    std::fs::write(root.join("seq.bin"), &seq).unwrap();

    let big = vec![0x42u8; 70_000];
    std::fs::write(root.join("big.bin"), &big).unwrap();

    let mut sh = make_shell(&root, false, false);
    sh.add_module(&BIG_EMITTER).unwrap();

    assert_eq!(run(&mut sh, "head -n 1 /mixed.bin"), ("first line".to_string(), 0));
    let (slice_out, slice_status) = run(&mut sh, "xxd -s 16 -n 8 /seq.bin");
    assert_eq!(slice_status, 0);
    assert!(slice_out.starts_with("  000010: 10 11 12 13 14 15 16 17"), "{slice_out}");

    let (too_big, too_big_status) = run(&mut sh, "xxd -n 70000 /seq.bin");
    assert_eq!(too_big_status, 1);
    assert!(too_big.contains("65536"), "{too_big}");

    let (trunc_xxd, trunc_status) = run(&mut sh, "xxd /big.bin");
    assert_eq!(trunc_status, 0);
    assert!(trunc_xxd.contains("truncated at 65536 bytes"), "{trunc_xxd}");

    let (spew_out, spew_status) = run(&mut sh, "spew");
    assert_eq!(spew_status, 1);
    assert!(spew_out.contains("output exceeded"), "{spew_out}");

    {
        use std::io::Write;
        let mut f = std::fs::File::create(root.join("many_lines.txt")).unwrap();
        let line = format!("{}\n", "x".repeat(1023));
        for _ in 0..17_000 {
            f.write_all(line.as_bytes()).unwrap();
        }
    }
    let (tail_big, tail_big_status) = run(&mut sh, "tail -n 20000 /many_lines.txt");
    assert_eq!(tail_big_status, 1);
    assert!(tail_big.contains("tail output exceeds"), "{tail_big}");
    let (tail_small, tail_small_status) = run(&mut sh, "tail -n 2 /many_lines.txt");
    assert_eq!(tail_small_status, 0);
    assert_eq!(tail_small.len(), 1024);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn dianash_06_linear_glob_avoids_exponential_backtracking() {
    let dir = scratch("d06");
    let root = dir.join("home");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("a".repeat(60)), "x").unwrap();

    let mut sh = make_shell(&root, false, false);
    let start = Instant::now();
    let (out, status) = run(&mut sh, "find / -name '*a*a*a*a*a*a*a*a*a*a*b'");
    assert_eq!(status, 0);
    assert!(out.is_empty(), "{out}");
    assert!(start.elapsed().as_millis() < 500, "took {:?}", start.elapsed());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn dianash_07_export_and_unset_validate_identifiers_and_protect_special_params() {
    let dir = scratch("d07");
    let root = dir.join("home");
    std::fs::create_dir_all(&root).unwrap();
    let mut sh = make_shell(&root, false, false);

    assert_eq!(run(&mut sh, "export ?=42").1, 1);
    assert_eq!(run(&mut sh, "echo $?"), ("1".to_string(), 0));
    assert_eq!(run(&mut sh, "unset ?").1, 1);
    assert_eq!(run(&mut sh, "echo $?"), ("1".to_string(), 0));
    assert_eq!(run(&mut sh, "export 1BAD=x").1, 1);
    assert_eq!(run(&mut sh, "unset 1BAD").1, 1);
    assert_eq!(run(&mut sh, "export GOOD_1=ok").1, 0);
    assert_eq!(run(&mut sh, "echo $GOOD_1"), ("ok".to_string(), 0));
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn dianash_10_ls_escapes_control_bytes_when_interactive() {
    let dir = scratch("d10");
    let root = dir.join("home");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("bad\x1b]52;c;abc\x07.txt"), "x").unwrap();

    let mut sh = make_shell(&root, false, true);
    let (out, status) = run(&mut sh, "ls /");
    assert_eq!(status, 0);
    assert!(!out.contains('\x1b'), "raw ESC leaked: {out:?}");
    assert!(!out.contains('\x07'), "raw BEL leaked: {out:?}");
    assert!(out.contains("\\x1b]52;c;abc\\x07.txt"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn dianash_11_source_preserves_multiline_quotes_and_propagates_status() {
    let dir = scratch("d11");
    let root = dir.join("home");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("multi.sh"), "echo \"line1\n\n# kept\nline2\"\n").unwrap();
    std::fs::write(root.join("fail.sh"), "true\nfalse\n").unwrap();
    std::fs::write(root.join("empty.sh"), "# only comment\n\n").unwrap();

    let mut sh = make_shell(&root, false, false);
    assert_eq!(run(&mut sh, "source /multi.sh"), ("line1\n\n# kept\nline2".to_string(), 0));
    assert_eq!(run(&mut sh, "source /fail.sh"), (String::new(), 1));
    assert_eq!(run(&mut sh, "source /empty.sh"), (String::new(), 0));
    let _ = std::fs::remove_dir_all(&dir);
}
