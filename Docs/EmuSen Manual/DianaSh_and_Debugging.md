# DianaSh and Debugging

**DianaSh** (`Platform/dianash`) is EmuSen's Unix-inspired command shell and core-agnostic hardware debugging console. It runs both as a standalone terminal executable (`dianash`, shipped alongside the full-screen terminal editor `nano` in `Platform/dianash-program`) and as an embeddable shell library inside `emusen_platform` connected to live emulation sessions, library tools, save-media tools, and developer checks.

For the C header contracts powering DianaSh see [Platform C Interfaces](Platform_C_Interfaces.md). Every builtin and module command also ships an individual manual page under [Docs/man/](../man/) accessible directly via `man <command>`.

---

## 1. Standalone `dianash` and `nano`

`Platform/dianash-program` builds two standalone executables:

- **`dianash`:** Starts with its virtual root `/` mapped to Galaxia's home directory (`tree::tree().home()`).
  - **Interactive mode:** Running `dianash` on an interactive terminal opens the prompt (`DianaSh #: `) with command history, reverse incremental search (`Ctrl+R`), Emacs-style editing (`Ctrl+A`/`E`/`W`/`U`/`K`/`L`), multi-line terminal wrapping, contextual `Tab` completion, and `Ctrl+C` cancellation wired directly to the shell's cancel flag. Standalone `dianash` loads `dianash-text`, `emusen-dev-module`, and `emusen-testing-module` out of the box.
  - **Script / one-shot mode:** `dianash -c <line> [<line>...]` executes each argument as a shell line non-interactively and exits with the last line's `$?` status code.
- **`nano <path>`:** Full-screen terminal text editor shipped beside `dianash`. Honors the `DIANASH_ROOT` sandbox environment variable, refuses paths outside the sandbox or non-interactive redirected terminals with exit status `1`, and supports cursor navigation, `Home`, `End`, `Page Up`, `Page Down`, `Enter`, `Backspace`, `Delete`, `^O` to save, and `^X` to exit.

When created through `emusen_platform` (`dianash.h` v1.2, including `dianash_complete`), the host supplies live service tables (`emusen.session`, `emusen.library`, `emusen.games`, `emusen.scrape`) and loads all EmuSen emulator, library, save-media, and debugging modules.

---

## 2. Shell Syntax, Builtins, Sandbox, and `man`

`Platform/dianash/src/{lexer,ast,parser,interp,builtins,complete,sandbox,man}.rs` implements a POSIX/bash-compatible shell language:

