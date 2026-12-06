//! MarsRT on the core ABI v1: `Core` over the machine and scan-out, descriptors, and settings (Mars_Native.md §7).

use std::sync::Arc;

use emusen_native::core::{
    self as v1, Accuracy, Audio, Axis, AxisControl, Battery, Button, Choice, Control, Controller, Create, Effect, FrameInfo, HwEvent, Info, Instruction,
    MachineInfo, Port, Processor, RasterPos, Region, Scope, Setting, SettingKind, Settings, Space, StateFormat, System, TraceRecord, Video, caps, event,
    flags, status,
};
use emusen_native::debug::{Hooks, cdl_cfg, cdl_write, disasm, hw_event, hw_events, raster, trace_cfg};
use emusen_native::ffi::{StateMachine, Status};

use super::{Core, PHASES, STATUS_NOT_A_ROM, space};
use crate::face::ExecutionFace;
use crate::machine::{Machine, SNAPSHOT_VERSION, STATE_VERSION};
use crate::memory::bus::StateShape;
use crate::rom::RomImage;
use crate::state::StateError;
use crate::vi::scan::{RASTER_WIDTH, Scanout};

/// `MarsDebugSpaces`' names, numbered as `ffi::space` numbers them.
pub const SPACES: [&str; 6] = ["RDRAM", "DMEM", "IMEM", "PIFRAM", "ROM", "CPU"];

/// `MarsCore.StickReach` and `CButtonThreshold`: a stick's full reach, and how far the right stick goes before a C button is held.
const STICK_REACH: f64 = 127.0;
const C_THRESHOLD: f64 = 0.5;

/// The joybus's button bits and the frontend's buttons, in `MarsCore.PadButtons`' order; the C buttons have no frontend button and
/// arrive on the right stick (Mars_Core.md §5).
const PAD: [(u32, Option<Control>, &str); 14] = [
    (11, Some(Control::Up), "Up"),
    (10, Some(Control::Down), "Down"),
    (9, Some(Control::Left), "Left"),
    (8, Some(Control::Right), "Right"),
    (15, Some(Control::A), "A"),
    (14, Some(Control::B), "B"),
    (12, Some(Control::Start), "Start"),
    (5, Some(Control::L), "L"),
    (4, Some(Control::R), "R"),
    (13, Some(Control::L2), "Z"),
    (3, None, "C Up"),
    (2, None, "C Down"),
    (1, None, "C Left"),
    (0, None, "C Right"),
];

const C_UP: u16 = 1 << 3;
const C_DOWN: u16 = 1 << 2;
const C_LEFT: u16 = 1 << 1;
const C_RIGHT: u16 = 1;

/// The file numbers: the cartridge's save, and the Controller Paks of ports 1 to 4, files 1 to 4.
pub const FILE_SAVE: u32 = 0;
pub const FILE_PAK: u32 = 1;
pub const PAKS: u32 = 4;
/// The battery files a machine can name.
pub const FILES: usize = 1 + PAKS as usize;

/// The battery file's extension and the paks', `MarsCore.PakExtension` for the first port, the names C# Mars and MarsRT have
/// always written, and `.2.mpk` to `.4.mpk` for the others (EmuSen_SaveMedia.md §7.2).
const SAVE_SUFFIX: &str = ".srm";
const PAK_SUFFIXES: [&str; PAKS as usize] = [".mpk", ".2.mpk", ".3.mpk", ".4.mpk"];
const PAK_LABELS: [&str; PAKS as usize] = ["Controller 1", "Controller 2", "Controller 3", "Controller 4"];

/// The pak a file number names, by its port.
fn pak_port(which: u32) -> Option<usize> {
    (FILE_PAK..FILE_PAK + PAKS).contains(&which).then(|| (which - FILE_PAK) as usize)
}

/// The run-scope settings as one value, so a group is applied only when it changed (Mars_Native.md §6.4.8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Values {
    pub face: ExecutionFace,
    pub idle_skip: bool,
    pub rsp_whole: bool,
    pub threaded: bool,
    pub deferred: bool,
    pub skip_repeated: bool,
    pub verify_rdp: bool,
    pub workers: u32,
    pub recompiler: bool,
    pub verify_blocks: bool,
    pub tier: u32,
    pub scale: i32,
    pub antialiasing: i32,
    pub gpu: bool,
}

impl Values {
    /// These, with the keys `settings` names replaced; every value has been checked against the schema.
    fn with(mut self, s: &Settings) -> Values {
        let switch = |key: &str, was: bool| s.get(key).map_or(was, |v| v == "true");
        let count = |key: &str, was: i64| s.get(key).and_then(|v| v.parse::<i64>().ok()).unwrap_or(was);
        if let Some(v) = s.get(EXECUTION_FACE).and_then(ExecutionFace::parse) {
            self.face = v;
        }
        self.idle_skip = switch(IDLE_SKIP, self.idle_skip);
        self.rsp_whole = switch(RSP_WHOLE, self.rsp_whole);
        self.threaded = switch(THREADED_RDP, self.threaded);
        self.deferred = switch(DEFERRED, self.deferred);
        self.skip_repeated = switch(SKIP_REPEATED, self.skip_repeated);
        self.verify_rdp = switch(VERIFY_RDP, self.verify_rdp);
        self.workers = count(RDP_WORKERS, self.workers as i64) as u32;
        self.recompiler = switch(RECOMPILER, self.recompiler);
        self.verify_blocks = switch(VERIFY_BLOCKS, self.verify_blocks);
        self.tier = count(BLOCK_TIER, self.tier as i64) as u32;
        self.scale = count(RENDER_SCALE, self.scale as i64) as i32;
        if let Some(v) = s.get(ANTIALIASING) {
            self.antialiasing = if v == "Off" { 1 } else { v[..1].parse().unwrap_or(1) };
        }
        self.gpu = switch(GPU, self.gpu);
        self
    }
}

pub const EXECUTION_FACE: &str = "execution_face";
pub const EXPANSION_PAK: &str = "ExpansionPak";
pub const BOOT: &str = "Boot";
pub const THREADED_RDP: &str = "ThreadedRdp";
pub const RDP_WORKERS: &str = "RdpWorkers";
pub const DEFERRED: &str = "DeferredPresentation";
pub const SKIP_REPEATED: &str = "SkipRepeatedScans";
pub const RENDER_SCALE: &str = "RenderScale";
pub const ANTIALIASING: &str = "Antialiasing";
pub const GPU: &str = "Gpu";
pub const RECOMPILER: &str = "Recompiler";
pub const IDLE_SKIP: &str = "IdleSkip";
pub const RSP_WHOLE: &str = "RspWhole";
pub const VERIFY_BLOCKS: &str = "VerifyBlocks";
pub const BLOCK_TIER: &str = "BlockTier";
pub const VERIFY_RDP: &str = "VerifyRdp";

/// `MarsCore`'s default for `RdpWorkers`: one per three processors, one to four.
fn default_workers() -> i64 {
    (std::thread::available_parallelism().map_or(1, |n| n.get()) as i64 / 3).clamp(1, 4)
}

fn switch(key: &str, label: &str, help: &str, default: bool, scope: Scope, effect: Effect) -> Setting {
    Setting { key: key.into(), label: label.into(), help: help.into(), kind: SettingKind::Switch, default: default.to_string(), scope, category: None, effect, advanced: false, hidden: false, restart: scope == Scope::Create }
}

fn hidden(mut s: Setting) -> Setting {
    s.hidden = true;
    s.advanced = true;
    s.category = Some("Tests".into());
    s
}

fn choices(values: &[(&str, &str)]) -> SettingKind {
    SettingKind::Choice(values.iter().map(|&(value, label)| Choice { value: value.into(), label: label.into(), help: None }).collect())
}

