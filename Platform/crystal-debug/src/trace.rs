//! Circular instruction trace ring buffer, conditional trace filtering, file streaming, and `.trace` export.

use crate::expr::{self, Context, Evaluator};
use crate::info::Info;
use crate::labels::LabelRegistry;
use emusen_core_host::Machine;
use emusen_native::core::sys::TraceRecord;
use emusen_native::core::caps;
use emusen_native::debug::{trace_cfg, trace_rec};
use std::collections::{HashMap, VecDeque};
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write};

pub const DEFAULT_CAPACITY: usize = 65_536;
pub const MAX_CAPACITY: usize = 1_000_000;

/// One formatted instruction trace row stored in the circular ring buffer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TraceEntry {
    pub seq: u64,
    pub cycle: u64,
    pub scanline: i32,
    pub dot: i32,
    pub processor: u8,
    pub cpu_name: String,
    pub pc: u64,
    pub pc_text: String,
    pub bytes_text: String,
    pub mnemonic: String,
    pub operands: String,
    pub label: Option<String>,
    pub regs_text: String,
    pub mem_text: String,
    pub flags: u32,
}

impl TraceEntry {
    /// Renders this trace row as one tab-aligned `.trace` log line.
    pub fn format_line(&self) -> String {
        let raster = if self.scanline >= 0 {
            if self.dot >= 0 { format!("SL:{:03} D:{:03}", self.scanline, self.dot) } else { format!("SL:{:03}", self.scanline) }
        } else {
            format!("CYC:{}", self.cycle)
        };
        let mut line = format!("{:<8} {:<11} {:<10} {:<12} {:<6} {:<16}", self.cpu_name, raster, self.pc_text, self.bytes_text, self.mnemonic, self.operands);
        if let Some(label) = &self.label {
            line.push_str(&format!(" ; {label}"));
        }
        if !self.regs_text.is_empty() {
            line.push_str(&format!("  {}", self.regs_text));
        }
        if !self.mem_text.is_empty() {
            line.push_str(&format!("  {}", self.mem_text));
        }
        line
    }
}

/// Snapshot of trace logger state for `TRACE_STATUS`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TraceStatus {
    pub supported: bool,
    pub armed: bool,
    pub processor_mask: u32,
    pub capacity: usize,
    pub buffered: usize,
    pub total_recorded: u64,
    pub streaming_path: Option<String>,
    pub condition: Option<String>,
}

/// Manages circular instruction trace buffering, conditional filtering, and file streaming.
pub struct TraceLogger {
    armed: bool,
    processor_mask: u32,
    cfg_flags: u32,
    capacity: usize,
    condition: Option<String>,
    remaining: Option<u32>,
    ring: VecDeque<TraceEntry>,
    total_recorded: u64,
    next_seq: u64,
    streaming_path: Option<String>,
    stream_writer: Option<BufWriter<File>>,
    drain_scratch: Vec<TraceRecord>,
    disasm_cache: HashMap<(u8, u64, u8, [u8; 8], u32), (String, String)>,
}

impl Default for TraceLogger {
    fn default() -> Self {
        Self::new()
    }
}

impl TraceLogger {
    pub fn new() -> Self {
        Self {
            armed: false,
            processor_mask: 0,
            cfg_flags: trace_cfg::MEMORY | trace_cfg::REGISTERS,
            capacity: DEFAULT_CAPACITY,
            condition: None,
            remaining: None,
            ring: VecDeque::new(),
            total_recorded: 0,
            next_seq: 1,
            streaming_path: None,
            stream_writer: None,
            drain_scratch: vec![TraceRecord::default(); 256],
            disasm_cache: HashMap::new(),
        }
    }

    pub fn is_armed(&self) -> bool {
        self.armed && self.processor_mask != 0
    }

    pub fn processor_mask(&self) -> u32 {
        self.processor_mask
    }

    pub fn cfg_flags(&self) -> u32 {
        self.cfg_flags
    }

