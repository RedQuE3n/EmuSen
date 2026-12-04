//! Integration tests for DianaSh bash-parity features and contextual tab completion.

use dianash_module::{Answer, Call, Manifest, Module};
use emusen_dianash::shell::{Config, Shell};
use std::path::{Path, PathBuf};

fn scratch(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dianash-parity-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

struct ErrEmitter;

impl Module for ErrEmitter {
    fn manifest(&self) -> &'static str {
        static M: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        M.get_or_init(|| {
            Manifest {
                id: "test.parity",
                version: "1",
                services: &[],
                commands: &[
                    ("both", true, "both"),
                    ("spaces", true, "spaces"),
                    ("cpus", true, "cpus"),
                    ("label", true, "label"),
                ],
                aliases: &[],
                jobs: &[],
                settings: &[],
                approvals: false,
            }
            .json()
        })
    }

    fn run(&self, call: &Call) -> i32 {
        match call.command().as_str() {
            "both" => {
                call.out("stdout-line");
                call.err("stderr-line\n");
                0
            }
            "spaces" => call.answer(Answer::ok("Mock memory spaces:\n  WRAM         131072 bytes  R/W\n  VRAM          65536 bytes  R/W")),
            "cpus" => call.answer(Answer::ok("Mock debug processors:\n  main  PC=$008000  Main CPU\n  spc   PC=$000200  Audio CPU")),
            "label" => call.answer(Answer::ok("  $008000  ResetHandler\n  $008040  MainLoop")),
            _ => call.answer(Answer::fail("unknown")),
        }
    }
}

static TEST_MOD: ErrEmitter = ErrEmitter;

fn make_shell(root: &Path) -> Shell {
    let mut sh = Shell::new(Config { sessions: false, interactive: false, root: Some(root.to_string_lossy().into_owned()), ..Config::default() });
    sh.add_module(&dianash_text::MODULE).unwrap();
    sh.add_module(&TEST_MOD).unwrap();
    sh
}

fn run(sh: &mut Shell, line: &str) -> (String, i32) {
    sh.submit(0, line).unwrap();
    (sh.take_output(), sh.last_status(0).unwrap())
}