/// The settings, in `MarsCore.VideoSettings`' order with MarsRT's words where they differ, then MarsRT's own (Mars_Native.md §7.2).
pub fn schema() -> Vec<Setting> {
    let exact = || Effect::Exact;
    let mut list = vec![
        Setting {
            key: EXECUTION_FACE.into(),
            label: "Execution face".into(),
            help: "Chooses how MarsRT schedules the VR4300 and RSP. Both faces share the exact same CPU, FPU, TLB, RDP, VI, AI, and SI semantics, zero per-game hacks, and identical save states. Byte batches CPU/RSP sync into deterministic 64-cycle rounds (flushing immediately on any RCP register or memory access), clocks the RSP at the N64's hardware 62.5 MHz (2:3) RCP rate, and skips proven no-op RSP spin polls. Cycle runs the 1-cycle CPU/RSP lockstep reference oracle.".into(),
            kind: SettingKind::Choice(vec![
                Choice {
                    value: "byte".into(),
                    label: "Byte (Fast)".into(),
                    help: Some("64-cycle deterministic CPU/RSP rounds, 62.5 MHz (2:3) RCP clock, and idempotent RSP spin-poll skipping.".into()),
                },
                Choice {
                    value: "cycle".into(),
                    label: "Cycle (Reference)".into(),
                    help: Some("1-cycle CPU/RSP lockstep reference oracle.".into()),
                },
            ]),
            default: "byte".into(),
            scope: Scope::Run,
            category: None,
            effect: Effect::Accuracy {
                cost: "Cycle runs 1-cycle CPU/RSP lockstep and is slower in Rareware titles (GoldenEye 007, Donkey Kong 64, Perfect Dark); Byte keeps identical results while scheduling RSP at 64-cycle rounds and 62.5 MHz.".into(),
                accurate: "cycle".into(),
            },
            advanced: false,
            hidden: false,
            restart: false,
        },
        switch(THREADED_RDP, "Draw on a separate thread", "The display processor runs its lists on a thread of its own, behind marks on the memory it reaches. Exact: frame for frame the machine on one thread.", true, Scope::Run, exact()),
        Setting {
            key: RDP_WORKERS.into(),
            label: "Rasteriser threads".into(),
            help: "How many processors share each list when it runs on a thread of its own, each shading every Nth row. Exact at any count: frame for frame the machine on one thread. One per three cores is the default.".into(),
            kind: SettingKind::Count { min: 1, max: 8, step: 1 },
            default: default_workers().to_string(),
            scope: Scope::Run,
            category: None,
            effect: exact(),
            advanced: false,
            hidden: false,
            restart: false,
        },
        switch(DEFERRED, "Scan out while the next frame runs", "The picture is finished on another thread while the machine runs the next frame, exactly the picture it would have been.", true, Scope::Run, Effect::Latency { cost: "The picture reaches the screen one frame later.".into() }),
        switch(SKIP_REPEATED, "Skip a scan that repeats the last", "A scan whose registers and bytes match the last walk is not walked again. Exact; the picture is the same either way.", true, Scope::Run, exact()),
        Setting {
            key: RENDER_SCALE.into(),
            label: "Internal resolution".into(),
            help: "The picture drawn at a multiple of the console's, beside the exact drawing games read back. Threads help; 2x is what most machines can hold at full speed.".into(),
            kind: choices(&[("1", "1"), ("2", "2"), ("3", "3"), ("4", "4")]),
            default: "1".into(),
            scope: Scope::Run,
            category: None,
            effect: Effect::Enhancement { cost: "Each step costs its square in drawing: 2x is four times the pixels, 4x sixteen.".into(), hardware: "1".into() },
            advanced: false,
            hidden: false,
            restart: false,
        },
        Setting {
            key: ANTIALIASING.into(),
            label: "Antialiasing".into(),
            help: "Each pixel of the picture averaged from a drawing that many times finer each way, which smooths edges and shimmering textures. With the internal resolution it is held to four: at 2x resolution the most is 2x.".into(),
            kind: choices(&[("Off", "Off"), ("2x", "2x"), ("3x", "3x"), ("4x", "4x")]),
            default: "Off".into(),
            scope: Scope::Run,
            category: None,
            effect: Effect::Enhancement { cost: "It multiplies the drawing's cost like the internal resolution.".into(), hardware: "Off".into() },
            advanced: false,
            hidden: false,
            restart: false,
        },
        switch(GPU, "Draw the multiple on the graphics card", "The picture at an internal resolution above one is shaded by the graphics card rather than by the processor's own threads, which is where nearly all of that setting's cost is. It needs Vulkan; without it the setting does nothing and the processor draws as before. It changes nothing at 1x, and the drawing the game itself reads back is never the card's.", false, Scope::Run, exact()),
        switch(EXPANSION_PAK, "Expansion Pak", "The memory accessory that doubles the console's 4MB. A few games refuse to start without it and more use it when it is there. Takes effect when a game is next loaded; a save state resumes with the memory it was made with.", true, Scope::Create, Effect::None),
        switch(RECOMPILER, "Compile the processor's code", "The processor's code is compiled to the host's machine code in blocks, each compared with memory before it runs, on a thread of its own. Exact: frame for frame the interpreter, which is what off leaves running, slower.", true, Scope::Run, exact()),
        hidden(switch(IDLE_SKIP, "Pass the idle loop whole", "The idle loop passed in one piece, as C#'s Cpu.SkipIdle. Exact either way.", true, Scope::Run, exact())),
        hidden(switch(RSP_WHOLE, "Run the signal processor whole inside the idle loop", "A running signal processor run to its next event inside the idle loop, as C#'s RunBlocks. Exact either way.", true, Scope::Run, exact())),
        hidden(switch(VERIFY_BLOCKS, "Check the compiled blocks", "The interpreter run beside the blocks and compared after every instruction; for tests.", false, Scope::Run, exact())),
        hidden(Setting {
            key: BLOCK_TIER.into(),
            label: "Recompiler tier".into(),
            help: "Which step of the recompiler runs: 0 the furthest built, 1 decoded blocks, 2 compiled, 3 compiled with registers held; for tests.".into(),
            kind: SettingKind::Count { min: 0, max: 15, step: 1 },
            default: "0".into(),
            scope: Scope::Run,
            category: None,
            effect: exact(),
            advanced: true,
            hidden: true,
            restart: false,
        }),
        hidden(switch(VERIFY_RDP, "Check the drain's bytes", "Every byte the display processor's thread touches checked against the marks, as Mars's EMUSEN_MARS_VERIFY_RDP; for tests.", false, Scope::Run, exact())),
        hidden(switch(BOOT, "Boot as the corpus boots", "The boot code handed off and nothing loaded beside it, neither the save chip nor the pak, as the test corpus boots a machine; for tests.", false, Scope::Create, Effect::None)),
    ];
    list.retain(|s| s.check().is_ok());
    list
}

impl Values {
    /// The run-scope values the schema's defaults give.
    pub fn defaults() -> Values {
        defaults()
    }
}

/// The run-scope values the schema's defaults give.
fn defaults() -> Values {
    Values {
        face: ExecutionFace::Byte,
        idle_skip: true,
        rsp_whole: true,
        threaded: true,
        deferred: true,
        skip_repeated: true,
        verify_rdp: false,
        workers: default_workers() as u32,
        recompiler: true,
        verify_blocks: false,
        tier: 0,
        scale: 1,
        antialiasing: 1,
        gpu: false,
    }
}

fn pad() -> Controller {
    Controller {
        id: "n64.pad".into(),
        label: "Controller".into(),
        ports: vec![0, 1, 2, 3],
        buttons: PAD.iter().map(|&(bit, control, label)| Button { bit, control, label: label.into() }).collect(),
        axes: vec![
            AxisControl { axis: 0, control: Some(Axis::LeftX), trigger: false, label: "Stick X".into() },
            AxisControl { axis: 1, control: Some(Axis::LeftY), trigger: false, label: "Stick Y".into() },
            AxisControl { axis: 2, control: Some(Axis::RightX), trigger: false, label: "C Left and Right".into() },
            AxisControl { axis: 3, control: Some(Axis::RightY), trigger: false, label: "C Up and Down".into() },
        ],
    }
}