    /// Validates a trace condition syntax against known processor register and trace field symbols.
    pub fn validate_condition(info: &Info, condition: &str) -> Result<(), String> {
        let mut ctx = ValidationContext { info };
        Evaluator::new(&mut ctx).evaluate(condition).map(|_| ()).map_err(|e| e.message().to_string())
    }

    /// Arms tracing with the specified processor bitmask, ring capacity, optional filter expression, and capture flags.
    pub fn arm(
        &mut self,
        machine: &mut Machine,
        info: &Info,
        processor_mask: u32,
        capacity: usize,
        condition: Option<String>,
        memory: bool,
        registers: bool,
    ) -> Result<(), (i32, String)> {
        if !machine.library().claims(caps::DEBUG_TRACE) {
            return Err((-1103, "This core does not support instruction tracing.".to_string()));
        }
        let condition = condition.filter(|c| !c.trim().is_empty());
        if let Some(cond) = condition.as_deref() {
            Self::validate_condition(info, cond).map_err(|w| (-1106, w))?;
        }
        let mut flags = 0u32;
        if memory {
            flags |= trace_cfg::MEMORY;
        }
        if registers {
            flags |= trace_cfg::REGISTERS;
        }
        machine
            .debug_set_trace(processor_mask, flags)
            .map_err(|code| (code, machine.words(i64::from(code))))?;
        self.capacity = capacity.clamp(1, MAX_CAPACITY);
        while self.ring.len() > self.capacity {
            self.ring.pop_front();
        }
        self.processor_mask = processor_mask;
        self.cfg_flags = flags;
        self.condition = condition;
        self.remaining = None;
        self.armed = processor_mask != 0;
        Ok(())
    }

    /// Arms a bounded instruction trace for the next `count` instructions on `processor`.
    pub fn arm_countdown(&mut self, machine: &mut Machine, info: &Info, processor: u32, count: u32) -> Result<(), (i32, String)> {
        if processor >= 32 {
            return Err((-1104, format!("processor {processor} is out of trace mask range")));
        }
        self.arm(machine, info, 1u32 << processor, self.capacity, None, true, true)?;
        self.remaining = Some(count.max(1));
        Ok(())
    }

    /// Disarms tracing on the core without clearing already buffered entries.
    pub fn disarm(&mut self, machine: &mut Machine) -> Result<(), (i32, String)> {
        self.armed = false;
        self.processor_mask = 0;
        self.remaining = None;
        self.flush_stream();
        if machine.library().claims(caps::DEBUG_TRACE) {
            machine
                .debug_set_trace(0, 0)
                .map_err(|code| (code, machine.words(i64::from(code))))?;
        }
        Ok(())
    }

    /// Clears the ring buffer and core-side queued trace records while keeping armed state intact.
    pub fn clear(&mut self, machine: &mut Machine) -> Result<(), (i32, String)> {
        self.ring.clear();
        self.total_recorded = 0;
        self.disasm_cache.clear();
        if machine.library().claims(caps::DEBUG_TRACE) {
            let mask = if self.armed { self.processor_mask } else { 0 };
            machine
                .debug_set_trace(mask, self.cfg_flags | trace_cfg::CLEAR)
                .map_err(|code| (code, machine.words(i64::from(code))))?;
        }
        Ok(())
    }

