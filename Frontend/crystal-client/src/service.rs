//! The session service, emusen.session@1, wrapped once: the table `emusen_crystal_session_service` hands out, its
//! major checked, each entry checked against the table's size before it is read, and every failure's words read with
//! the table's own last_error. The entries a front end calls are here; the debugger's are owed (EmuSen_Qt.md §1.1.1).

use crate::error::Result;
use crate::events::Event;
use crate::out::{check, copy_out, copy_out_absent, json, string, text, to_json};
use crate::raw;
use crate::runtime::Runtime;
use crate::shapes::{DebugCaps, ServiceInfo, SessionCodecs, SessionId, SessionRow, SpaceInfo, SystemRow};
use serde_json::Value;
use std::ptr::NonNull;

/// True when the provider table's byte size reaches the full slot at `offset`.
#[inline]
fn table_reaches(table: *const raw::emusen_session_v1, offset: usize) -> bool {
    let size = unsafe { std::ptr::addr_of!((*table).size).read() } as usize;
    size >= offset + std::mem::size_of::<usize>()
}

/// Reads slot `$f` only after confirming the provider's table size reaches it (`EMUSEN_SESSION_HAS`).
macro_rules! slot {
    ($self:ident, $f:ident) => {{
        let t = $self.table.as_ptr();
        let offset = std::mem::offset_of!(raw::emusen_session_v1, $f);
        if table_reaches(t, offset) { unsafe { std::ptr::addr_of!((*t).$f).read() } } else { None }
    }};
}

/// True when the provider's table reaches `$f` and provides a non-null pointer (`EMUSEN_SESSION_HAS`).
macro_rules! has_entry {
    ($self:ident, $f:ident) => {
        slot!($self, $f).is_some()
    };
}

/// The table's entry `$f` when the provider's table reaches it and has it, as EMUSEN_SESSION_HAS asks.
macro_rules! entry {
    ($self:ident, $f:ident) => {{
        match slot!($self, $f) {
            Some(f) => f,
            None => {
                let words = format!("The session service's table has no {}.", stringify!($f));
                return Err(crate::error::status(raw::EMUSEN_SVC_NOT_SUPPORTED, words));
            }
        }
    }};
}

/// A session's table, or the runtime's with no game; it lives as long as the runtime, which it keeps.
pub struct SessionService {
    rt: Runtime,
    table: NonNull<raw::emusen_session_v1>,
    ctx: *mut std::ffi::c_void,
}

// The table's calls are answered on the calling thread, a change waiting for the frame boundary.
unsafe impl Send for SessionService {}
unsafe impl Sync for SessionService {}

/// session_service's flags.
pub mod flags {
    pub use crate::raw::{EMUSEN_CRYSTAL_SERVICE_NO_GAME as NO_GAME, EMUSEN_CRYSTAL_SERVICE_READ_ONLY as READ_ONLY};
}

impl Runtime {
    /// The session's emusen.session@1 table; with flags::NO_GAME and session 0, the runtime's with no game.
    pub fn session_service(&self, session: SessionId, flags: u32) -> Result<SessionService> {
        let table = unsafe { self.lib().emusen_crystal_session_service(self.rt(), session, flags) };
        let table = NonNull::new(table as *mut raw::emusen_session_v1)
            .ok_or_else(|| crate::error::status(raw::EMUSEN_SVC_NO_SESSION, self.words()))?;
        let (version, ctx) = unsafe { ((*table.as_ptr()).version, (*table.as_ptr()).ctx) };
        if version >> 16 != raw::EMUSEN_SESSION_MAJOR {
            let words = format!(
                "The session service is version {}.{}; this program needs {}.x.",
                version >> 16,
                version & 0xffff,
                raw::EMUSEN_SESSION_MAJOR
            );
            return Err(crate::error::status(raw::EMUSEN_SVC_NOT_SUPPORTED, words));
        }
        Ok(SessionService { rt: self.clone(), table, ctx })
    }
}