/// The files a machine of the system can name: the cartridge's save chip, the game's, and a Controller Pak in each port, which a
/// player carries between games (EmuSen_SaveMedia.md §7.2).
fn battery() -> Vec<Battery> {
    let paks = (0..PAKS).map(|n| Battery::removable(FILE_PAK + n, PAK_SUFFIXES[n as usize]).medium("n64.pak").label(PAK_LABELS[n as usize]).port(n));
    std::iter::once(Battery::game(FILE_SAVE, SAVE_SUFFIX)).chain(paks).collect()
}

/// The blank picture shown before the first scan, as C#'s `Blank(DefaultScreenHeight)`: 640 by 480, black and opaque.
const BLANK_HEIGHT: usize = 480;

fn blank() -> &'static [u8] {
    static BLANK: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    BLANK.get_or_init(|| [0u8, 0, 0, 0xFF].repeat(RASTER_WIDTH * BLANK_HEIGHT))
}

impl Core {
    /// The run-scope values applied, each group only when it changed or on the first call, in C#'s `ApplyOptions` order: the options,
    /// the threads, the recompiler, the multiple (Mars_Native.md §6.4.8).
    pub fn apply(&mut self, want: Values) {
        let fresh = self.applied.is_none();
        let was = self.applied.unwrap_or(want);
        if fresh || want.face != was.face {
            self.machine.set_face(want.face);
        }
        if fresh || (want.idle_skip, want.rsp_whole) != (was.idle_skip, was.rsp_whole) {
            self.machine.options.idle_skip = want.idle_skip;
            self.machine.options.rsp_whole = want.rsp_whole;
        }
        if fresh || (want.threaded, want.deferred, want.skip_repeated, want.verify_rdp, want.workers) != (was.threaded, was.deferred, was.skip_repeated, was.verify_rdp, was.workers) {
            self.set_threads(want.threaded, want.deferred, !want.skip_repeated, want.verify_rdp, want.workers);
        }
        if fresh || (want.recompiler, want.verify_blocks, want.tier) != (was.recompiler, was.verify_blocks, was.tier) {
            self.set_recompiler(want.recompiler, want.verify_blocks, want.tier);
        }
        if fresh || (want.scale, want.antialiasing, want.gpu) != (was.scale, was.antialiasing, was.gpu) {
            self.set_multiple(want.scale, want.antialiasing, want.gpu);
        }
        self.applied = Some(want);
    }

    /// The signal processor's coverage armed as the hooks say, and what it recorded since the last drain moved into the hooks'
    /// bitmap for processor 1, which `debug_coverage` drains (Mars_Native.md §7.3).
    fn sync_rsp_coverage(&mut self) {
        let mut armed = false;
        {
            let hooks = &mut self.machine.cpu.hooks.shared;
            let trace = &mut self.machine.bus.sp.trace;
            if let Some(Some(c)) = hooks.coverage.get_mut(1) {
                match trace.as_mut() {
                    Some(t) => {
                        for (into, from) in c.bits.iter_mut().zip(t.bits.iter_mut()) {
                            *into |= *from;
                            *from = 0;
                        }
                        c.covered += t.recorded;
                        t.recorded = 0;
                    }
                    None => {
                        **trace = Some(Box::default());
                        armed = true;
                    }
                }
            } else if trace.is_some() {
                **trace = None;
            }
        }
        if armed {
            self.machine.bus.sp_clear_poll();
        }
    }

    /// `STATE_SIZE` for both kinds when a frame changed what the state's length depends on, as a game's first touch of its save chip
    /// does; the crate measures sizes only after a load (EmuSen_CoreAPI.md §6.9, §6.19). A change of the registers written alone moves
    /// both sizes by eight bytes a register, which needs no measuring: a game writing at random can add registers every frame.
    fn tell_state_size(&mut self, before: StateShape) {
        let now = self.machine.bus.state_shape();
        if now == before {
            return;
        }
        let (full, snapshot) = match self.told {
            Some((shape, full, snapshot)) if full > 0 && snapshot > 0 && StateShape { registers: now.registers, ..shape } == now => {
                let moved = 8 * (now.registers as i64 - shape.registers as i64);
                (full + moved, snapshot + moved)
            }
            _ => (self.state(false).map_or(0, |n| n as i64), self.state(true).map_or(0, |n| n as i64)),
        };
        self.told = Some((now, full, snapshot));
        v1::emit(event::STATE_SIZE, full, 0);
        v1::emit(event::STATE_SIZE, snapshot, 1);
    }

    /// The paks the host keeps apart put back as they stood before a load, their `Dirty` as it was, so the load writes no file; a
    /// port whose pak differs from the state's is told a new one was inserted (EmuSen_CoreAPI.md §6.27, EmuSen_SaveMedia.md §7.2).
    fn keep_paks(&mut self, kept: [Option<crate::memory::controller::ControllerPak>; 4]) {
        for (port, pak) in self.machine.bus.si.controllers.iter_mut().zip(kept) {
            let differs = match (&port.pak, &pak) {
                (Some(state), Some(kept)) => state.data != kept.data,
                (None, None) => false,
                _ => true,
            };
            *port.inserted |= differs && pak.is_some();
            port.pak = pak;
        }
    }

    fn state(&self, snapshot: bool) -> Result<usize, StateError> {
        self.machine.state_size(snapshot)
    }
}

impl StateMachine for Core {
    type Error = StateError;

    /// `MarsCore.LoadState`: the fields, everything a C# load derives from them, then the picture; a state of the other RDRAM size
    /// rebuilds the machine, and the scan-out with it.
    fn load_state(&mut self, data: &[u8]) -> Result<(), StateError> {
        let rdram = self.machine.rdram_bytes();
        // A walk still out reads the device's pictures, which a state read empties (Mars_Gpu.md §14.3).
        if self.machine.join_presentation(&mut self.scanout) {
            self.frame_serial += 1;
        }
        if self.skip_rendering {
            self.sync_device_frame();
        }
        let kept = self.paks_apart.then(|| self.machine.bus.si.controllers.each_ref().map(|c| c.pak.clone()));
        self.machine.restore_state(data)?;
        let was = self.unsaved;
        self.unsaved = [true; FILES];
        if let Some(kept) = kept {
            self.keep_paks(kept);
            self.unsaved[FILE_PAK as usize..].copy_from_slice(&was[FILE_PAK as usize..]);
        }
        if self.machine.rdram_bytes() != rdram {
            self.scanout = Scanout::default();
            v1::emit(event::MACHINE_INFO, 0, 0);
        }
        self.scanout.forget();
        if !self.skip_rendering {
            let presented = self.machine.present_now(&mut self.scanout);
            self.shown = presented.walked;
            self.frame_serial += 1;
        }
        let rate = self.frame_rate();
        if rate != self.rate_told {
            self.rate_told = rate;
            v1::emit(event::MACHINE_INFO, 0, 0);
        }
        Ok(())
    }

    /// A state while words are pending has no size, so it is reported as none and the save that follows gives the reason.
    fn state_size(&self) -> usize {
        self.state(false).unwrap_or(0)
    }

    fn save_state(&self, out: &mut [u8]) -> Result<usize, StateError> {
        self.machine.save_state(out, false)
    }

    fn layout(&self) -> String {
        self.machine.layout(false).unwrap_or_default()
    }
}

