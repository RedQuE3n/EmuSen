//! Hardware inspection, PPU/video views, audio peek, telemetry, debug caps, and MMIO decode on `SessionService`.

use super::SessionService;
use crate::error::Result;
use crate::out::{json, text};
use crate::raw;
use crate::shapes::{AudioPeek, DebugCaps, MmioRegisters, SessionId, TelemetryCounter, TelemetryPhase, UnitInfo};
use serde_json::Value;

impl SessionService {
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

    /// Decoded `audio_peek` sample rate and PCM samples; `None` when absent or shorter than the header.
    pub fn audio_peek_samples(&self, session: SessionId) -> Result<Option<AudioPeek>> {
        let Some(bytes) = self.audio_peek(session)? else { return Ok(None) };
        if bytes.len() < 4 {
            return Ok(None);
        }
        let sample_rate = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let samples = bytes[4..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
        Ok(Some(AudioPeek { sample_rate, samples }))
    }

    /// A telemetry reading, EMUSEN_SESSION_TELEMETRY_*, as JSON.
    pub fn telemetry(&self, session: SessionId, kind: u32) -> Result<Value> {
        let f = entry!(self, telemetry);
        json("telemetry", &self.read(|o, l| unsafe { f(self.ctx, session, kind, o, l) })?)
    }

    /// Structured hardware unit register snapshots (`EMUSEN_SESSION_TELEMETRY_UNITS`, 1.6+).
    pub fn units(&self, session: SessionId) -> Result<Vec<UnitInfo>> {
        let f = entry!(self, telemetry);
        json("units", &self.read(|o, l| unsafe { f(self.ctx, session, raw::EMUSEN_SESSION_TELEMETRY_UNITS, o, l) })?)
    }

    /// Structured hardware unit register snapshots as raw JSON (`EMUSEN_SESSION_TELEMETRY_UNITS`, 1.6+).
    pub fn units_json(&self, session: SessionId) -> Result<Value> {
        self.telemetry(session, raw::EMUSEN_SESSION_TELEMETRY_UNITS)
    }

    /// Core telemetry counters (`EMUSEN_SESSION_TELEMETRY_COUNTERS`, 1.6+).
    pub fn telemetry_counters(&self, session: SessionId) -> Result<Vec<TelemetryCounter>> {
        let f = entry!(self, telemetry);
        json("telemetry_counters", &self.read(|o, l| unsafe { f(self.ctx, session, raw::EMUSEN_SESSION_TELEMETRY_COUNTERS, o, l) })?)
    }

    /// Core telemetry counters as raw JSON (`EMUSEN_SESSION_TELEMETRY_COUNTERS`, 1.6+).
    pub fn telemetry_counters_json(&self, session: SessionId) -> Result<Value> {
        self.telemetry(session, raw::EMUSEN_SESSION_TELEMETRY_COUNTERS)
    }

    /// Core frame timing phases (`EMUSEN_SESSION_TELEMETRY_PHASES`, 1.6+).
    pub fn telemetry_phases(&self, session: SessionId) -> Result<Vec<TelemetryPhase>> {
        let f = entry!(self, telemetry);
        json("telemetry_phases", &self.read(|o, l| unsafe { f(self.ctx, session, raw::EMUSEN_SESSION_TELEMETRY_PHASES, o, l) })?)
    }

    /// Core frame timing phases as raw JSON (`EMUSEN_SESSION_TELEMETRY_PHASES`, 1.6+).
    pub fn telemetry_phases_json(&self, session: SessionId) -> Result<Value> {
        self.telemetry(session, raw::EMUSEN_SESSION_TELEMETRY_PHASES)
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

    /// True when the provider implements `mmio_registers` (session service 1.7+).
    pub fn has_mmio_registers(&self) -> bool {
        has_entry!(self, mmio_registers)
    }

    /// Reads structured MMIO/unit register bitfield decode for the session's system as typed `MmioRegisters`.
    pub fn mmio_registers(&self, session: SessionId, group: Option<&str>) -> Result<MmioRegisters> {
        let f = entry!(self, mmio_registers);
        let (gp, gpl) = text(group);
        json("mmio_registers", &self.read(|o, l| unsafe { f(self.ctx, session, gp, gpl, o, l) })?)
    }

    /// Reads structured MMIO/unit register bitfield decode as raw JSON.
    pub fn mmio_registers_json(&self, session: SessionId, group: Option<&str>) -> Result<Value> {
        let f = entry!(self, mmio_registers);
        let (gp, gpl) = text(group);
        json("mmio_registers", &self.read(|o, l| unsafe { f(self.ctx, session, gp, gpl, o, l) })?)
    }
}