impl SessionService {
    /// The words for the last failing call of the table on this thread.
    fn words(&self) -> String {
        let t = self.table.as_ptr();
        match unsafe { std::ptr::addr_of!((*t).last_error).read() } {
            Some(f) => copy_out(|o, l| unsafe { f(self.ctx, o, l) }, String::new)
                .ok()
                .map(|b| String::from_utf8_lossy(&b).into_owned())
                .unwrap_or_default(),
            None => String::new(),
        }
    }

    fn status(&self, n: i64) -> Result<i64> {
        check(n, || self.words())
    }

    fn read(&self, call: impl FnMut(*mut u8, usize) -> i64) -> Result<Vec<u8>> {
        copy_out(call, || self.words())
    }

    fn read_absent(&self, call: impl FnMut(*mut u8, usize) -> i64) -> Result<Option<Vec<u8>>> {
        copy_out_absent(call, || self.words())
    }

    /// The runtime the table belongs to.
    pub fn runtime(&self) -> &Runtime {
        &self.rt
    }

    /// Borrowed `emusen_session_v1` table pointer, valid for the lifetime of this service handle.
    pub fn raw_session_services(&self) -> *const raw::emusen_session_v1 {
        self.table.as_ptr()
    }

    /// The table's own sessions: its session, or none for the table with no game.
    pub fn sessions(&self) -> Result<Vec<SessionRow>> {
        let f = entry!(self, sessions);
        json("sessions", &self.read(|o, l| unsafe { f(self.ctx, o, l) })?)
    }