impl v1::Core for Core {
    const CAPABILITIES: u64 = caps::RESET
        | caps::PRESENT
        | caps::PHASES
        | caps::AUDIO_PEEK
        | caps::MUTES
        | caps::AXES
        | caps::SETTINGS
        | caps::SNAPSHOT
        | caps::FRAME_SERIAL
        | caps::ROW_REPEAT
        | caps::BATTERY_DIRTY
        | caps::ROM_PATCHES
        | caps::SETTING_NOTES
        | caps::DEBUG
        | caps::DEBUG_REGISTERS
        | caps::DEBUG_DISASSEMBLE
        | caps::DEBUG_READS
        | caps::TELEMETRY
        | caps::PRESENCE
        | caps::DEBUG_TRANSLATE
        | caps::DEBUG_SET_REGISTER
        | caps::DEBUG_DISASSEMBLE_EX
        | caps::DEBUG_TRACE
        | caps::DEBUG_EVENTS
        | caps::DEBUG_CDL
        | caps::DEVICE_PICTURE;

    fn info() -> Info {
        Info {
            id: "marsrt".into(),
            name: "MarsRT".into(),
            display_name: Some("MarsRT (Rust)".into()),
            version: env!("CARGO_PKG_VERSION").into(),
            license: "GPL-3.0-or-later".into(),
            authors: vec!["EmuSen".into()],
            description: Some("The project's Nintendo 64 core, a Rust port of the retired C# Mars, with a recompiler and the display processor on threads of its own.".into()),
            systems: vec![System {
                id: "n64".into(),
                name: "Nintendo 64".into(),
                extensions: vec![".z64".into(), ".n64".into(), ".v64".into()],
                regions: vec![Region::Ntsc, Region::Pal],
                controllers: vec![pad()],
                firmware: Vec::new(),
                development: false,
            }],
            deterministic: true,
            accuracy: Some(Accuracy {
                measured_with: "defaults (execution_face = \"byte\")".into(),
                suite: "the N64 test ROM corpus, the conformance kit, and recorded reference digests".into(),
                notes: "Default Byte face is verified against the N64 test ROM corpus and conformance kit; Cycle (execution_face = \"cycle\") runs 1-cycle CPU/RSP lockstep matching recorded reference digests.".into(),
            }),
            ..Info::default()
        }
    }

    fn settings_schema() -> Vec<Setting> {
        schema()
    }

    fn status_text(code: i32) -> Option<String> {
        let words = match code {
            STATUS_NOT_A_ROM => "not a Nintendo 64 cartridge image",
            -12 => "an RDRAM size that is neither 4 MB nor 8 MB",
            -13 => "more pending display-processor words than a snapshot holds",
            -14 => "pending display-processor words, which only a snapshot can carry",
            _ => return None,
        };
        Some(words.to_owned())
    }

    /// `MarsCore.LoadRom`: the machine with the Expansion Pak or without, the save chip and the first port's pak from their files,
    /// then every run-scope setting applied as a fresh machine of C#'s is; with `Boot`, the corpus's hand-off and nothing beside it.
    fn create(r: &Create<'_>) -> Result<Self, i32> {
        let image = RomImage::from_image(r.image).map_err(|e| {
            v1::detail(&format!("not a Nintendo 64 image: {e:?}"));
            STATUS_NOT_A_ROM
        })?;
        let expansion = r.settings.get(EXPANSION_PAK) == Some("true");
        let mut saved = None;
        let mut paks: [Option<&[u8]>; PAKS as usize] = [None; PAKS as usize];
        for file in &r.files {
            match (file.which, pak_port(file.which)) {
                (FILE_SAVE, _) => saved = Some(file.data.to_vec()),
                (_, Some(port)) => paks[port] = Some(file.data),
                (which, None) => {
                    v1::detail(&format!("file {which} is not one MarsRT takes"));
                    return Err(status::BAD_FILE);
                }
            }
        }
        let machine = if r.settings.get(BOOT) == Some("true") {
            Machine::boot(Arc::new(image), expansion)
        } else {
            let mut m = Machine::load_rom(Arc::new(image), expansion, saved, paks[0].map(<[u8]>::to_vec));
            m.insert_paks([paks[1], paks[2], paks[3]], r.shared_removable);
            m
        };
        let mut core = Core::new(machine);
        if let Some(l) = r.device.filter(|l| l.get_instance_proc_addr.is_some() && l.device != 0) {
            // SAFETY: the host's lent handles and loader outlive this machine (EmuSen_CoreAPI.md §6.29).
            let lent = unsafe { crate::rdp::gpu::Lent::from_raw(l.get_instance_proc_addr.unwrap(), l.instance, l.physical_device, l.device, l.api_version, l.queue_family, l.queue_index, l.host_queue_family) };
            core.machine.set_gpu_lend(Some((lent, l.done)));
        }
        // Every port holds a controller at create (EmuSen_CoreAPI.md §6.36); a frontend empties the ones no player holds.
        core.machine.bus.si.controllers.iter_mut().for_each(|c| c.present = true);
        core.paks_apart = r.shared_removable;
        core.apply(defaults().with(&r.settings));
        core.rate_told = core.frame_rate();
        Ok(core)
    }

    fn machine_info(&self) -> MachineInfo {
        let bus = &self.machine.bus;
        let pal = bus.cart.as_ref().is_some_and(|c| c.is_pal);
        let rom = bus.cart.as_ref().map_or(0, |c| c.rom.len() as u32);
        MachineInfo {
            system: "n64".into(),
            region: Some(if pal { Region::Pal } else { Region::Ntsc }),
            frame_rate: self.frame_rate(),
            video: Video { base_width: 320, base_height: 240, max_width: (RASTER_WIDTH * 4) as u32, max_height: 576 * 4, aspect: (4, 3), formats: Vec::new() },
            audio: Audio { rate: crate::memory::ai::DEFAULT_SAMPLE_RATE, channels: vec!["AI Left".into(), "AI Right".into()] },
            ports: (0..4).map(|port| Port { port, controller: Some("n64.pad".into()) }).collect(),
            spaces: SPACES
                .iter()
                .enumerate()
                .map(|(id, &name)| {
                    let id = id as u32;
                    Space {
                        read_only: id == space::ROM,
                        cheats: matches!(id, space::RDRAM | space::DMEM | space::IMEM | space::PIF_RAM),
                        reports_stores: matches!(id, space::RDRAM | space::DMEM | space::IMEM | space::PIF_RAM),
                        reports_loads: matches!(id, space::RDRAM | space::DMEM | space::IMEM | space::PIF_RAM | space::ROM),
                        view: id == space::CPU,
                        ..Space::new(id, name)
                    }
                })
                .collect(),
            processors: vec![
                Processor { id: 0, name: "CPU".into(), pc_bits: 32, registers: super::host::cpu_registers(), code_space: Some(space::CPU) },
                Processor { id: 1, name: "RSP".into(), pc_bits: 12, registers: super::host::rsp_registers(), code_space: Some(space::IMEM) },
            ],
            battery: battery(),
            state: StateFormat { format: "MARS".into(), version: STATE_VERSION as i64, loads_from: vec![STATE_VERSION as i64, SNAPSHOT_VERSION as i64] },
            phases: ["machine", "machine/rdp-wait", "present", "present/rdp-wait", "present/walk-join"].map(String::from).to_vec(),
            patches: (rom > 0).then(|| (0, rom - 1)),
            skip_rendering_state_neutral: false,
            firmware: Vec::new(),
        }
    }

    fn reset(&mut self) -> Result<(), i32> {
        let shape = self.machine.bus.state_shape();
        if self.machine.join_presentation(&mut self.scanout) {
            self.frame_serial += 1;
        }
        self.machine.reset();
        self.scanout.reset();
        self.shown = false;
        self.profile = [0; PHASES];
        self.is_viewer_logged = 0;
        if !self.skip_rendering {
            let presented = self.machine.present_now(&mut self.scanout);
            self.shown = presented.walked;
            self.frame_serial += 1;
        }
        self.tell_state_size(shape);
        let rate = self.frame_rate();
        if rate != self.rate_told {
            self.rate_told = rate;
            v1::emit(event::MACHINE_INFO, 0, 0);
        }
        Ok(())
    }