    /// Opens or closes a streaming `.trace` text file fed incrementally as records drain.
    pub fn set_stream(&mut self, path: Option<&str>) -> Result<(), String> {
        self.flush_stream();
        self.stream_writer = None;
        self.streaming_path = None;
        let Some(path) = path.filter(|p| !p.trim().is_empty()) else { return Ok(()) };
        if let Some(parent) = std::path::Path::new(path).parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| format!("{path}: {e}"))?;
            }
        }
        let file = OpenOptions::new().create(true).write(true).truncate(true).open(path).map_err(|e| format!("{path}: {e}"))?;
        self.stream_writer = Some(BufWriter::new(file));
        self.streaming_path = Some(path.to_string());
        Ok(())
    }

    pub fn flush_stream(&mut self) {
        if let Some(writer) = &mut self.stream_writer {
            let _ = writer.flush();
        }
    }

    pub fn status(&self, supported: bool) -> TraceStatus {
        TraceStatus {
            supported,
            armed: self.is_armed(),
            processor_mask: self.processor_mask,
            capacity: self.capacity,
            buffered: self.ring.len(),
            total_recorded: self.total_recorded,
            streaming_path: self.streaming_path.clone(),
            condition: self.condition.clone(),
        }
    }

    /// Returns up to `count` rows ending `offset` rows before the newest entry, oldest first.
    pub fn tail(&self, count: usize, offset: usize, processor: Option<u32>) -> (usize, Vec<TraceEntry>) {
        let filtered: Vec<&TraceEntry> = self
            .ring
            .iter()
            .filter(|e| processor.is_none_or(|p| u32::from(e.processor) == p))
            .collect();
        let total = filtered.len();
        let end = total.saturating_sub(offset);
        let start = end.saturating_sub(count);
        (total, filtered[start..end].iter().map(|e| (*e).clone()).collect())
    }

    /// Exports the last `count` (or all) buffered trace rows as a `.trace` text file.
    pub fn export(&self, path: &str, count: Option<usize>) -> Result<usize, String> {
        if let Some(parent) = std::path::Path::new(path).parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| format!("{path}: {e}"))?;
            }
        }
        let mut writer = BufWriter::new(File::create(path).map_err(|e| format!("{path}: {e}"))?);
        let n = count.unwrap_or(self.ring.len()).min(self.ring.len());
        let skip = self.ring.len().saturating_sub(n);
        let mut written = 0usize;
        for row in self.ring.iter().skip(skip) {
            writeln!(writer, "{}", row.format_line()).map_err(|e| format!("{path}: {e}"))?;
            written += 1;
        }
        writer.flush().map_err(|e| format!("{path}: {e}"))?;
        Ok(written)
    }

    /// Re-pushes trace configuration to a machine when armed (e.g. after reset or table push).
    pub fn sync_to_machine(&self, machine: &mut Machine) {
        if self.armed && machine.library().claims(caps::DEBUG_TRACE) {
            let _ = machine.debug_set_trace(self.processor_mask, self.cfg_flags);
        }
    }

    /// Drains all waiting `TraceRecord`s from the core into the circular ring and optional stream file.
    pub fn drain(&mut self, machine: &mut Machine, info: &Info, labels: &LabelRegistry) -> usize {
        if !machine.library().claims(caps::DEBUG_TRACE) {
            return 0;
        }
        let mut drained_total = 0usize;
        loop {
            let waiting = machine.debug_trace_waiting().unwrap_or(0);
            if waiting == 0 {
                break;
            }
            let chunk = waiting.min(self.drain_scratch.len());
            let got = match machine.debug_trace(&mut self.drain_scratch[..chunk]) {
                Ok(n) if n > 0 => n,
                _ => break,
            };
            drained_total += got;
            let records: Vec<TraceRecord> = self.drain_scratch[..got].to_vec();
            for rec in records {
                self.ingest_record(Some(machine), info, labels, &rec);
                if let Some(rem) = self.remaining.as_mut() {
                    *rem = rem.saturating_sub(1);
                    if *rem == 0 {
                        let _ = self.disarm(machine);
                        return drained_total;
                    }
                }
            }
        }
        self.flush_stream();
        drained_total
    }

    /// Formats, filters, buffers, and optionally streams a single drained `TraceRecord`.
    pub fn ingest_record(&mut self, machine: Option<&mut Machine>, info: &Info, labels: &LabelRegistry, rec: &TraceRecord) {
        if let Some(cond) = self.condition.as_deref() {
            let mut ctx = RecordContext { rec, info, labels };
            match Evaluator::new(&mut ctx).evaluate(cond) {
                Ok(v) if v != 0 => {}
                _ => return,
            }
        }
        let entry = self.format_record(machine, info, labels, rec);
        if let Some(writer) = &mut self.stream_writer {
            let _ = writeln!(writer, "{}", entry.format_line());
        }
        if self.ring.len() >= self.capacity {
            self.ring.pop_front();
        }
        self.ring.push_back(entry);
        self.total_recorded += 1;
    }

    fn format_record(&mut self, machine: Option<&mut Machine>, info: &Info, labels: &LabelRegistry, rec: &TraceRecord) -> TraceEntry {
        let proc_info = info.processors.iter().find(|p| p.id == u32::from(rec.processor));
        let cpu_name = proc_info.map_or_else(|| format!("CPU{}", rec.processor), |p| p.name.clone());
        let pc_bits = proc_info.map_or(16, |p| p.pc_bits);
        let pc_text = format_pc(rec.pc, pc_bits);
        let insn_len = usize::from(rec.insn_len).min(rec.insn_bytes.len());
        let bytes_text = rec.insn_bytes[..insn_len].iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" ");
        let (mnemonic, operands) = self.decode_disasm(machine, info, rec);
        let label = labels.name_at(rec.pc as i32).map(str::to_string);
        let regs_text = format_regs(proc_info, rec);
        let mem_text = format_mem(info, rec, pc_bits);
        let seq = self.next_seq;
        self.next_seq += 1;
        TraceEntry {
            seq,
            cycle: rec.cycle,
            scanline: rec.scanline,
            dot: rec.dot,
            processor: rec.processor,
            cpu_name,
            pc: rec.pc,
            pc_text,
            bytes_text,
            mnemonic,
            operands,
            label,
            regs_text,
            mem_text,
            flags: rec.flags,
        }
    }

    fn decode_disasm(&mut self, machine: Option<&mut Machine>, info: &Info, rec: &TraceRecord) -> (String, String) {
        let key = (rec.processor, rec.pc, rec.insn_len, rec.insn_bytes, rec.disasm_flags);
        if let Some(hit) = self.disasm_cache.get(&key) {
            return hit.clone();
        }
        let Some(machine) = machine else { return (String::new(), String::new()) };
        let proc_info = info.processors.iter().find(|p| p.id == u32::from(rec.processor));
        let code_space = proc_info
            .and_then(|p| p.code_space)
            .or_else(|| info.spaces.first().map(|s| s.id));
        let Some(space_id) = code_space else { return (String::new(), String::new()) };
        let text = if rec.disasm_flags != 0 && machine.library().claims(caps::DEBUG_DISASSEMBLE_EX) {
            machine.disassemble_ex(u32::from(rec.processor), space_id, rec.pc as u32, 1, rec.disasm_flags).ok()
        } else if machine.library().claims(caps::DEBUG_DISASSEMBLE) {
            machine.disassemble(u32::from(rec.processor), space_id, rec.pc as u32, 1).ok()
        } else {
            None
        };
        let parsed = text
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .and_then(|v| v.as_array().and_then(|a| a.first().cloned()))
            .map(|r| {
                let m = r.get("mnemonic").and_then(serde_json::Value::as_str).unwrap_or("").to_string();
                let o = r.get("operands").and_then(serde_json::Value::as_str).unwrap_or("").to_string();
                (m, o)
            })
            .unwrap_or_default();
        if self.disasm_cache.len() > 8192 {
            self.disasm_cache.clear();
        }
        self.disasm_cache.insert(key, parsed.clone());
        parsed
    }
}