    /// The service's reading of a session.
    pub fn info(&self, session: SessionId) -> Result<ServiceInfo> {
        let f = entry!(self, info);
        json("info", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// The raw JSON object returned by `info` (including `system`, `byte_order`, and `capabilities`).
    pub fn info_json(&self, session: SessionId) -> Result<Value> {
        let f = entry!(self, info);
        json("info", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// Memory spaces exposed by the active session.
    pub fn spaces(&self, session: SessionId) -> Result<Vec<SpaceInfo>> {
        let f = entry!(self, spaces);
        json("spaces", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// The core's own words for its session.
    pub fn summary(&self, session: SessionId) -> Result<String> {
        let f = entry!(self, summary);
        string("summary", self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// The processor's halt state as JSON.
    pub fn halt_state(&self, session: SessionId, processor: u32) -> Result<Value> {
        let f = entry!(self, halt_state);
        json("halt_state", &self.read(|o, l| unsafe { f(self.ctx, session, processor, o, l) })?)
    }

    /// Memory spaces exposed by the session as JSON.
    pub fn spaces_json(&self, session: SessionId) -> Result<Value> {
        let f = entry!(self, spaces);
        json("spaces", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// `out.len()` bytes of a space by its name from `address`, as the space reads any address.
    pub fn space_read(&self, session: SessionId, space: &str, address: u32, out: &mut [u8]) -> Result<()> {
        let f = entry!(self, space_read);
        self.status(unsafe { f(self.ctx, session, space.as_ptr(), space.len(), address, out.as_mut_ptr(), out.len()) }).map(drop)
    }

    /// Writes `data` bytes into `space` starting at `address`.
    pub fn space_write(&self, session: SessionId, space: &str, address: u32, data: &[u8]) -> Result<()> {
        let f = entry!(self, space_write);
        self.status(unsafe { f(self.ctx, session, space.as_ptr(), space.len(), address, data.as_ptr(), data.len()) }.into()).map(drop)
    }

    /// Decodes a main-bus address to physical space/offset; `None` when absent.
    pub fn resolve_physical(&self, session: SessionId, address: u32) -> Result<Option<Value>> {
        let f = entry!(self, resolve_physical);
        self.read_absent(|o, l| unsafe { f(self.ctx, session, address, o, l) })?
            .map(|b| json("resolve_physical", &b))
            .transpose()
    }

    /// Processors exposed by the session as JSON.
    pub fn processors(&self, session: SessionId) -> Result<Value> {
        let f = entry!(self, processors);
        json("processors", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// Registers for `processor` as JSON.
    pub fn registers(&self, session: SessionId, processor: u32) -> Result<Value> {
        let f = entry!(self, registers);
        json("registers", &self.read(|o, l| unsafe { f(self.ctx, session, processor, o, l) })?)
    }

    /// Writes one register on `processor`.
    pub fn set_register(&self, session: SessionId, processor: u32, name: &str, value: u64) -> Result<()> {
        let f = entry!(self, set_register);
        self.status(unsafe { f(self.ctx, session, processor, name.as_ptr(), name.len(), value) }.into()).map(drop)
    }

    /// Disassembles `count` instructions for `processor` starting at `address`.
    pub fn disassemble(&self, session: SessionId, processor: u32, space: Option<&str>, address: u32, count: u32, hints: Option<&Value>) -> Result<Value> {
        let f = entry!(self, disassemble);
        let (sp, spl) = text(space);
        let hints_json = hints.map(to_json);
        let (hp, hpl) = hints_json.as_deref().map_or((std::ptr::null(), 0), |b| (b.as_ptr(), b.len()));
        json("disassemble", &self.read(|o, l| unsafe { f(self.ctx, session, processor, sp, spl, address, count, hp, hpl, o, l) })?)
    }

    /// Adds a code breakpoint from a JSON spec; returns its id.
    pub fn bp_add(&self, session: SessionId, processor: u32, spec: &Value) -> Result<i64> {
        let f = entry!(self, bp_add);
        let bytes = to_json(spec);
        self.status(unsafe { f(self.ctx, session, processor, bytes.as_ptr(), bytes.len()) })
    }

    /// Adds a data breakpoint from a JSON spec; returns its id.
    pub fn bp_add_data(&self, session: SessionId, processor: u32, spec: &Value) -> Result<i64> {
        let f = entry!(self, bp_add_data);
        let bytes = to_json(spec);
        self.status(unsafe { f(self.ctx, session, processor, bytes.as_ptr(), bytes.len()) })
    }

    /// Enables or disables a breakpoint by id.
    pub fn bp_set_enabled(&self, session: SessionId, processor: u32, id: u32, enabled: bool) -> Result<()> {
        let f = entry!(self, bp_set_enabled);
        self.status(unsafe { f(self.ctx, session, processor, id, enabled as u32) }.into()).map(drop)
    }

    /// Removes a breakpoint by id.
    pub fn bp_remove(&self, session: SessionId, processor: u32, id: u32) -> Result<()> {
        let f = entry!(self, bp_remove);
        self.status(unsafe { f(self.ctx, session, processor, id) }.into()).map(drop)
    }

    /// Lists breakpoints for `processor` as JSON.
    pub fn bp_list(&self, session: SessionId, processor: u32) -> Result<Value> {
        let f = entry!(self, bp_list);
        json("bp_list", &self.read(|o, l| unsafe { f(self.ctx, session, processor, o, l) })?)
    }

    /// Adds a memory watch; returns its id.
    pub fn watch_add(&self, session: SessionId, space: &str, address: u32, length: u32, kind: u32) -> Result<i64> {
        let f = entry!(self, watch_add);
        self.status(unsafe { f(self.ctx, session, space.as_ptr(), space.len(), address, length, kind) })
    }

    /// Removes a memory watch by id.
    pub fn watch_remove(&self, session: SessionId, id: u32) -> Result<()> {
        let f = entry!(self, watch_remove);
        self.status(unsafe { f(self.ctx, session, id) }.into()).map(drop)
    }

    /// Lists active memory watches as JSON.
    pub fn watch_list(&self, session: SessionId) -> Result<Value> {
        let f = entry!(self, watch_list);
        json("watch_list", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// Call stack frames for `processor` as JSON.
    pub fn call_stack(&self, session: SessionId, processor: u32, count: u32) -> Result<Value> {
        let f = entry!(self, call_stack);
        json("call_stack", &self.read(|o, l| unsafe { f(self.ctx, session, processor, count, o, l) })?)
    }

    /// DMA channels as JSON.
    pub fn dma_channels(&self, session: SessionId) -> Result<Value> {
        let f = entry!(self, dma_channels);
        json("dma_channels", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// Interrupt vectors as JSON.
    pub fn vectors(&self, session: SessionId) -> Result<Value> {
        let f = entry!(self, vectors);
        json("vectors", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// Decodes one tilemap entry at `address` in `space` as JSON.
    pub fn tilemap_entry(&self, session: SessionId, space: &str, address: u32) -> Result<Value> {
        let f = entry!(self, tilemap_entry);
        json("tilemap_entry", &self.read(|o, l| unsafe { f(self.ctx, session, space.as_ptr(), space.len(), address, o, l) })?)
    }

    /// Decodes one 8x8 tile's 64 palette indices at `address` in `space`.
    pub fn tile_pixels(&self, session: SessionId, space: &str, address: u32, bpp: u32) -> Result<Vec<u8>> {
        let f = entry!(self, tile_pixels);
        self.read(|o, l| unsafe { f(self.ctx, session, space.as_ptr(), space.len(), address, bpp, o, l) })
    }

    /// Active sprites table as JSON.
    pub fn sprites(&self, session: SessionId) -> Result<Value> {
        let f = entry!(self, sprites);
        json("sprites", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// Active palettes as JSON.
    pub fn palettes(&self, session: SessionId) -> Result<Value> {
        let f = entry!(self, palettes);
        json("palettes", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// Evaluates an expression against `processor` as JSON.
    pub fn evaluate(&self, session: SessionId, processor: u32, expr: &str) -> Result<Value> {
        let f = entry!(self, evaluate);
        json("evaluate", &self.read(|o, l| unsafe { f(self.ctx, session, processor, expr.as_ptr(), expr.len(), o, l) })?)
    }

    /// Packed tile sheet `[w_le, h_le, rgba...]`; empty or 0x0 if unexposed.
    pub fn tile_sheet(&self, session: SessionId) -> Result<Option<Vec<u8>>> {
        let f = entry!(self, tile_sheet);
        self.read_absent(|o, l| unsafe { f(self.ctx, session, o, l) })
    }

    /// Packed palette swatch `[w_le, h_le, rgba...]`; empty or 0x0 if unexposed.
    pub fn palette_swatch(&self, session: SessionId) -> Result<Option<Vec<u8>>> {
        let f = entry!(self, palette_swatch);
        self.read_absent(|o, l| unsafe { f(self.ctx, session, o, l) })
    }

    /// Audio peek buffer: sample rate `u32` followed by `i16` samples.
    pub fn audio_peek(&self, session: SessionId) -> Result<Option<Vec<u8>>> {
        let f = entry!(self, audio_peek);
        self.read_absent(|o, l| unsafe { f(self.ctx, session, o, l) })
    }

    /// Run control, EMUSEN_SESSION_RUN_*; 0, or RUN_TO_ADDRESS's breakpoint id.
    pub fn run_control(&self, session: SessionId, op: u32, processor: u32, argument: i64) -> Result<i64> {
        let f = entry!(self, run_control);
        self.status(unsafe { f(self.ctx, session, op, processor, argument) })
    }

    /// A cheat op, EMUSEN_SESSION_CHEAT_*, its arguments and answer as JSON; a change that answers a number gives it.
    pub fn cheat_op(&self, session: SessionId, op: u32, args: &Value) -> Result<Value> {
        let f = entry!(self, cheat_op);
        // A change answers its id, count or 0 as the return and copies nothing, so it is called once, never asked a length.
        let number = matches!(
            op,
            raw::EMUSEN_SESSION_CHEAT_ADD
                | raw::EMUSEN_SESSION_CHEAT_POKE
                | raw::EMUSEN_SESSION_CHEAT_ROM_PATCH
                | raw::EMUSEN_SESSION_CHEAT_ENABLE
                | raw::EMUSEN_SESSION_CHEAT_DISABLE
                | raw::EMUSEN_SESSION_CHEAT_REMOVE
                | raw::EMUSEN_SESSION_CHEAT_CLEAR
                | raw::EMUSEN_SESSION_CHEAT_IMPORT
                | raw::EMUSEN_SESSION_CHEAT_FILE_WRITE
        ) || (op == raw::EMUSEN_SESSION_CHEAT_MASTER && args.get("enabled").is_some());
        let args = to_json(args);
        if number {
            let n = self.status(unsafe { f(self.ctx, session, op, args.as_ptr(), args.len(), std::ptr::null_mut(), 0) })?;
            return Ok(Value::from(n));
        }
        let bytes = self.read(|o, l| unsafe { f(self.ctx, session, op, args.as_ptr(), args.len(), o, l) })?;
        if bytes.is_empty() { Ok(Value::Null) } else { json("cheat_op", &bytes) }
    }

    /// The session's automatic and explicit codec.
    pub fn cheat_codecs(&self, session: SessionId) -> Result<SessionCodecs> {
        let f = entry!(self, cheat_codecs);
        json("cheat_codecs", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// A telemetry reading, EMUSEN_SESSION_TELEMETRY_*, as JSON.
    pub fn telemetry(&self, session: SessionId, kind: u32) -> Result<Value> {
        let f = entry!(self, telemetry);
        json("telemetry", &self.read(|o, l| unsafe { f(self.ctx, session, kind, o, l) })?)
    }

    /// The sound channels and whether each is muted, as JSON.
    pub fn audio_channels(&self, session: SessionId) -> Result<Value> {
        let f = entry!(self, audio_channels);
        json("audio_channels", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// A sound channel muted or heard.
    pub fn set_channel_muted(&self, session: SessionId, channel: u32, muted: bool) -> Result<()> {
        let f = entry!(self, set_channel_muted);
        self.status(unsafe { f(self.ctx, session, channel, muted as u32) }.into()).map(drop)
    }

    /// A state saved at `path`, or at the default path with none.
    pub fn state_save(&self, session: SessionId, path: Option<&str>) -> Result<()> {
        let f = entry!(self, state_save);
        let (p, pl) = text(path);
        self.status(unsafe { f(self.ctx, session, p, pl) }.into()).map(drop)
    }

    /// The state at `path` loaded.
    pub fn state_load(&self, session: SessionId, path: &str) -> Result<()> {
        let f = entry!(self, state_load);
        self.status(unsafe { f(self.ctx, session, path.as_ptr(), path.len()) }.into()).map(drop)
    }

    /// Where a state goes by default.
    pub fn state_default_path(&self, session: SessionId) -> Result<String> {
        let f = entry!(self, state_default_path);
        string("state_default_path", self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// The process's log switch.
    pub fn log_switch(&self, on: bool) -> Result<()> {
        let f = entry!(self, log_switch);
        self.status(unsafe { f(self.ctx, on as u32) }.into()).map(drop)
    }

    /// Whether the process's log is on.
    pub fn log_status(&self) -> Result<bool> {
        let f = entry!(self, log_status);
        self.status(unsafe { f(self.ctx) }.into()).map(|n| n == 1)
    }

    /// The table's events of `kinds`, EMUSEN_SESSION_EVENT_*, oldest first.
    pub fn events_drain(&self, session: SessionId, kinds: u32) -> Result<Vec<Event>> {
        let f = entry!(self, events_drain);
        let bytes = self.read(|o, l| unsafe { f(self.ctx, session, kinds, o, l) })?;
        if bytes.is_empty() { Ok(Vec::new()) } else { json("events_drain", &bytes) }
    }

    /// What the runtime can open: `systems`' answer.
    pub fn games(&self) -> Result<Vec<SystemRow>> {
        let f = entry!(self, games);
        json("games", &self.read(|o, l| unsafe { f(self.ctx, o, l) })?)
    }

    /// The game at `path` opened as a new session with the named session's options; its id.
    pub fn open_game(&self, session: SessionId, path: &str, engine: Option<&str>) -> Result<SessionId> {
        let f = entry!(self, open_game);
        let (e, el) = text(engine);
        self.status(unsafe { f(self.ctx, session, path.as_ptr(), path.len(), e, el) }).map(|n| n as SessionId)
    }

    /// A console started empty as a new session; its id.
    pub fn open_console(&self, session: SessionId, console: &str, engine: Option<&str>) -> Result<SessionId> {
        let f = entry!(self, open_console);
        let (e, el) = text(engine);
        self.status(unsafe { f(self.ctx, session, console.as_ptr(), console.len(), e, el) }).map(|n| n as SessionId)
    }

    /// True when the provider implements `debug_caps` (session service 1.5+).
    pub fn has_debug_caps(&self) -> bool {
        has_entry!(self, debug_caps)
    }

    /// Architecture and dynamic debug capabilities as typed `DebugCaps`.
    pub fn debug_caps(&self, session: SessionId) -> Result<DebugCaps> {
        let f = entry!(self, debug_caps);
        json("debug_caps", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// Raw JSON returned by `debug_caps`.
    pub fn debug_caps_json(&self, session: SessionId) -> Result<Value> {
        let f = entry!(self, debug_caps);
        json("debug_caps", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// True when the provider implements `tilemap_layers` (session service 1.5+).
    pub fn has_tilemap_layers(&self) -> bool {
        has_entry!(self, tilemap_layers)
    }

    /// Bulk decoded tilemap layers as JSON array.
    pub fn tilemap_layers(&self, session: SessionId) -> Result<Value> {
        let f = entry!(self, tilemap_layers);
        json("tilemap_layers", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// True when the provider implements `gfx_view` (session service 1.5+).
    pub fn has_gfx_view(&self) -> bool {
        has_entry!(self, gfx_view)
    }

    /// Reads a hardware graphics image or pipeline command view by id; `None` when absent.
    pub fn gfx_view(&self, session: SessionId, view: &str) -> Result<Option<Vec<u8>>> {
        let f = entry!(self, gfx_view);
        self.read_absent(|o, l| unsafe { f(self.ctx, session, view.as_ptr(), view.len(), o, l) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Wrap {
        table: NonNull<raw::emusen_session_v1>,
    }

    unsafe extern "C" fn stub_caps(_: *mut std::ffi::c_void, _: u32, _: *mut u8, _: usize) -> i64 {
        0
    }

    unsafe extern "C" fn stub_gfx(_: *mut std::ffi::c_void, _: u32, _: *const u8, _: usize, _: *mut u8, _: usize) -> i64 {
        0
    }

    #[test]
    fn v15_tail_slots_respect_table_size_and_nullability() {
        let v14_size = std::mem::offset_of!(raw::emusen_session_v1, debug_caps);
        assert_eq!(v14_size % std::mem::size_of::<usize>(), 0);
        let mut truncated = vec![0usize; v14_size / std::mem::size_of::<usize>()];
        // Populate size=v14_size at start of allocation with no v1.5 tail bytes allocated.
        unsafe { std::ptr::write(truncated.as_mut_ptr().cast::<u32>(), v14_size as u32) };
        let w14 = Wrap { table: NonNull::new(truncated.as_mut_ptr().cast()).unwrap() };
        assert!(!has_entry!(w14, debug_caps));
        assert!(!has_entry!(w14, tilemap_layers));
        assert!(!has_entry!(w14, gfx_view));

        let full = raw::emusen_session_v1 {
            size: std::mem::size_of::<raw::emusen_session_v1>() as u32,
            debug_caps: Some(stub_caps),
            tilemap_layers: Some(stub_caps),
            gfx_view: Some(stub_gfx),
            ..unsafe { std::mem::zeroed() }
        };
        let w15 = Wrap { table: NonNull::from(&full) };
        assert!(has_entry!(w15, debug_caps));
        assert!(has_entry!(w15, tilemap_layers));
        assert!(has_entry!(w15, gfx_view));
        let full_null = raw::emusen_session_v1 { gfx_view: None, ..full };
        let w15_null = Wrap { table: NonNull::from(&full_null) };
        assert!(!has_entry!(w15_null, gfx_view));
    }
}