    fn advance(&mut self, _detail: &mut u64) -> Result<(), i32> {
        let shape = self.machine.bus.state_shape();
        Core::advance(self);
        self.tell_state_size(shape);
        self.tell_host();
        Ok(())
    }

    fn present(&mut self) -> Result<(), i32> {
        self.present_profiled();
        self.tell_host();
        Ok(())
    }

    fn set_options(&mut self, bits: u32) {
        self.skip_rendering = bits & flags::OPTION_SKIP_RENDERING != 0;
    }

    fn frame_count(&self) -> i64 {
        self.machine.total_frames
    }

    fn phases(&self) -> Vec<i64> {
        self.profile.to_vec()
    }

    fn frame_info(&self) -> FrameInfo {
        let (width, height, repeat) = if self.scanout.width == 0 { (RASTER_WIDTH as u32, BLANK_HEIGHT as u32, 1) } else { (self.scanout.width, self.scanout.height, self.scanout.row_repeat.max(1)) };
        FrameInfo {
            row_repeat: repeat as i32,
            flags: (if self.shown { flags::FRAME_WALKED } else { 0 }) | (if self.cheats_held() { flags::FRAME_CHEATS_HELD } else { 0 }),
            lines: Core::lines(width, height),
            aspect_num: 4,
            aspect_den: 3,
            serial: self.frame_serial,
            ..FrameInfo::rgba(width as i32, height as i32)
        }
    }

    fn frame(&mut self) -> &[u8] {
        if self.scanout.width == 0 {
            return blank();
        }
        self.sync_device_frame();
        &self.scanout.frame
    }

    fn frame_device(&mut self) -> Result<Option<v1::DeviceFrame>, i32> {
        if !self.scanout.device_picture {
            return Ok(None);
        }
        let Some(pictures) = self.machine.bus.dp.multiple.pictures() else {
            return Ok(None);
        };
        let Some(p) = pictures.handed_picture() else {
            return Ok(None);
        };
        if p.value == 0 || p.width == 0 || p.height == 0 {
            return Ok(None);
        }
        pictures.tell(p.value);
        Ok(Some(v1::DeviceFrame {
            size: 0,
            format: v1::pixel::RGBA8888,
            buffer: p.buffer,
            offset: 0,
            width: p.width as i32,
            height: p.height as i32,
            stride: p.width as i32 * 4,
            reserved: 0,
            ready: p.ready,
            value: p.value,
        }))
    }

    fn audio_rate(&self) -> i32 {
        self.machine.bus.ai.sample_rate(self.machine.bus.vi.video_clock())
    }

    fn audio_buffered(&self) -> usize {
        self.machine.bus.ai.samples.len()
    }

    fn drain_audio(&mut self, out: &mut [i16], max_frames: usize) -> usize {
        let n = self.machine.bus.ai.drain_into(out, max_frames);
        apply_stereo_mutes(&mut out[..n], self.audio_mutes);
        n
    }

    fn set_audio_limit(&mut self, samples: usize) {
        *self.machine.bus.ai.limit = samples.max(2);
    }

    fn peek_audio(&self, out: &mut [i16]) -> usize {
        let samples = &self.machine.bus.ai.samples;
        let copied = out.len().min(samples.len());
        for (to, &from) in out[..copied].iter_mut().zip(samples.iter()) {
            *to = from;
        }
        apply_stereo_mutes(&mut out[..copied], self.audio_mutes);
        samples.len()
    }

    fn set_mutes(&mut self, mask: u32) -> Result<(), i32> {
        self.audio_mutes = mask;
        Ok(())
    }

    fn set_buttons(&mut self, port: u32, mask: u32, changed: u32) -> Result<(), i32> {
        let c = self.machine.bus.si.controllers.get_mut(port as usize).ok_or(status::NO_SUCH_PORT)?;
        c.buttons = (c.buttons & !(changed as u16)) | (mask & changed) as u16;
        Ok(())
    }

    /// `MarsCore.SetAxis`: the stick to its reach, rounded as C# rounds, and the right stick's halves as the C buttons.
    fn set_axis(&mut self, port: u32, axis: u32, value: f64) -> Result<(), i32> {
        let c = self.machine.bus.si.controllers.get_mut(port as usize).ok_or(status::NO_SUCH_PORT)?;
        let value = value.clamp(-1.0, 1.0);
        let hold = |buttons: &mut u16, bit: u16, on: bool| *buttons = if on { *buttons | bit } else { *buttons & !bit };
        match axis {
            0 => c.stick_x = (value * STICK_REACH).round_ties_even() as i8,
            1 => c.stick_y = (-value * STICK_REACH).round_ties_even() as i8,
            2 => {
                hold(&mut c.buttons, C_LEFT, value <= -C_THRESHOLD);
                hold(&mut c.buttons, C_RIGHT, value >= C_THRESHOLD);
            }
            3 => {
                hold(&mut c.buttons, C_UP, value <= -C_THRESHOLD);
                hold(&mut c.buttons, C_DOWN, value >= C_THRESHOLD);
            }
            _ => return Err(status::NOT_SUPPORTED),
        }
        Ok(())
    }

    fn settle(&mut self) {
        self.machine.settle();
    }

    fn snapshot_size(&self) -> usize {
        self.state(true).unwrap_or(0)
    }

    fn save_snapshot(&mut self, out: &mut [u8]) -> Result<usize, i32> {
        self.machine.save_state(out, true).map_err(|e| e.status())
    }

    fn snapshot_layout(&self) -> String {
        self.machine.layout(true).unwrap_or_default()
    }

    fn space_size(&self, space: u32) -> Result<i64, i32> {
        if space == space::CPU {
            return Ok(1 << 32);
        }
        self.memory(space).map(|m| m.len() as i64).ok_or(status::NO_SUCH_SPACE)
    }

    fn space_read(&mut self, space: u32, address: u32, out: &mut [u8]) -> Result<(), i32> {
        self.read_memory(space, address, out)
    }

    fn space_write(&mut self, space: u32, address: u32, data: &[u8]) -> Result<(), i32> {
        self.write_memory(space, address, data).map(|_| ())
    }

    fn battery(&self, which: u32) -> Result<(&[u8], u32), i32> {
        let unsaved = self.unsaved.get(which as usize).copied().unwrap_or(false);
        let changed = |dirty: bool| flags::BATTERY_TRACKED | if dirty || unsaved { flags::BATTERY_CHANGED } else { 0 };
        let bus = &self.machine.bus;
        match which {
            FILE_SAVE => Ok((bus.save.contents().unwrap_or(&[]), changed(bus.save.dirty()))),
            which => {
                let port = pak_port(which).ok_or(status::BAD_FILE)?;
                Ok(bus.si.controllers[port].pak.as_ref().map_or((&[][..], flags::BATTERY_TRACKED), |p| (&p.data[..], changed(p.dirty))))
            }
        }
    }

    fn battery_saved(&mut self, which: u32) -> Result<(), i32> {
        if let Some(unsaved) = self.unsaved.get_mut(which as usize) {
            *unsaved = false;
        }
        match which {
            FILE_SAVE => self.machine.bus.save.set_dirty(false),
            which => {
                let port = pak_port(which).ok_or(status::BAD_FILE)?;
                if let Some(pak) = &mut self.machine.bus.si.controllers[port].pak {
                    pak.dirty = false;
                }
            }
        }
        Ok(())
    }

    fn set_rom_patches(&mut self, triples: &[u32]) -> Result<(), i32> {
        Core::set_rom_patches(self, triples);
        Ok(())
    }

    fn set_settings(&mut self, settings: &Settings) -> Result<(), i32> {
        let now = self.applied.unwrap_or_else(defaults);
        self.apply(now.with(settings));
        Ok(())
    }