#[test]
fn quoting_line_continuation_ansi_c_and_backtick_escape() {
    let dir = scratch("quoting");
    let mut sh = make_shell(&dir);

    assert_eq!(run(&mut sh, "echo hel\\\nlo"), ("hello".to_string(), 0));
    assert_eq!(run(&mut sh, "echo \"ab\\\ncd\""), ("abcd".to_string(), 0));
    assert_eq!(run(&mut sh, "echo 'ab\\\ncd'"), ("ab\\\ncd".to_string(), 0));
    assert_eq!(run(&mut sh, "echo $'a\\nb\\tc\\'\\\\\\x41\\u0042'"), ("a\nb\tc'\\AB".to_string(), 0));
    assert_eq!(run(&mut sh, "echo \"\\`notcmd\\`\""), ("`notcmd`".to_string(), 0));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn redirections_stderr_pipes_dev_null_here_strings_and_read_only() {
    let dir = scratch("redir");
    let mut sh = make_shell(&dir);

    assert_eq!(run(&mut sh, "both 2> err.txt"), ("stdout-line".to_string(), 0));
    assert_eq!(run(&mut sh, "cat err.txt"), ("stderr-line".to_string(), 0));
    assert_eq!(run(&mut sh, "both 2>> err.txt"), ("stdout-line".to_string(), 0));
    assert_eq!(run(&mut sh, "wc -l < err.txt"), ("3".to_string(), 0));

    assert_eq!(run(&mut sh, "both 2>&1 | grep stderr"), ("stderr-line".to_string(), 0));
    assert_eq!(run(&mut sh, "both |& grep stderr"), ("stderr-line".to_string(), 0));
    assert_eq!(run(&mut sh, "both &> all.txt"), (String::new(), 0));
    assert_eq!(run(&mut sh, "cat all.txt"), ("stdout-line\nstderr-line".to_string(), 0));
    assert_eq!(run(&mut sh, "both &>> all.txt"), (String::new(), 0));
    assert_eq!(run(&mut sh, "grep -c stderr < all.txt"), ("2".to_string(), 0));

    // Virtual /dev/null never creates a file in the sandbox.
    assert_eq!(run(&mut sh, "both > /dev/null 2> /dev/null"), (String::new(), 0));
    assert_eq!(run(&mut sh, "both &> /dev/null"), (String::new(), 0));
    assert_eq!(run(&mut sh, "cat < /dev/null"), (String::new(), 0));
    assert!(!dir.join("dev").exists());

    // Here-strings.
    assert_eq!(run(&mut sh, "grep world <<< 'hello world'"), ("hello world".to_string(), 0));
    assert_eq!(run(&mut sh, "wc -w <<< \"one two three\""), ("3".to_string(), 0));

    // Read-only context rejects all file-writing redirections.
    for cmd in ["both 2> ro.txt", "both 2>> ro.txt", "both &> ro.txt", "both &>> ro.txt"] {
        sh.submit_read_only(0, cmd).unwrap();
        let out = sh.take_output();
        assert!(out.contains("read-only context"), "{cmd}: {out}");
    }
    assert!(!dir.join("ro.txt").exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn subshells_and_brace_groups_with_redirections_and_depth_cap() {
    let dir = scratch("groups");
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    let mut sh = make_shell(&dir);

    assert_eq!(run(&mut sh, "X=outer"), (String::new(), 0));
    assert_eq!(run(&mut sh, "( cd /sub && X=inner; pwd; echo $X )"), ("/sub\ninner".to_string(), 0));
    assert_eq!(run(&mut sh, "pwd"), ("/".to_string(), 0));
    assert_eq!(run(&mut sh, "echo $X"), ("outer".to_string(), 0));

    assert_eq!(run(&mut sh, "{ echo one; echo two; } > grp.txt"), (String::new(), 0));
    assert_eq!(run(&mut sh, "cat grp.txt"), ("one\ntwo".to_string(), 0));
    assert_eq!(run(&mut sh, "{ cd /sub; X=changed; }"), (String::new(), 0));
    assert_eq!(run(&mut sh, "pwd"), ("/sub".to_string(), 0));
    assert_eq!(run(&mut sh, "echo $X"), ("changed".to_string(), 0));

    let mut deep = "echo ok".to_string();
    for _ in 0..20 {
        deep = format!("( {deep} )");
    }
    let (out, _) = run(&mut sh, &deep);
    assert!(out.contains("Too many nested subshells (>16)"), "{out}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn backticks_and_checked_arithmetic() {
    let dir = scratch("arith");
    let mut sh = make_shell(&dir);

    assert_eq!(run(&mut sh, "echo `echo hello`"), ("hello".to_string(), 0));
    assert_eq!(run(&mut sh, "echo $((1 + 2 * 3))"), ("7".to_string(), 0));
    assert_eq!(run(&mut sh, "echo $(((1 + 2) * 3))"), ("9".to_string(), 0));
    assert_eq!(run(&mut sh, "echo $((1 << 4)) $((32 >> 2)) $((5 & 3)) $((5 | 2)) $((5 ^ 3)) $((~0))"), ("16 8 1 7 6 -1".to_string(), 0));
    assert_eq!(run(&mut sh, "echo $((3 == 3)) $((3 != 4)) $((2 < 3)) $((3 <= 3)) $((4 > 2)) $((4 >= 5))"), ("1 1 1 1 1 0".to_string(), 0));
    assert_eq!(run(&mut sh, "echo $((1 && 2)) $((0 && (1 / 0))) $((0 || 5)) $((1 || (1 / 0)))"), ("1 0 1 1".to_string(), 0));

    // Loop counter via $((i + 1)).
    assert_eq!(run(&mut sh, "i=0; while [ $i -lt 3 ]; do echo $i; i=$((i + 1)); done"), ("0\n1\n2".to_string(), 0));

    // Division by zero produces an error and non-zero status.
    let (out, status) = run(&mut sh, "echo $((10 / 0))");
    assert_eq!(status, 1);
    assert!(out.contains("Division by zero"), "{out}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn positional_args_and_parameter_expansion_operators() {
    let dir = scratch("params");
    std::fs::write(dir.join("args.sh"), "echo \"$0|$#|$1|$2|$*\"\nfor a in \"$@\"; do echo \"[$a]\"; done\n").unwrap();
    let mut sh = make_shell(&dir);

    assert_eq!(run(&mut sh, "source /args.sh alpha 'two words'"), ("/args.sh|2|alpha|two words|alpha two words\n[alpha]\n[two words]".to_string(), 0));
    // Positional stack restored after source.
    assert_eq!(run(&mut sh, "echo $#"), ("0".to_string(), 0));

    // submit_with_args (for -c positional args) pushes and restores positional stack.
    sh.submit_with_args(0, "echo $0 $1 $2 $#", "script.sh", &["one".to_string(), "two".to_string()]).unwrap();
    assert_eq!(sh.take_output(), "script.sh one two 2");
    assert_eq!(run(&mut sh, "echo $#"), ("0".to_string(), 0));

    // Parameter expansion operators.
    assert_eq!(run(&mut sh, "echo ${UNSET:-fallback}"), ("fallback".to_string(), 0));
    assert_eq!(run(&mut sh, "echo ${UNSET:=assigned} $UNSET"), ("assigned assigned".to_string(), 0));
    assert_eq!(run(&mut sh, "echo ${UNSET:+alt}"), ("alt".to_string(), 0));
    assert_eq!(run(&mut sh, "echo ${#UNSET}"), ("8".to_string(), 0));
    assert_eq!(run(&mut sh, "P=/dir/sub/file.tar.gz; echo ${P#*/} ${P##*/} ${P%.*} ${P%%.*}"), ("dir/sub/file.tar.gz file.tar.gz /dir/sub/file.tar /dir/sub/file".to_string(), 0));

    let (err_out, err_status) = run(&mut sh, "echo ${MISSING:?must be set}");
    assert_eq!(err_status, 1);
    assert!(err_out.contains("MISSING: must be set"), "{err_out}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn shell_options_errexit_nounset_pipefail_and_xtrace() {
    let dir = scratch("opts");
    let mut sh = make_shell(&dir);

    // pipefail
    assert_eq!(run(&mut sh, "false | true"), (String::new(), 0));
    assert_eq!(run(&mut sh, "set -o pipefail; false | true"), (String::new(), 1));
    assert_eq!(run(&mut sh, "set +o pipefail; false | true"), (String::new(), 0));

    // errexit
    assert_eq!(run(&mut sh, "set -e; false; echo never"), (String::new(), 1));
    assert_eq!(run(&mut sh, "if false; then echo no; else echo kept; fi; set +e"), ("kept".to_string(), 0));

    // nounset
    assert_eq!(run(&mut sh, "set -u"), (String::new(), 0));
    let (out, status) = run(&mut sh, "echo $NO_SUCH_VAR");
    assert_eq!(status, 1);
    assert!(out.contains("unbound variable"), "{out}");
    assert_eq!(run(&mut sh, "echo ${NO_SUCH_VAR:-safe}; set +u"), ("safe".to_string(), 0));

    // xtrace
    let (trace_out, status) = run(&mut sh, "set -x; echo traced; set +x");
    assert_eq!(status, 0);
    assert!(trace_out.contains("+ echo traced"), "{trace_out}");
    assert!(trace_out.contains("traced"), "{trace_out}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn case_break_continue_n_functions_local_return_and_call_depth() {
    let dir = scratch("control");
    let mut sh = make_shell(&dir);

    assert_eq!(run(&mut sh, "X=foo.log; case $X in *.txt) echo txt;; *.log|*.out) echo log;; *) echo other;; esac"), ("log".to_string(), 0));

    // Nested break 2 / continue 2.
    assert_eq!(
        run(&mut sh, "for a in 1 2; do for b in x y; do echo $a$b; if [ $b = x ]; then break 2; fi; done; done"),
        ("1x".to_string(), 0)
    );
    assert_eq!(
        run(&mut sh, "for a in 1 2; do for b in x y; do if [ $b = x ]; then echo $a$b; continue 2; fi; echo never; done; done"),
        ("1x\n2x".to_string(), 0)
    );

    // Functions, local scoping, and return.
    assert_eq!(run(&mut sh, "V=global"), (String::new(), 0));
    assert_eq!(run(&mut sh, "add() { local V=local_val; echo \"$V:$1:$2\"; return 7; echo never; }"), (String::new(), 0));
    assert_eq!(run(&mut sh, "add foo bar"), ("local_val:foo:bar".to_string(), 7));
    assert_eq!(run(&mut sh, "echo $V"), ("global".to_string(), 0));
    assert_eq!(run(&mut sh, "which add"), ("add: shell function".to_string(), 0));

    // Recursion cap (MAX_CALL_DEPTH = 32).
    assert_eq!(run(&mut sh, "rec() { rec; }"), (String::new(), 0));
    let (out, status) = run(&mut sh, "rec");
    assert_eq!(status, 1);
    assert!(out.contains("Too many nested function calls (>32)"), "{out}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tilde_brace_and_safe_sandbox_globbing() {
    let dir = scratch("glob");
    std::fs::create_dir_all(dir.join("Logs")).unwrap();
    std::fs::write(dir.join("a.txt"), "1").unwrap();
    std::fs::write(dir.join("b.txt"), "2").unwrap();
    std::fs::write(dir.join(".hidden.txt"), "3").unwrap();
    std::fs::write(dir.join("Logs/c.log"), "4").unwrap();
    let mut sh = make_shell(&dir);

    assert_eq!(run(&mut sh, "cd /Logs; echo ~ ~/Logs '~'"), ("/ /Logs ~".to_string(), 0));
    assert_eq!(run(&mut sh, "cd /; echo pre_{a,b}_suf {1..3}"), ("pre_a_suf pre_b_suf 1 2 3".to_string(), 0));
    assert_eq!(run(&mut sh, "echo *.txt"), ("a.txt b.txt".to_string(), 0));
    assert_eq!(run(&mut sh, "echo [a].txt"), ("a.txt".to_string(), 0));
    assert_eq!(run(&mut sh, "echo '*.txt'"), ("*.txt".to_string(), 0));
    assert_eq!(run(&mut sh, "echo *.nomatch"), ("*.nomatch".to_string(), 0));
    assert_eq!(run(&mut sh, "echo Logs/*.log"), ("Logs/c.log".to_string(), 0));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn completion_covers_commands_subcommands_live_session_and_sandbox_paths() {
    let dir = scratch("complete");
    std::fs::create_dir_all(dir.join("Logs")).unwrap();
    std::fs::write(dir.join("Logs/trace.txt"), "ok").unwrap();
    let mut sh = make_shell(&dir);
    sh.submit(0, "MY_VAR=1; myfunc() { echo hi; }").unwrap();

    let cmd = sh.complete(0, "ec", 2).unwrap();
    assert!(cmd.candidates.contains(&"echo".to_string()), "{cmd:?}");

    let func = sh.complete(0, "myf", 3).unwrap();
    assert_eq!(func.candidates, vec!["myfunc".to_string()]);

    let var = sh.complete(0, "echo $MY_", 9).unwrap();
    assert_eq!(var.candidates, vec!["$MY_VAR".to_string()]);

    for (line, expected) in [
        ("bp ", "add"),
        ("stack ", "status"),
        ("trace ", "export"),
        ("cores ", "verify"),
        ("cheat ", "rompatch"),
        ("cheat db ", "find"),
    ] {
        let comp = sh.complete(0, line, line.len()).unwrap();
        assert!(comp.candidates.contains(&expected.to_string()), "{line}: {comp:?}");
    }

    // Live session spaces, CPUs, and labels from registered commands.
    let space = sh.complete(0, "mem WR", 6).unwrap();
    assert_eq!(space.candidates, vec!["WRAM".to_string()]);
    let cpu = sh.complete(0, "regs s", 6).unwrap();
    assert_eq!(cpu.candidates, vec!["spc".to_string()]);
    let label = sh.complete(0, "bp add Reset", 12).unwrap();
    assert_eq!(label.candidates, vec!["ResetHandler".to_string()]);

    // Sandbox paths.
    let path = sh.complete(0, "cat Logs/tr", 11).unwrap();
    assert_eq!(path.candidates, vec!["Logs/trace.txt".to_string()]);
    let dir_only = sh.complete(0, "cd L", 4).unwrap();
    assert_eq!(dir_only.candidates, vec!["Logs/".to_string()]);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn is_read_only_rejects_mutating_expansions_in_arguments() {
    let dir = scratch("ro_fastpath");
    let mut sh = make_shell(&dir);

    assert!(sh.is_read_only(0, "echo hello $USER").unwrap());
    for unsafe_line in [
        "echo $(touch /pwned.txt)",
        "echo `touch /pwned.txt`",
        "echo ${X:=mutated}",
        "echo $((X = 42))",
    ] {
        assert!(!sh.is_read_only(0, unsafe_line).unwrap(), "must not be read-only: {unsafe_line}");
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn arithmetic_short_circuits_ternary_caps_depth_and_preserves_quotes() {
    let dir = scratch("arith_edge");
    let mut sh = make_shell(&dir);

    assert_eq!(run(&mut sh, "echo $(( 1 ? 42 : 1 / 0 ))"), ("42".to_string(), 0));
    assert_eq!(run(&mut sh, "echo $(( 0 ? 1 / 0 : 99 ))"), ("99".to_string(), 0));
    assert_eq!(run(&mut sh, "X=0; echo $(( 1 ? (X = 10) : (X = 99) )) $X"), ("10 10".to_string(), 0));
    assert_eq!(run(&mut sh, "X=0; echo $(( 0 ? (X = 10) : (X = 77) )) $X"), ("77 77".to_string(), 0));

    // Quotes and braced/quoted `))` inside `$((...))` are preserved without panic or truncation.
    assert_eq!(run(&mut sh, "echo $(( $(echo \"1 + 2\") ))"), ("3".to_string(), 0));
    assert_eq!(run(&mut sh, "echo $(( $(echo '))' > /dev/null; echo 1) + 2 ))"), ("3".to_string(), 0));
    assert_eq!(run(&mut sh, "X=5; echo $(( ${X:-))} + 1 ))"), ("6".to_string(), 0));
    // Malformed / unclosed inner delimiters never panic (NeedsMoreInput on interactive submit, clean error in read-only).
    for malformed in [
        "echo $(( ${a\\))",
        "echo $(( $(echo ')' \\))",
        "echo $(( ${a ))",
        "echo $(( `touch /nope ))",
    ] {
        sh.submit_read_only(0, malformed).unwrap();
        let out = sh.take_output();
        assert!(out.contains("Error:"), "{malformed}: {out}");
    }
    assert!(!dir.join("nope").exists());

    // Deeply nested assignments and ternaries hit MAX_ARITH_DEPTH cleanly.
    let deep_assign = format!("echo $(( {}0 ))", "a = ".repeat(80));
    let (out, status) = run(&mut sh, &deep_assign);
    assert_eq!(status, 1);
    assert!(out.contains("nested deeper than"), "{out}");

    let deep_ternary = format!("echo $(( {}0{} ))", "1 ? ".repeat(80), " : 0".repeat(80));
    let (out, status) = run(&mut sh, &deep_ternary);
    assert_eq!(status, 1);
    assert!(out.contains("nested deeper than"), "{out}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn glob_rejects_parent_chroot_fallthrough_and_completion_filters_control_bytes() {
    let dir = scratch("glob_sec");
    let root = dir.join("home");
    std::fs::create_dir_all(root.join("tmp")).unwrap();
    std::fs::write(root.join("tmp/decoy.txt"), "decoy").unwrap();
    std::fs::write(root.join("safe.txt"), "ok").unwrap();
    #[cfg(unix)]
    std::fs::write(root.join("evil\x1b]52;c;abc\x07.txt"), "x").unwrap();

    let mut sh = make_shell(&root);
    // At `/`, `../*` must never fall through into `<root>/tmp/*`; POSIX returns literal `../*`.
    assert_eq!(run(&mut sh, "echo ../*"), ("../*".to_string(), 0));
    assert_eq!(run(&mut sh, "echo /../*"), ("/../*".to_string(), 0));

    // Completion must omit filenames containing ESC/control bytes.
    let comp = sh.complete(0, "cat ", 4).unwrap();
    assert!(comp.candidates.contains(&"safe.txt".to_string()), "{comp:?}");
    assert!(!comp.candidates.iter().any(|c| c.contains('\x1b') || c.contains('\x07') || c.starts_with("evil")), "{comp:?}");

    let _ = std::fs::remove_dir_all(&dir);
}