fn format_pc(pc: u64, pc_bits: i32) -> String {
    if pc_bits == 24 {
        format!("${:02X}:{:04X}", (pc >> 16) & 0xFF, pc & 0xFFFF)
    } else if pc_bits > 24 {
        format!("${pc:08X}")
    } else {
        format!("${:04X}", pc & 0xFFFF)
    }
}

fn format_regs(proc_info: Option<&crate::info::ProcessorInfo>, rec: &TraceRecord) -> String {
    let n = usize::from(rec.reg_count).min(8);
    if n == 0 {
        return String::new();
    }
    let mut parts = Vec::with_capacity(n);
    for i in 0..n {
        let idx = usize::from(rec.reg_indices[i]);
        let val = rec.regs[i];
        if let Some((name, bits)) = proc_info.and_then(|p| p.registers.get(idx)) {
            let digits = (*bits / 4).max(1) as usize;
            parts.push(format!("{name}:{val:0digits$X}"));
        } else {
            parts.push(format!("R{idx}:{val:X}"));
        }
    }
    parts.join(" ")
}

fn format_mem(info: &Info, rec: &TraceRecord, pc_bits: i32) -> String {
    let is_read = rec.flags & trace_rec::MEM_READ != 0;
    let is_write = rec.flags & trace_rec::MEM_WRITE != 0;
    if !is_read && !is_write {
        return String::new();
    }
    let addr = format_pc(rec.mem_addr, pc_bits);
    let val_digits = if rec.flags & trace_rec::MEM_64 != 0 {
        16
    } else if rec.flags & trace_rec::MEM_32 != 0 {
        8
    } else if rec.flags & trace_rec::MEM_16 != 0 {
        4
    } else {
        2
    };
    let space_prefix = if rec.mem_space != 0xFF {
        info.spaces.iter().find(|s| s.id == u32::from(rec.mem_space)).map(|s| format!("{}:", s.name)).unwrap_or_default()
    } else {
        String::new()
    };
    let op = if is_write { "=" } else { "->" };
    format!("[{space_prefix}{addr}] {op} ${:0val_digits$X}", rec.mem_value)
}