    fn setting_notes(&self) -> Vec<(String, String)> {
        self.notes()
    }

    fn debug_hooks(&mut self) -> Option<&mut Hooks> {
        self.sync_rsp_coverage();
        Some(&mut self.machine.cpu.hooks.shared)
    }

    /// `RunFrame`'s observed loop, its phases kept as the plain frame keeps them; bit 0 runs the first instruction unchecked, bit 1
    /// continues the frame the last call stopped inside.
    fn debug_run_frame(&mut self, bits: u32, detail: &mut u64) -> Result<u32, i32> {
        self.sync_rsp_coverage();
        self.machine.cpu.hooks.settle_flags();
        if bits & emusen_native::debug::run::CONTINUE == 0 {
            self.profile = [0; PHASES];
        }
        let (started, waited) = (std::time::Instant::now(), self.drain_waited());
        let shape = self.machine.bus.state_shape();
        let why = self.machine.run_frame_debug(bits & emusen_native::debug::run::UNCHECKED != 0, bits & emusen_native::debug::run::CONTINUE != 0);
        *detail = self.machine.cpu.hooks.stop_detail;
        self.tell_state_size(shape);
        self.tell_host();
        self.profile[0] += started.elapsed().as_nanos() as i64;
        self.profile[1] += (self.drain_waited() - waited).max(0);
        Ok(why)
    }

    fn debug_registers(&self, processor: u32) -> Result<Vec<i64>, i32> {
        self.registers(processor).ok_or(status::NOT_SUPPORTED)
    }

    fn debug_set_register(&mut self, processor: u32, index: u32, value: u64) -> Result<(), i32> {
        self.set_register(processor, index, value)
    }

    fn debug_disassemble(&mut self, processor: u32, space: u32, address: u32, count: u32) -> Result<Vec<Instruction>, i32> {
        <Self as v1::Core>::debug_disassemble_ex(self, processor, space, address, count, disasm::AUTO)
    }

    fn debug_disassemble_ex(&mut self, processor: u32, space: u32, address: u32, count: u32, flags: u32) -> Result<Vec<Instruction>, i32> {
        match processor {
            0 => {
                if flags & !disasm::MIPS64 != 0 {
                    return Err(status::NOT_SUPPORTED);
                }
            }
            1 => {
                if flags != 0 {
                    return Err(status::NOT_SUPPORTED);
                }
            }
            _ => return Err(status::NOT_SUPPORTED),
        }
        <Self as v1::Core>::space_size(self, space)?;
        let rsp = processor == 1 || space == space::IMEM || space == space::DMEM;
        let start = address & !3;
        let mut out = Vec::with_capacity(count as usize);
        let mut buf = [0u8; 4];
        for i in 0..count {
            let at = start.wrapping_add(i.wrapping_mul(4));
            self.read_memory(space, at, &mut buf)?;
            let word = u32::from_be_bytes(buf);
            let pc = match space {
                space::IMEM | space::DMEM => at & 0xFFC,
                space::RDRAM => 0x8000_0000 | at,
                space::ROM => 0xB000_0000u32.wrapping_add(at),
                space::PIF_RAM => 0xBFC0_07C0u32.wrapping_add(at),
                _ => at,
            };
            out.push(crate::cpu::disasm::decode_instruction(word, at, pc, rsp));
        }
        Ok(out)
    }

    fn debug_set_trace(&mut self, processor_mask: u32, trace_flags: u32) -> Result<(), i32> {
        if trace_flags & !trace_cfg::ALL != 0 || processor_mask & !0b11 != 0 {
            return Err(status::NOT_SUPPORTED);
        }
        let h = &mut self.machine.cpu.hooks;
        if trace_flags & trace_cfg::CLEAR != 0 {
            h.trace_log.clear();
        }
        h.trace_mask = processor_mask;
        h.trace_flags = trace_flags & !trace_cfg::CLEAR;
        Ok(())
    }

    fn debug_trace_waiting(&self) -> Result<usize, i32> {
        Ok(self.machine.cpu.hooks.trace_log.len())
    }

    fn debug_trace_drain(&mut self, out: &mut [TraceRecord]) -> Result<usize, i32> {
        let log = &mut self.machine.cpu.hooks.trace_log;
        let n = out.len().min(log.len());
        for slot in &mut out[..n] {
            if let Some(rec) = log.pop_front() {
                *slot = rec;
            }
        }
        Ok(n)
    }

    fn debug_set_events(&mut self, categories: u32, stop_scanline: i32, stop_dot: i32) -> Result<(), i32> {
        if categories & !hw_event::ALL != 0 {
            return Err(status::NOT_SUPPORTED);
        }
        let valid_combo = match stop_scanline {
            raster::NONE => stop_dot == raster::NONE,
            raster::ANY => stop_dot >= 0,
            s if s >= 0 => stop_dot == raster::NONE || stop_dot >= 0,
            _ => false,
        };
        if !valid_combo {
            return Err(status::NOT_SUPPORTED);
        }
        let h = &mut self.machine.cpu.hooks;
        h.event_categories = categories;
        h.stop_scanline = stop_scanline;
        h.stop_dot = stop_dot;
        h.last_raster_hit = None;
        Ok(())
    }

    fn debug_events(&self, which: u32) -> Result<&[HwEvent], i32> {
        match which {
            hw_events::LAST_FRAME => Ok(&self.machine.cpu.hooks.events_last),
            hw_events::CURRENT_FRAME => Ok(&self.machine.cpu.hooks.events_current),
            _ => Err(status::NOT_SUPPORTED),
        }
    }

    fn debug_raster(&self) -> Result<RasterPos, i32> {
        let bus = &self.machine.bus;
        let cart_pal = bus.cart.as_ref().is_some_and(|c| c.is_pal);
        Ok(bus.vi.raster_pos(bus.cycles, self.machine.total_frames as u64, cart_pal))
    }

    fn debug_set_cdl(&mut self, space: u32, cdl_flags: u32) -> Result<(), i32> {
        if cdl_flags & !cdl_cfg::ALL != 0 {
            return Err(status::NOT_SUPPORTED);
        }
        let size = <Self as v1::Core>::space_size(self, space)? as usize;
        if space as usize >= crate::cpu::hooks::CDL_SPACES {
            return Err(status::NOT_SUPPORTED);
        }
        let idx = space as usize;
        let h = &mut self.machine.cpu.hooks;
        if cdl_flags & cdl_cfg::CLEAR != 0 {
            h.cdl_maps[idx].fill(0);
        }
        if cdl_flags & cdl_cfg::ARM != 0 {
            if h.cdl_maps[idx].len() != size {
                h.cdl_maps[idx].resize(size, 0);
            }
            h.cdl_armed[idx] = true;
        } else {
            h.cdl_armed[idx] = false;
        }
        h.cdl_any = h.cdl_armed.iter().any(|&a| a);
        Ok(())
    }

    fn debug_cdl_read(&self, space: u32) -> Result<&[u8], i32> {
        <Self as v1::Core>::space_size(self, space)?;
        if space as usize >= crate::cpu::hooks::CDL_SPACES {
            return Err(status::NOT_SUPPORTED);
        }
        Ok(&self.machine.cpu.hooks.cdl_maps[space as usize])
    }

    fn debug_cdl_write(&mut self, space: u32, address: u32, data: &[u8], mode: u32) -> Result<usize, i32> {
        if mode > cdl_write::OR {
            return Err(status::NOT_SUPPORTED);
        }
        let size = <Self as v1::Core>::space_size(self, space)? as usize;
        if space as usize >= crate::cpu::hooks::CDL_SPACES {
            return Err(status::NOT_SUPPORTED);
        }
        let map = &mut self.machine.cpu.hooks.cdl_maps[space as usize];
        if map.len() != size {
            map.resize(size, 0);
        }
        let start = address as usize;
        if start >= map.len() || data.is_empty() {
            return Ok(0);
        }
        let n = data.len().min(map.len() - start);
        if mode == cdl_write::OR {
            for (dst, &src) in map[start..start + n].iter_mut().zip(&data[..n]) {
                *dst |= src;
            }
        } else {
            map[start..start + n].copy_from_slice(&data[..n]);
        }
        Ok(n)
    }