- **Quoting & expansion:** Single quotes (`'...'`), double quotes (`"..."` with `\"`, `\\`, `\$`, `` \` `` escapes), `\<newline>` line continuation outside single quotes, ANSI-C quoting (`$'...'` supporting `\n`, `\r`, `\t`, `\\`, `\'`, `\xHH`, `\uHHHH`), leading unquoted tilde (`~` -> `/`), brace expansion (`{a,b}`, `{1..5}`), and sandbox-bounded pathname globbing (`*`, `?`, `[...]` with linear-time matching and POSIX literal fallback).
- **Variables, parameters & arithmetic:** Variable assignment (`VAR=value`), positional parameters (`$0`..`$9`, `$#`, `$@`, `$*`, passed into `source <path> [args...]` and functions), parameter operators (`${#var}`, `${var:-def}`, `${var:=def}`, `${var:+alt}`, `${var:?err}`, `${var#pat}`, `${var##pat}`, `${var%pat}`, `${var%%pat}`), command substitution (`$(...)` and `` `...` ``), checked 64-bit integer arithmetic (`$((...))`), and last exit status (`$?`).
- **Pipelines, grouping & redirection:** Command pipes (`|`) and combined stdout+stderr pipes (`|&`); output/error redirections (`>`, `>>`, `2>`, `2>>`, `2>&1`, `1>&2`, `&>`, `&>>`), virtual `/dev/null` sink, input redirection (`<`), and here-strings (`<<<`); isolated subshells `( ... )` and current-shell brace groups `{ ...; }` with group-level redirections.
- **Control flow, functions & options:** `if ...; then ...; elif ...; else ...; fi`, `for ... in ...; do ...; done`, `while` / `until ...; do ...; done`, `case ... in pat) ... ;; esac`, `break [N]`, `continue [N]`, list operators (`;`, `&&`, `||`, `!`), shell functions (`name() { ...; }` with `local` and `return`, capped at call depth 32), and `set` (`-e`, `-u`, `-x`, `-o pipefail`, `+e`/`+u`/`+x`/`+o pipefail`, `--`).
- **Built-in commands (`builtins.rs`):** `echo`, `cd`, `pwd`, `clear`, `true`, `false`, `test` (`[`), `history`, `set`, `help`, `man`, `ps`, `kill`, `tmux`, `whoami`, `who`, `su`, `useradd`, `userdel`, `passwd`, `shutdown`, plus language keywords `export`, `unset`, `source` (`.`), `local`, `return`, `which`, `command`, and `trust`.
- **Contextual completion (`complete.rs` / `dianash_complete`):** Completes command names, aliases, shell functions, variables, command subcommands (`bp`, `stack`, `trace`, `cores`, `cheat`, and others), live session spaces/CPUs/labels, and sandbox paths.
- **Path sandbox (`sandbox.rs`):** Resolves paths chroot-style per session (`session.cwd`) inside Galaxia's home directory (`DIANASH_ROOT` or `tree().home()`). A leading `/` refers to the sandbox root (such as `/Logs`, `/Cheats`, `/Games`, `/Media`); paths resolving outside the root (including after canonicalizing symlinks) are rejected. The sandbox provides a clean, portable workspace layout (a walled garden rather than an OS security boundary).
- **Online manual (`man`):** `man <command>` and `man -k <keyword>` display the plain-text manual pages shipped in `Docs/man/`.

---

## 3. Complete Table of Live DianaSh Command Modules

DianaSh's shell engine knows zero emulator types; every command domain is an independent module crate speaking `dianash_module.h`:

| Module ID | Crate (`Platform/`) | Key Commands | Summary |
|---|---|---|---|
| `dianash.text` | `dianash-text` | `sed`, `grep`, `wc`, `sort`, `uniq`, `awk`, `ls`, `cp`, `cat`, `head`, `tail`, `touch`, `find`, `xxd` (`hexdump`) *(note: `mv` and `rm` are intentionally suspended in the sandbox)* | Portable Unix text processing and read-safe file utilities over sandboxed paths. |
| `emusen.debug` | `emusen-debug` | `cpus`, `spaces`, `mem` (including `mem find`), `write`, `regs`, `setreg`, `mmio`, `vectors`, `addr`, `sprites`, `pal`, `channels`, `mute`, `eval`, `label`, `search`, `memfind`, `snapshot`, `diff`, `dump`, `load`, `tile`, `tilemap`, `tilemaps`, `debugcaps`, `gfxview`, `disasm`, `callers`, `writers`, `readers` | Core-agnostic CPU, memory, MMIO bitfield, graphics, pipeline, audio, disassembly, symbol, and memory-diff inspection over `emusen.session` (30 commands). |
| `emusen.trace` | `emusen-trace` | `bp`, `watch`, `step`, `runto` (including `runto dot`), `resume` (`continue` / `c`), `bt`, `cov`, `cdl`, `profile`, `counters`, `freeze`, `trace`, `events`, `framelog`, `dma`, `cophist`, `copflow`, `log` | Execution control, raster stepping, breakpoints, read/write watchpoints, call stacks, code coverage, 8-bit Code/Data Logging, instruction trace ring, hardware event capture, instruction profiling, access counters, DMA/coprocessor traces, and RAM freezes (18 commands). |
| `emusen.cheat` | `emusen-cheat` | `cheat` (`add`, `list`, `enable`, `disable`, `remove`, `clear`, `master`, `import`, `export`, `db`, `db find`, `db load`, `db update`, `db prune`) | Multi-console RAM poke and ROM patch cheats, `.cht` import/export, and cheat database lookup/maintenance. |
| `emusen.session` | `emusen-session` | `summary`, `coretop` | `summary` prints the attached core's free-text state dump (`No target attached.` when idle). Because `dianash_module.h` buffers command output rather than owning a live TTY, `coretop` currently returns an explicit refusal stating that an interactive terminal or frontend dashboard window is required. |
| `emusen.cores` | `emusen-cores-module` | `cores` (`ls`, `info`, `fetch`, `get`, `update`, `rollback`, `rm`, `verify`, `approve`, `default`) | Lists native and hosted cores, downloads/verifies SHA-256 allowlisted Libretro cores, manages player approvals, and assigns default engines per console. |
| `emusen.library` | `emusen-library-module` | `chd`, `pkg`, `rom` | Converts/verifies CHD disc images, creates/checks/patches/zips game packages, and hashes/checks/deduplicates ROMs through `emusen.library`. |
| `emusen.memcard` | `emusen-memcard-module` | `memcard` | Inspects, creates, copies, moves, deletes, imports, and exports saves on PS1, PS2, N64 Controller Pak, and Sega CD BRAM images without launching a core. |
| `emusen.scrape` | `emusen-scrape-module` | `scrape` | Plans ScreenScraper quota usage, runs artwork/metadata scraping jobs, checks queue status, and promotes covers via `emusen.scrape`. |
| `emusen.dev` | `emusen-dev-module` | `dupes`, `hwcount`, `qml-rules`, `esde-check`, `theme-check` | Code quality and performance tools: CPD duplicate checks, Linux hardware performance counters (`hwcount`), QML zero-logic linting, ES-DE corpus audits, and theme package validation. |
| `emusen.testing` | `emusen-testing-module` | `units`, `impact`, `coverage`, `shard`, `trial`, `results`, `ingest`, `queue` | Testing studio for blast-radius impact analysis, trial execution, result queries, log ingestion, and runner queue management. |

---

## 4. Core-Agnostic Hardware Debugging Workflows

Every command in `emusen.debug` and `emusen.trace` discovers processors, hardware units, memory spaces, and register schemas dynamically from the attached core's machine info. The exact same recipes work across NES, SNES, Game Boy, Genesis, N64, PlayStation, and PlayStation 2 cores.

### 4.1 Exploring Hardware Topology, Memory, and Disassembly

```sh
# Discover processors, hardware units, and memory spaces on the live core
cpus
spaces

# Inspect CPU/unit registers and resolved interrupt vectors
regs
vectors

# Hexdump 64 bytes from WRAM, write a byte, and decode a bus address
mem wram 0x0000 64
write wram 0x0010 0x42
addr 0x8000

# Disassemble 16 instructions (SNES 65816 accepts optional m8|m16 x8|x16 flags)
disasm main 0x8000 16

# Evaluate expressions and manage symbol labels
label load /Logs/game.labels
eval main "pc + 4"
eval main symbols player
```

### 4.2 Finding RAM Variables, Watchpoints, and Callers

```sh
# Snapshot a memory space before and after an in-game change, then diff
snapshot wram before
# ... perform action in game ...
diff before

# Search RAM iteratively (unknown baseline, delta, signed/float, 1-level pointers) or scan byte patterns
search unknown wram -w 2 --dec
# ... gain 50 gold in game ...
search incby 50 --dec
search list 10 --dec
memfind wram "03 ?? FF"
mem find wram "A9 ?? 8D 00 21"
mem find rom "HERO" --kind relative

# Pin a value across frames or promote it to a persisted custom cheat
freeze add wram 007E 99 --dec
cheat from-freeze 1 --remove "Infinite lives"

# Record writes/reads dynamically (requires EMUSEN_CAP_DEBUG_READS for reads)
watch add wram 007E 1 write
watch add wram 007E 1 read
resume
watch summary 1

# Inspect static writers, readers, callers, and the live call stack
writers wram 007E
readers wram 007E
callers main 0x8120
bt
```

### 4.3 Breakpoints, Stepping, Coverage, and Profiling

```sh
# Set an execution breakpoint and continue execution
bp add main 0x8042
resume

# Step instructions or run to a scanline, raster dot, interrupt, or frame number
step 5
runto scanline 224
runto dot 120 88
runto dot any 256
runto irq
runto frame 120

# Arm the circular instruction trace logger, filter by expression, tail, export, or stream
trace on --cap 65536 --cond "pc >= \$8000"
trace tail 30
trace export /Logs/MoonRT/capture.trace
trace stream /Logs/MoonRT/live.trace
trace off

# Capture per-frame hardware register/DMA/IRQ events and inspect raster timing
events on ppu,dma,irq
events status
events list 40

# Measure executed code coverage, 8-bit Code/Data Logging (CDL), and hottest functions
cov arm
cdl on PRGROM
profile arm
# ... play section ...
cov status
cdl status
cdl save PRGROM /Logs/MoonRT/stage1.cdl
cdl load PRGROM /Logs/MoonRT/stage1.cdl --merge
profile hottest 20
cov export /Logs/VenusRT/stage1.cov
```

> **Loop scripting tip:** `c` is an interactive alias for `resume`. Inside a `for` or `while` loop, `continue` keeps its standard shell loop-control semantics, so use `resume` or `c` when resuming emulation inside shell scripts.

### 4.4 Inspecting Graphics, Audio, DMA, and Binary Dumps

```sh
# Render an 8x8 tile, bulk tilemap layers, rendered tilemaps, MMIO bitfields, or hardware views
debugcaps
mmio
mmio PPU
tile vram 0x1000 4
tilemap vram 0x0000
tilemaps 0
gfxview "tilemap:0?scroll=1&sprites=1&grid=1"
gfxview ps1_vram
gfxview n64_rdp --json
sprites
pal 0

# Inspect audio voices and isolate channels cleanly
channels
mute 3 on

# Inspect DMA and coprocessor histories
dma
cophist
copflow

# Dump raw memory to /Logs/<CoreName>/<file> or reload it into a writable space
dump wram 0x0000 0x2000 ram_dump.bin
load wram 0x0000 ram_dump.bin
```

---

## 5. Extending DianaSh (`dianash_module.h` and `emusen_session.h`)

New shell commands never need to be hardcoded into `Platform/dianash`. Modules compile independently against `Platform/dianash/include/dianash_module.h` (ABI **v1.1**) — in Rust via `Platform/dianash-module` or in C/C++.

### 5.1 Module Manifest and Execution Contract

A module implements two entry points: `manifest()` and `run(call)`:

```json
{
  "manifest": 1,
  "id": "example.inspect",
  "version": "0.1.0",
  "services": [
    { "name": "emusen.session", "major": 1, "min_minor": 0, "required": true }
  ],
  "commands": [
    { "name": "inspect", "read_only": true, "usage": "  inspect  read-only example" }
  ],
  "aliases": [],
  "jobs": [],
  "settings": [],
  "approvals": false
}
```

- **Zero storage coupling:** Modules never link `Platform/galaxia`, `Platform/crystal`, or `Platform/library` directly. Every host capability arrives as a versioned service table requested in `services` and fetched during `run(call)` via `call.service(name, major)`.
- **Missing service handling:** If a required service is unavailable in the current host (for example running a debugger module in standalone `dianash` without a live session), DianaSh reports `DIANASH_SERVICE_MISSING` (`-266`) cleanly.
- **Read-only enforcement:** Commands marked `"read_only": true` remain usable even when the host attaches a read-only `emusen.session` table (`EMUSEN_CRYSTAL_SERVICE_READ_ONLY`).
- **Structured answers:** `run(call)` completes by calling `call.answer(...)` with stdout, stderr, and an exit status (`Answer::ok`, `Answer::fail`, or `Answer::fault`).

### 5.2 Session Service Table (`emusen_session.h` v1.7)

Modules requesting `"emusen.session"` major `1` receive a borrowed `emusen_session_v1` function table exposed by `emusen_crystal_session_service`. The table exposes:

- **Run control (`EMUSEN_SESSION_RUN_*`):** Pause, resume, step (`n`), step over, step out, run to address/interrupt/scanline/frame, and raster dot stepping (`EMUSEN_SESSION_RUN_TO_DOT`, `@since 1.7`).
- **Inspection & watches (`EMUSEN_SESSION_WATCH_*`, `EMUSEN_SESSION_CONDITION_*`):** Memory spaces, registers (CPUs and hardware units, writable via `set_register` when `DEBUG_SET_REGISTER` is claimed), disassembly (with `EMUSEN_DISASM_*` mode hints when `DEBUG_DISASSEMBLE_EX` is claimed), multi-mode space search (`space_search`, `@since 1.7`), write/read/both watchpoints, conditional or log-only breakpoints.
- **Capabilities & hardware views (`@since 1.5`, extended `@since 1.7`):** Architecture and v1.7 feature flags (`debug_caps`), bulk decoded tilemap layers (`tilemap_layers`), hardware image/pipeline views (`gfx_view`: PS1 VRAM/GP0-OT, N64 TMEM/RDP, framebuffer, and rendered composite `"tilemap:<index>[?scroll=1&sprites=1&grid=1]"`), declarative MMIO bitfield tables (`mmio_registers`, `@since 1.7`), and optional `oam_addr`/`tile_addr` on `sprites`.
- **Analysis (`EMUSEN_SESSION_COVERAGE_*`, `PROFILE_*`, `COUNTERS_*`, `TRACE_*`, `HW_EVENTS_*`, `CDL_*`, `TELEMETRY_*`):** Coverage bitmaps (arm, mark, query, export/import/merge), instruction profiler (`hottest`, `reset_stack`), per-address hardware counters with frame-recency heat-map slices (`EMUSEN_SESSION_COUNTERS_SLICE`, `@since 1.7`), circular trace ring with conditional filtering and file streaming (`trace_op`, `@since 1.7`), per-frame hardware event snapshots and RGBA raster canvas (`hw_events_op`, `@since 1.7`), 8-bit Code/Data Logger bitmaps (`cdl_op`, `@since 1.7`), and live telemetry (`UNITS`, `COUNTERS`, `PHASES`).
- **Cheats (`EMUSEN_SESSION_CHEAT_*`):** Add, list, enable, disable, remove, clear, master toggle, import, decode, and cheat database status.

Callers check optional minor-version entries using `EMUSEN_SESSION_HAS(table, field)` against the table's leading `size` field.

---

## Related Documentation

- [Platform C Interfaces](Platform_C_Interfaces.md) — Complete catalog of all 9 Platform C headers (`dianash.h`, `dianash_module.h`, `emusen_session.h`).
- [Save Media and Game Packages](Save_Media_and_Game_Packages.md) — Architecture behind `pkg`, `chd`, `rom`, `memcard`, and `scrape`.
- [Testing and Verification](Testing_and_Verification.md) — Using the `emusen.testing` studio and `emusen.dev` checks.
- [Docs/man/](../man/) — Individual Unix-style manual pages for every DianaSh command.