struct ValidationContext<'a> {
    info: &'a Info,
}

impl Context for ValidationContext<'_> {
    fn symbol(&mut self, name: &str) -> Option<i64> {
        if matches!(
            name.to_ascii_lowercase().as_str(),
            "pc" | "cycle" | "scanline" | "dot" | "processor" | "flags" | "mem_addr" | "mem_value" | "mem_space" | "insn_len"
        ) {
            return Some(0);
        }
        for p in &self.info.processors {
            if p.registers.iter().any(|(r, _)| r.eq_ignore_ascii_case(name)) {
                return Some(0);
            }
        }
        None
    }

    fn read_memory(&mut self, _space: Option<&str>, _address: i32, _width: i32) -> Option<i64> {
        Some(0)
    }

    fn symbol_names(&mut self) -> Vec<String> {
        let mut names = vec!["pc", "cycle", "scanline", "dot", "processor", "flags", "mem_addr", "mem_value"]
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>();
        for p in &self.info.processors {
            for (r, _) in &p.registers {
                names.push(r.clone());
            }
        }
        names
    }
}

struct RecordContext<'a> {
    rec: &'a TraceRecord,
    info: &'a Info,
    labels: &'a LabelRegistry,
}

impl Context for RecordContext<'_> {
    fn symbol(&mut self, name: &str) -> Option<i64> {
        match name.to_ascii_lowercase().as_str() {
            "pc" => return Some(self.rec.pc as i64),
            "cycle" => return Some(self.rec.cycle as i64),
            "scanline" => return Some(i64::from(self.rec.scanline)),
            "dot" => return Some(i64::from(self.rec.dot)),
            "processor" => return Some(i64::from(self.rec.processor)),
            "flags" => return Some(i64::from(self.rec.flags)),
            "mem_addr" => return Some(self.rec.mem_addr as i64),
            "mem_value" => return Some(self.rec.mem_value as i64),
            "mem_space" => return Some(i64::from(self.rec.mem_space)),
            "insn_len" => return Some(i64::from(self.rec.insn_len)),
            _ => {}
        }
        if let Some(p) = self.info.processors.iter().find(|p| p.id == u32::from(self.rec.processor)) {
            let n = usize::from(self.rec.reg_count).min(8);
            for i in 0..n {
                let idx = usize::from(self.rec.reg_indices[i]);
                if let Some((reg_name, _)) = p.registers.get(idx) {
                    if reg_name.eq_ignore_ascii_case(name) {
                        return Some(self.rec.regs[i] as i64);
                    }
                }
            }
        }
        self.labels.address_of(name).map(i64::from)
    }

    fn read_memory(&mut self, _space: Option<&str>, _address: i32, _width: i32) -> Option<i64> {
        None
    }

    fn symbol_names(&mut self) -> Vec<String> {
        ValidationContext { info: self.info }.symbol_names()
    }
}