    fn units(&self) -> Vec<emusen_native::core::Unit> {
        super::host::units()
    }

    fn counters(&self) -> Vec<emusen_native::core::Counter> {
        super::host::counters()
    }

    fn telemetry(&self, out: &mut [i64]) -> usize {
        self.telemetry_into(out)
    }

    fn set_present(&mut self, port: u32, present: bool) -> Result<(), i32> {
        if port >= 4 {
            return Err(status::NO_SUCH_PORT);
        }
        self.machine.set_present(port as usize, present);
        Ok(())
    }

    /// Kernel mode's view of the address, the TLB consulted and never faulted (`Mars_Debug.md` §4); the signal processor's
    /// addresses are its memories' own.
    fn debug_translate(&self, processor: u32, address: u32) -> Result<Option<u32>, i32> {
        match processor {
            0 => Ok(self.physical(address)),
            _ => Err(status::NOT_SUPPORTED),
        }
    }

    fn debug_pc(&self, processor: u32) -> Option<u64> {
        match processor {
            0 => Some(self.machine.cpu.pc),
            1 => Some(self.machine.bus.sp.processor.pc as u64),
            _ => None,
        }
    }

    fn battery_files(system: &str) -> Option<Vec<Battery>> {
        (system == "n64").then(battery)
    }
}

/// Applies the non-serialized stereo mute mask (bit 0 = Left, bit 1 = Right) to interleaved stereo PCM.
fn apply_stereo_mutes(samples: &mut [i16], mask: u32) {
    if mask == 0 {
        return;
    }
    let mute_l = mask & 1 != 0;
    let mute_r = mask & 2 != 0;
    if mute_l && mute_r {
        samples.fill(0);
        return;
    }
    for (i, s) in samples.iter_mut().enumerate() {
        if (i & 1 == 0 && mute_l) || (i & 1 == 1 && mute_r) {
            *s = 0;
        }
    }
}