/// Validates a filter expression independently (for unit tests).
pub fn parse_filter_test(info: &Info, condition: &str) -> Result<(), expr::Error> {
    let mut ctx = ValidationContext { info };
    Evaluator::new(&mut ctx).evaluate(condition).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::info::ProcessorInfo;

    fn test_info() -> Info {
        Info {
            system: "snes".into(),
            processors: vec![ProcessorInfo {
                id: 0,
                name: "65816".into(),
                pc_bits: 24,
                registers: vec![("A".into(), 16), ("X".into(), 16)],
                code_space: Some(0),
            }],
            ..Info::default()
        }
    }

    #[test]
    fn ring_buffer_filters_evicts_exports_and_streams() {
        let info = test_info();
        let mut labels = LabelRegistry::default();
        labels.add(0x008024, "Reset_Init", None);
        let mut logger = TraceLogger::new();
        logger.capacity = 2;
        logger.condition = Some("pc >= $8020 && A == $000F".into());

        let tmp = std::env::temp_dir().join(format!("emusen-trace-test-{}", std::process::id()));
        let stream_path = tmp.join("live.trace");
        let export_path = tmp.join("dump.trace");
        logger.set_stream(Some(stream_path.to_str().unwrap())).unwrap();

        for i in 0..4u64 {
            let mut rec = TraceRecord::default();
            rec.cycle = 100 + i;
            rec.scanline = 120;
            rec.dot = 40 + i as i32;
            rec.pc = 0x00801E + i * 2;
            rec.insn_len = 2;
            rec.insn_bytes[0] = 0xA9;
            rec.insn_bytes[1] = 0x0F;
            rec.reg_count = 1;
            rec.reg_indices[0] = 0;
            rec.regs[0] = 0x000F;
            rec.flags = trace_rec::MEM_WRITE;
            rec.mem_addr = 0x002100;
            rec.mem_value = 0x0F;
            rec.mem_space = 0xFF;
            logger.ingest_record(None, &info, &labels, &rec);
        }
        logger.flush_stream();

        let (total, rows) = logger.tail(10, 0, None);
        assert_eq!(total, 2, "ring capacity 2 keeps newest 2 matching records");
        assert_eq!(rows[0].pc, 0x008022);
        assert_eq!(rows[1].pc, 0x008024);
        assert_eq!(rows[1].pc_text, "$00:8024");
        assert_eq!(rows[1].label.as_deref(), Some("Reset_Init"));
        assert_eq!(rows[1].regs_text, "A:000F");
        assert_eq!(rows[1].mem_text, "[$00:2100] = $0F");

        let written = logger.export(export_path.to_str().unwrap(), None).unwrap();
        assert_eq!(written, 2);
        let exported = std::fs::read_to_string(&export_path).unwrap();
        assert!(exported.contains("$00:8024"));
        assert!(exported.contains("Reset_Init"));

        let streamed = std::fs::read_to_string(&stream_path).unwrap();
        assert_eq!(streamed.lines().count(), 3, "stream captures all 3 matching records before eviction");

        assert!(TraceLogger::validate_condition(&info, "pc == $8024 && A == 1").is_ok());
        assert!(TraceLogger::validate_condition(&info, "NO_SUCH_REG == 1").is_err());

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