emusen_native::core_exports!(Core; reset, present, phases, audio_peek, mutes, axes, settings, setting_notes, rom_patches, debug, debug_registers, debug_disassemble, debug_reads, telemetry, presence, debug_translate, debug_set_register, debug_disassemble_ex, debug_trace, debug_events, debug_cdl, device_picture);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_passes_its_own_checks_and_none_is_dropped() {
        let list = schema();
        assert_eq!(list.len(), 16);
        let face = list.iter().find(|s| s.key == EXECUTION_FACE).expect("execution_face setting");
        assert!(!face.advanced && !face.hidden && !face.restart);
        assert_eq!(face.scope, Scope::Run);
        assert_eq!(face.default, "byte");
        assert!(matches!(face.effect, Effect::Accuracy { ref accurate, .. } if accurate == "cycle"));
        let defaults = defaults();
        assert_eq!(defaults.face, ExecutionFace::Byte);
        let from_schema = Values { face: ExecutionFace::Cycle, workers: 0, ..defaults }
            .with(&Settings::parse(list.iter().map(|s| format!("{}={}\n", s.key, s.default)).collect::<String>().as_bytes()).unwrap());
        assert_eq!(from_schema, defaults);
    }

    use emusen_native::core::{BatteryKind, File};

    /// A machine of an image no state names, with these files, the paks kept apart or the game's.
    fn machine(files: &[(u32, Vec<u8>)], apart: bool) -> Core {
        let mut image = vec![0u8; 0x2000];
        image[..4].copy_from_slice(&[0x80, 0x37, 0x12, 0x40]);
        let settings = v1::exports::resolve(&schema(), b"ThreadedRdp=false\nDeferredPresentation=false\nRecompiler=false", true, true).unwrap();
        let files = files.iter().map(|(which, data)| File { which: *which, data }).collect();
        let request = Create { image: &image, settings, files, pixel_formats: 1, host_abi_version: 0x1_0009, shared_removable: apart, shared_console: false, device: None };
        <Core as v1::Core>::create(&request).unwrap_or_else(|e| panic!("refused {e}"))
    }

    fn pak(byte: u8) -> Vec<u8> {
        let mut data = crate::memory::controller::ControllerPak::default();
        crate::memory::controller::ControllerPak::format(&mut data.data[..]);
        data.data[0x500] = byte;
        data.data.to_vec()
    }

    #[test]
    fn the_paks_are_four_removable_slots_of_one_medium_labelled_by_port() {
        let files = battery();
        assert_eq!((files[0].which, files[0].suffix.as_str(), files[0].kind), (0, ".srm", BatteryKind::Game));
        for n in 0..4u32 {
            let b = &files[1 + n as usize];
            assert_eq!((b.which, b.kind, b.medium.as_deref(), b.port), (1 + n, BatteryKind::Removable, Some("n64.pak"), Some(n)));
            assert_eq!(b.label.as_deref(), Some(PAK_LABELS[n as usize]));
            assert!(b.suffix.ends_with(".mpk"));
        }
    }

    /// Per game, as C# Mars: the first port's pak always, formatted with no file, and another port's only from its file.
    #[test]
    fn per_game_the_first_port_has_a_pak_and_another_port_only_with_its_file() {
        let c = machine(&[(3, pak(7))], false);
        let ports = &c.machine.bus.si.controllers;
        assert!(ports[0].pak.is_some() && ports[1].pak.is_none() && ports[3].pak.is_none());
        assert_eq!(ports[2].pak.as_ref().unwrap().data[0x500], 7);
        assert_eq!(<Core as v1::Core>::battery(&c, 3).unwrap().0[0x500], 7);
        assert_eq!(<Core as v1::Core>::battery(&c, 2).unwrap().0.len(), 0);
    }

    /// Kept apart (EmuSen_CoreAPI.md §6.27): every port has a pak, a load leaves each as it stands and unchanged, and a port whose
    /// pak differs from the state's answers the next status as a pak newly inserted.
    #[test]
    fn kept_apart_a_load_leaves_each_pak_as_it_stands_and_tells_the_game_of_a_new_one() {
        let saver = machine(&[(2, pak(1))], true);
        assert!(saver.machine.bus.si.controllers.iter().all(|p| p.pak.is_some()));
        let mut state = vec![0u8; saver.state_size()];
        saver.save_state(&mut state).unwrap();
        let mut loader = machine(&[(1, pak(5)), (2, pak(9))], true);
        let before: Vec<(Vec<u8>, u32)> = (1..=4).map(|w| <Core as v1::Core>::battery(&loader, w).map(|(d, f)| (d.to_vec(), f)).unwrap()).collect();
        loader.load_state(&state).unwrap();
        for w in 1..=4u32 {
            assert_eq!(<Core as v1::Core>::battery(&loader, w).map(|(d, f)| (d.to_vec(), f)).unwrap(), before[w as usize - 1], "file {w}");
        }
        let ports = &loader.machine.bus.si.controllers;
        assert_eq!(ports.iter().map(|p| *p.inserted).collect::<Vec<_>>(), vec![true, true, false, false]);
    }

    #[test]
    fn the_pad_s_bits_are_the_joybus_s_and_each_is_named_once() {
        let mut bits: Vec<u32> = PAD.iter().map(|p| p.0).collect();
        bits.sort();
        assert_eq!(bits, (0..16).filter(|b| *b != 6 && *b != 7).collect::<Vec<_>>());
    }

    #[test]
    fn device_picture_capability_is_advertised_and_unlent_core_returns_none() {
        assert_ne!(<Core as v1::Core>::CAPABILITIES & caps::DEVICE_PICTURE, 0);
        let mut c = machine(&[], false);
        assert!(<Core as v1::Core>::frame_device(&mut c).unwrap().is_none());
    }

    #[test]
    fn reset_capability_resets_machine_preserving_saves_paks_face_and_patches() {
        assert_ne!(<Core as v1::Core>::CAPABILITIES & caps::RESET, 0);
        let mut c = machine(&[(2, pak(0x42))], false);
        assert_eq!(c.machine.options.face, ExecutionFace::Byte);
        // FlashRAM volatile command state must clear on reset while persistent data and dirty survive.
        c.machine.bus.save = crate::memory::save::SaveChip::new(crate::memory::save::save_type::FLASH_RAM);
        if let crate::memory::save::SaveDevice::Flash(ref mut flash) = c.machine.bus.save.device {
            flash.data[0x10] = 0xAB;
            flash.dirty = true;
            flash.mode = 4;
            flash.page.fill(0x5A);
            flash.page_number = 7;
            flash.status = crate::memory::save::STATUS_PROGRAM;
        }
        c.set_rom_patches(&[0x100, 0x77, crate::ffi::NO_COMPARE]);
        c.machine.press(0, 1 << 12, true);
        c.machine.set_stick(0, 0, 64);
        c.machine.set_stick(0, 1, -48);
        c.machine.bus.rdram[0x2000] = 0x99;
        c.machine.cpu.gpr[4] = 0x1234_5678;
        c.machine.cpu.pc = 0xFFFF_FFFF_8000_1234;
        c.machine.total_frames = 5;
        let serial_before = c.frame_serial;

        <Core as v1::Core>::reset(&mut c).unwrap();

        assert_eq!(c.machine.total_frames, 0);
        assert_eq!(c.machine.cpu.pc, crate::machine::boot::ENTRY_POINT);
        assert_eq!(c.machine.cpu.gpr[4], 0);
        assert_eq!(c.machine.bus.rdram[0x2000], 0);
        assert_eq!(c.machine.options.face, ExecutionFace::Byte);
        assert!(!*c.machine.bus.sp_byte_mode && !*c.machine.bus.sp_deferred && *c.machine.bus.sp_synced_cycle == 0);
        assert!(!*c.machine.bus.sp.poll_latched && c.machine.bus.sp.poll_skip_pc.is_none());
        assert_eq!(c.machine.bus.si.controllers[1].pak.as_ref().unwrap().data[0x500], 0x42);
        assert!(c.machine.bus.si.controllers.iter().all(|p| p.present));
        assert_eq!(c.machine.bus.si.controllers[0].buttons, 1 << 12);
        assert_eq!((c.machine.bus.si.controllers[0].stick_x, c.machine.bus.si.controllers[0].stick_y), (64, -48));
        assert!(c.machine.bus.rom_patches.is_some());
        assert!(matches!(
            &c.machine.bus.save.device,
            crate::memory::save::SaveDevice::Flash(f)
                if f.data[0x10] == 0xAB && f.dirty && f.mode == 0 && f.page == [0; 128] && f.page_number == 0 && f.status == 0
        ));
        assert!(c.frame_serial > serial_before);

        // Two machines run, reset identically, and run again must produce identical states.
        let mut a = machine(&[], false);
        let mut b = machine(&[], false);
        let mut detail = 0u64;
        for m in [&mut a, &mut b] {
            for _ in 0..2 {
                <Core as v1::Core>::advance(m, &mut detail).unwrap();
                <Core as v1::Core>::present(m).unwrap();
            }
            <Core as v1::Core>::reset(m).unwrap();
            for _ in 0..2 {
                <Core as v1::Core>::advance(m, &mut detail).unwrap();
                <Core as v1::Core>::present(m).unwrap();
            }
            m.machine.settle();
        }
        assert_eq!(a.machine.save_state_vec(false).unwrap(), b.machine.save_state_vec(false).unwrap());
    }

    #[test]
    fn reset_clears_scaled_vi_rasters_to_blank_black_frame() {
        let mut c = machine(&[], false);
        let scale2 = Settings::parse(b"RenderScale=2\n").unwrap();
        <Core as v1::Core>::set_settings(&mut c, &scale2).unwrap();

        let render_bright = |core: &mut Core| {
            let (fb, list_at) = (0x0018_0000u32, 0x0008_0000u32);
            // Issue a 32-bit RGBA fill-rectangle display list so RenderScale=2 populates the 2x shadow.
            let words: [u64; 5] = [
                0x2F30_0000_0000_0000, // SET_OTHER_MODES: cycle_type = fill
                0x3F18_0000_0000_0000 | (319u64 << 32) | fb as u64, // SET_COLOR_IMAGE: RGBA32, 320 wide
                0x2D00_0000_0000_0000 | (1280u64 << 12) | 960, // SET_SCISSOR: 320x240
                0x3700_0000_FF80_40FF, // SET_FILL_COLOR: bright orange RGBA32
                0x3600_0000_0000_0000 | (1276u64 << 44) | (956u64 << 32), // FILL_RECTANGLE
            ];
            for (idx, word) in words.into_iter().enumerate() {
                core.machine.bus.write64(list_at + (idx as u32) * 8, word);
            }
            core.machine.bus.write32(0x0410_0000, list_at);
            core.machine.bus.write32(0x0410_0004, list_at + 40);
            core.machine.join_rdp();
            for (reg, val) in [
                (0x00u32, 0x0000_0003u32), // VI_CONTROL (32-bit RGBA)
                (0x04, fb),
                (0x08, 320),
                (0x18, 525),
                (0x24, (108 << 16) | 748),
                (0x28, (34 << 16) | 514),
                (0x30, 0x200),
                (0x34, 0x400),
            ] {
                core.machine.bus.write32(0x0440_0000 + reg, val);
            }
            <Core as v1::Core>::present(core).unwrap();
        };

        let assert_blank = |core: &mut Core, label: &str| {
            let fi = <Core as v1::Core>::frame_info(core);
            assert_eq!((fi.width, fi.height * fi.row_repeat), (640, 480), "{label}: expected 640x480 logical blank");
            let px = <Core as v1::Core>::frame(core);
            assert_eq!(px.len(), (fi.width * fi.height * 4) as usize, "{label}: frame byte length");
            assert!(px.chunks_exact(4).all(|p| p == [0, 0, 0, 0xFF]), "{label}: expected solid black RGBA");
        };

        render_bright(&mut c);
        assert_eq!(<Core as v1::Core>::frame_info(&c).width, 1280);
        assert!(<Core as v1::Core>::frame(&mut c).chunks_exact(4).any(|p| p[1] != 0));

        // Immediately after reset() with rendering enabled, frame must be blank black at 1x (640x480 logical).
        <Core as v1::Core>::reset(&mut c).unwrap();
        assert_blank(&mut c, "right after reset");

        // After a boot frame where VI_ORIGIN is still 0, frame must remain blank black at 1x.
        let mut detail = 0u64;
        <Core as v1::Core>::advance(&mut c, &mut detail).unwrap();
        <Core as v1::Core>::present(&mut c).unwrap();
        assert_blank(&mut c, "boot frame with VI_ORIGIN == 0");

        // With skip_rendering enabled, reset() must clear scanout so frame() returns blank 640x480.
        render_bright(&mut c);
        assert!(<Core as v1::Core>::frame(&mut c).chunks_exact(4).any(|p| p[1] != 0));
        <Core as v1::Core>::set_options(&mut c, flags::OPTION_SKIP_RENDERING);
        <Core as v1::Core>::reset(&mut c).unwrap();
        let fi = <Core as v1::Core>::frame_info(&c);
        assert_eq!((fi.width, fi.height, fi.row_repeat), (640, 480, 1));
        assert_blank(&mut c, "skip_rendering after reset");
    }
}
