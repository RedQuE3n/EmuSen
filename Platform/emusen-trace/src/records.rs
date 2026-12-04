//! What the debugger records while a game runs: `counters`, `freeze`, `profile`, `cov`, `framelog`, `copflow`,
//! `cophist` and `dma`.

use crate::control::{has_call_stack, upper};
use crate::{required, scoped, session, Run};
use dianash_module::{Answer, Call};
use serde_json::{json, Value};
use emusen_session_service::abi::{self, status};
use emusen_session_service::scope;
use emusen_session_service::space::{all, find, read};
use emusen_session_service::words::{describe, hex, hex_digits, in_logs, parse_hex, parse_value_bits, split_common_flags};
use emusen_session_service::{object, quoted, Record, Refusal, Session};

/// An op's answer read as JSON.
fn record(bytes: Result<Vec<u8>, Refusal>) -> Result<Value, String> {
    let bytes = bytes?;
    serde_json::from_str::<Value>(&String::from_utf8_lossy(&bytes)).map_err(|e| e.to_string())
}

fn hint_and_try(word: &str, subcommands: &[&str]) -> String {
    format!("{} Try {}", emusen_suggest::hint(word, subcommands, 2), subcommands.join("/"))
}

pub fn counters(call: &Call, parts: &[String]) -> Run {
    let session = match required(call) {
        Ok(session) => session,
        Err(refused) => return Ok(refused),
    };
    if !session.can("counters")? {
        return Ok(Answer::fail("This core does not report access counters."));
    }
    if parts.len() < 2 {
        return Ok(Answer::ok("Usage: counters on|off|clear|top|cold|<addr> ..."));
    }
    let op = |op: u32, args: &str| record(session.counters_op(op, args));
    let header = |status: &Value| format!("{}{}:", status.text("space"), if status.flag("armed") { "" } else { " (counting stopped)" });
    match parts[1].to_lowercase().as_str() {
        "on" => {
            if parts.len() < 3 {
                return Ok(Answer::ok("Usage: counters on <space>"));
            }
            let space = find(&session, &parts[2])?;
            session.counters_op(abi::counters::ARM, &object(&[("space", quoted(&space.name)), ("size", space.size.to_string())]))?;
            Ok(Answer::ok(format!("Counting reads/writes/executes for {} ({} bytes).", space.name, space.size)))
        }
        "off" => {
            session.counters_op(abi::counters::DISARM, "{}")?;
            Ok(Answer::ok("Access counting stopped."))
        }
        "clear" => {
            session.counters_op(abi::counters::CLEAR, "{}")?;
            Ok(Answer::ok("Access counts cleared."))
        }
        "top" => {
            let status = op(abi::counters::STATUS, "{}")?;
            if !status.flag("armed") && status.int("size") == 0 {
                return Ok(Answer::ok("Not counting - run `counters on <space>` first."));
            }
            let sort = match parts.get(2).map(|s| s.to_lowercase()).as_deref() {
                None | Some("r" | "read" | "reads") => "reads",
                Some("w" | "write" | "writes") => "writes",
                Some("x" | "exec" | "executes") => "executes",
                Some("u" | "uninit" | "uninitialized") => "uninitialized",
                Some(_) => return Ok(Answer::fail(format!("Unknown sort '{}'. Try r/w/x/u.", parts[2]))),
            };
            let limit = if parts.len() > 3 { parse_hex(&parts[3])? } else { 20 };
            let rows = op(abi::counters::HOTTEST, &object(&[("sort", quoted(sort)), ("limit", limit.to_string())]))?;
            if rows.items().is_empty() {
                return Ok(Answer::ok("Nothing has been accessed yet."));
            }
            let lines: Vec<String> = rows
                .items()
                .iter()
                .map(|r| {
                    format!(
                        "  {}  r={} w={} x={} uninit={}",
                        describe(&session, r.address("address")),
                        format!("{:<10}", r.int("reads").to_string()),
                        format!("{:<10}", r.int("writes").to_string()),
                        format!("{:<10}", r.int("executes").to_string()),
                        r.int("uninitialized_reads")
                    )
                })
                .collect();
            Ok(Answer::ok(format!("{}\n{}", header(&status), lines.join("\n"))))
        }
        "cold" => {
            if parts.len() < 4 {
                return Ok(Answer::ok("Usage: counters cold <addr> <len>"));
            }
            let address = parse_hex(&parts[2])?;
            let length = parse_hex(&parts[3])?;
            let cold = op(abi::counters::UNTOUCHED, &object(&[("address", (address as u32).to_string()), ("length", length.to_string()), ("limit", "256".to_string())]))?;
            let space = op(abi::counters::STATUS, "{}")?.text("space");
            let end = address.wrapping_add(length).wrapping_sub(1);
            if cold.items().is_empty() {
                return Ok(Answer::ok(format!("Every byte in {space} 0x{address:X}-0x{end:X} was touched.")));
            }
            let rows: Vec<String> = cold.items().iter().filter_map(emusen_session_service::number).map(|a| format!("  0x{:X}", a as u32 as i32)).collect();
            Ok(Answer::ok(format!("{} untouched address(es) in {space} 0x{address:X}-0x{end:X}:\n{}", rows.len(), rows.join("\n"))))
        }
        _ => {
            let Ok(address) = parse_hex(&parts[1]) else {
                return Ok(Answer::ok(format!("Unknown 'counters' subcommand '{}'.{} or an address.", parts[1], hint_and_try(&parts[1], &["on", "off", "clear", "top", "cold"]))));
            };
            let length = if parts.len() > 2 { parse_hex(&parts[2])? } else { 1 };
            let totals = op(abi::counters::TOTALS, &object(&[("address", (address as u32).to_string()), ("length", length.to_string())]))?;
            let status = op(abi::counters::STATUS, "{}")?;
            Ok(Answer::ok(format!(
                "{}\n  {} 0x{address:X}-0x{:X}\n  reads {}, writes {}, executes {}\n  uninitialized reads {}, bytes touched {}/{length}",
                header(&status),
                status.text("space"),
                address.wrapping_add(length).wrapping_sub(1),
                totals.int("reads"),
                totals.int("writes"),
                totals.int("executes"),
                totals.int("uninitialized_reads"),
                totals.int("touched_bytes")
            )))
        }
    }
}

pub fn freeze(call: &Call, parts: &[String]) -> Run {
    let session = match required(call) {
        Ok(session) => session,
        Err(refused) => return Ok(refused),
    };
    if !session.can("freezes")? {
        return Ok(Answer::fail("This core does not support frozen addresses."));
    }
    if parts.len() < 2 {
        return Ok(Answer::ok("Usage: freeze add|list|remove|clear ..."));
    }
    match parts[1].to_lowercase().as_str() {
        "add" => {
            let (pos, flags) = split_common_flags(&parts[2..])?;
            if pos.len() < 2 {
                return Ok(Answer::ok("Usage: freeze add <space> <addr> [<value>] [-w 1|2|4] [--le|--be] [--dec|--float] [--json]"));
            }
            let space = find(&session, &pos[0])?;
            if !space.writable {
                return Ok(Answer::fail(format!("{} is not writable, so nothing can write to it to be undone.", space.name)));
            }
            let address = parse_hex(&pos[1])?;
            let width = flags.width.unwrap_or(if flags.float { 4 } else { 1 });
            if address < 0 || i64::from(address) + i64::from(width) > i64::from(space.size) {
                return Ok(Answer::fail(format!("0x{address:X} is outside {} (0x0-0x{:X}).", space.name, space.size.wrapping_sub(1))));
            }
            let big_endian = flags.endian.unwrap_or(space.byte_order).is_big();
            let decimal = flags.decimal.unwrap_or(flags.float);
            let value = if pos.len() >= 3 {
                if width == 1 && !flags.float && !decimal && flags.width.is_none() {
                    u64::from(parse_hex(&pos[2])? as u8)
                } else {
                    u64::from(parse_value_bits(&pos[2], width, decimal, flags.float)?)
                }
            } else {
                let raw = read(&session, &space, address, width)?;
                let mut acc = 0u64;
                for i in 0..width as usize {
                    let b = u64::from(raw.get(i).copied().unwrap_or(0));
                    acc = if big_endian { (acc << 8) | b } else { acc | (b << (8 * i)) };
                }
                acc
            };
            let id = session.freeze_add_wide(&space.name, address as u32, value, width as u32, big_endian)?;
            if flags.json {
                let digits = hex_digits(space.size);
                return Ok(Answer::ok(json!({
                    "id": id,
                    "space": space.name,
                    "address": address as u32,
                    "addr_hex": format!("{:0digits$X}", address as u32),
                    "value": value,
                    "width": width,
                    "big_endian": big_endian,
                }).to_string()));
            }
            if width == 1 && !flags.float && flags.width.is_none() {
                Ok(Answer::ok(format!("Frozen #{id}: {} 0x{address:X} = 0x{value:02X}.", space.name)))
            } else {
                let digits = (width as usize) * 2;
                let order = if big_endian { "BE" } else { "LE" };
                Ok(Answer::ok(format!("Frozen #{id}: {} 0x{address:X} = 0x{value:0digits$X} ({width}-byte {order}).", space.name)))
            }
        }
        "list" => {
            let (_, flags) = split_common_flags(&parts[2..])?;
            let all_freezes = session.freeze_list()?;
            if flags.json {
                let spaces = all(&session).unwrap_or_default();
                let freezes: Vec<Value> = all_freezes
                    .items()
                    .iter()
                    .map(|f| {
                        let space_name = f.text("space");
                        let size = spaces.iter().find(|s| s.name.eq_ignore_ascii_case(&space_name)).map_or(0x1_0000, |s| s.size);
                        let digits = hex_digits(size);
                        let addr = f.address("address") as u32;
                        let width = f.optional_int("width").unwrap_or(1);
                        json!({
                            "id": f.int("id"),
                            "space": space_name,
                            "address": addr,
                            "addr_hex": format!("{addr:0digits$X}"),
                            "value": f.int("value"),
                            "width": width,
                            "big_endian": f.flag("big_endian"),
                            "blocked": f.int("blocked"),
                        })
                    })
                    .collect();
                return Ok(Answer::ok(json!({"freezes": freezes}).to_string()));
            }
            if all_freezes.items().is_empty() {
                return Ok(Answer::ok("No frozen addresses."));
            }
            let rows: Vec<String> = all_freezes
                .items()
                .iter()
                .map(|f| {
                    let width = f.optional_int("width").unwrap_or(1).max(1) as usize;
                    let digits = width * 2;
                    let suffix = if width > 1 { format!(" ({width}-byte {})", if f.flag("big_endian") { "BE" } else { "LE" }) } else { String::new() };
                    format!("  #{}: {} 0x{:X} = 0x{:0digits$X}{suffix} ({} write(s) undone)", f.int("id"), f.text("space"), f.address("address"), f.int("value"), f.int("blocked"))
                })
                .collect();
            Ok(Answer::ok(rows.join("\n")))
        }
        "remove" => {
            let (pos, flags) = split_common_flags(&parts[2..])?;
            if pos.is_empty() {
                return Ok(Answer::ok("Usage: freeze remove <id>"));
            }
            let id = parse_hex(&pos[0])?;
            Ok(match session.freeze_remove(id as u32) {
                Ok(()) => {
                    if flags.json {
                        Answer::ok(json!({"removed": true, "id": id}).to_string())
                    } else {
                        Answer::ok(format!("Frozen address #{id} released."))
                    }
                }
                Err(refusal) if refusal.is(status::NO_SUCH_ID) => Answer::fail(format!("No frozen address #{id}.")),
                Err(refusal) => return Err(refusal.words),
            })
        }
        "clear" => {
            let (_, flags) = split_common_flags(&parts[2..])?;
            let count = session.freeze_list()?.items().len();
            session.freeze_clear()?;
            if flags.json {
                Ok(Answer::ok(json!({"cleared": count}).to_string()))
            } else {
                Ok(Answer::ok(format!("{count} frozen address(es) released.")))
            }
        }
        _ => Ok(Answer::ok(format!("Unknown 'freeze' subcommand '{}'.{}.", parts[1], hint_and_try(&parts[1], &["add", "list", "remove", "clear"])))),
    }
}

/// A `profile_op` status: whether it profiles, and how many instructions it charged.
fn profile_status(session: &Session, processor: u32) -> Result<Value, String> {
    record(session.profile_op(processor, abi::profile::STATUS, "{}"))
}

pub fn profile(call: &Call, parts: &[String]) -> Run {
    let session = match required(call) {
        Ok(session) => session,
        Err(refused) => return Ok(refused),
    };
    let cpus = scope::cpus(&session)?;
    let (cpu, at) = scoped(&cpus, parts, 1);
    if cpu.is_none() && parts.len() > 1 && scope::is_scope_word(&cpus, &parts[1]) {
        return Ok(Answer::fail("This cartridge has no coprocessor to profile."));
    }
    if !has_call_stack(&session, cpu)? {
        return Ok(Answer::fail(match cpu {
            Some(cpu) if !scope::is_main(&cpus, Some(cpu)) => format!("{} does not report a call stack, so it cannot be profiled - see `man cpus`.", cpu.name),
            _ => "This core does not report a call stack, so it cannot be profiled.".to_string(),
        }));
    }
    if parts.len() <= at {
        return Ok(Answer::ok("Usage: profile on|off|clear|top ..."));
    }
    let processor = scope::index(&session, cpu);
    match parts[at].to_lowercase().as_str() {
        "on" => {
            session.profile_op(processor, abi::profile::ARM, "{}")?;
            Ok(Answer::ok("Profiling instructions per routine."))
        }
        "off" => {
            session.profile_op(processor, abi::profile::DISARM, "{}")?;
            Ok(Answer::ok(format!("Profiling stopped after {} instruction(s).", profile_status(&session, processor)?.int("instructions"))))
        }
        "clear" => {
            session.profile_op(processor, abi::profile::CLEAR, "{}")?;
            Ok(Answer::ok("Profile cleared."))
        }
        "top" => {
            let limit = if parts.len() > at + 1 { parse_hex(&parts[at + 1])? } else { 20 };
            let rows = record(session.profile_op(processor, abi::profile::HOTTEST, &object(&[("limit", limit.to_string())])))?;
            let status = profile_status(&session, processor)?;
            let profiling = status.flag("profiling");
            if rows.items().is_empty() {
                return Ok(Answer::ok(if profiling { "Nothing profiled yet." } else { "Not profiling - run `profile on` first." }));
            }
            let lines: Vec<String> = rows
                .items()
                .iter()
                .map(|r| {
                    let address = r.address("address");
                    let place = if address == 0 { "(outside any recorded call)".to_string() } else { describe(&session, address) };
                    format!("  {:6.2}%  {} {} {place}", r.float("percent"), format!("{:<12}", r.int("instructions").to_string()), format!("{:<8}", r.int("calls").to_string()))
                })
                .collect();
            Ok(Answer::ok(format!(
                "{} instruction(s) profiled{}:\n{}",
                status.int("instructions"),
                if profiling { "" } else { ", profiling stopped" },
                lines.join("\n")
            )))
        }
        _ => Ok(Answer::ok(format!("Unknown 'profile' subcommand '{}'.{}.", parts[at], hint_and_try(&parts[at], &["on", "off", "clear", "top"])))),
    }
}

/// A call-frame kind's name as `CallFrameKind.ToString().ToLowerInvariant()` gives it.
fn frame_kind(kind: i64) -> &'static str {
    match kind {
        0 => "call",
        1 => "nmi",
        2 => "irq",
        3 => "brk",
        _ => "cop",
    }
}

pub fn cov(call: &Call, parts: &[String]) -> Run {
    let session = session(call)?;
    if parts.len() < 2 {
        return Ok(Answer::ok("Usage: cov [<cpu>] on|off|clear|mark|new|funcs|save|load|<addr> [<len>]"));
    }
    let cpus = scope::cpus(&session)?;
    let (cpu, mut at) = scoped(&cpus, parts, 1);
    if cpu.is_none() && scope::is_scope_word(&cpus, &parts[1]) {
        return Ok(Answer::ok("This cartridge has no coprocessor to record coverage for."));
    }
    if parts.len() <= at {
        return Ok(Answer::ok("Usage: cov <cpu> on|off|clear|<addr> [<len>]"));
    }
    let coprocessor = cpu.is_some() && !scope::is_main(&cpus, cpu);
    let has = match cpu {
        Some(cpu) => cpu.coverage,
        None => session.can("coverage")?,
    };
    if !has {
        return Ok(Answer::ok(if coprocessor {
            format!("{} records no execution coverage on this core.", cpu.unwrap().name)
        } else {
            format!("{} target records no execution coverage.", session.core_name()?)
        }));
    }
    let processor = scope::index(&session, cpu);
    let scope_name = if coprocessor { format!("{} coverage", upper(&cpu.unwrap().name)) } else { "Coverage".to_string() };
    let op = |op: u32, args: &str| session.coverage_op(processor, op, args.as_bytes());
    let status = || record(op(abi::coverage::STATUS, "{}"));
    let sub = parts[at].to_lowercase();
    match sub.as_str() {
        "on" => {
            op(abi::coverage::ARM, "{}")?;
            return Ok(Answer::ok(format!("{scope_name} recording on.")));
        }
        "off" => {
            op(abi::coverage::DISARM, "{}")?;
            return Ok(Answer::ok(format!("{scope_name} recording off, {} instructions recorded.", status()?.int("instructions"))));
        }
        "clear" => {
            op(abi::coverage::CLEAR, "{}")?;
            return Ok(Answer::ok(format!("{scope_name} cleared.")));
        }
        "mark" => {
            op(abi::coverage::MARK, "{}")?;
            return Ok(Answer::ok(format!(
                "{scope_name} marked at {} instructions - `cov new <addr>` now reports only what runs from here.",
                status()?.int("instructions")
            )));
        }
        "funcs" => {
            let limit = if parts.len() > at + 1 { parse_hex(&parts[at + 1])? } else { 32 };
            let funcs = record(op(abi::coverage::ENTRY_POINTS, &object(&[("limit", limit.to_string())])))?;
            let status = status()?;
            if funcs.items().is_empty() {
                return Ok(Answer::ok(if status.flag("armed") {
                    "No routines discovered yet - nothing has been called since recording started."
                } else {
                    "No routines discovered (recording is OFF - `cov on` first)."
                }));
            }
            let rows: Vec<String> = funcs
                .items()
                .iter()
                .map(|f| format!("  {}  {}  entered {}x", describe(&session, f.address("address")), format!("{:<4}", frame_kind(f.int("kind"))), f.int("entries")))
                .collect();
            return Ok(Answer::ok(format!("{} routine(s) discovered:\n{}", status.int("entry_points"), rows.join("\n"))));
        }
        "save" | "load" => {
            if parts.len() <= at + 1 {
                return Ok(Answer::ok(format!("Usage: cov {sub} <file>")));
            }
            let path = match in_logs(|p| call.resolve(p), &session.core_name()?, &parts[at + 1], "cov") {
                Ok(path) => path,
                Err(refused) => return Ok(Answer::fail(refused)),
            };
            if let Some(parent) = std::path::Path::new(&path).parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if sub == "save" {
                let map = op(abi::coverage::EXPORT, "{}")?;
                std::fs::write(&path, &map).map_err(|e| format!("{}: {e}", path))?;
                return Ok(Answer::ok(format!("{scope_name} map saved to {path} ({} routine(s)).", status()?.int("entry_points"))));
            }
            if !std::path::Path::new(&path).is_file() {
                return Ok(Answer::fail(format!("No coverage map at {path}.")));
            }
            let map = std::fs::read(&path).map_err(|e| format!("{}: {e}", path))?;
            return Ok(match session.coverage_op(processor, abi::coverage::IMPORT, &map) {
                Ok(_) => Answer::ok(format!("{scope_name} map merged from {path} ({} routine(s) known now).", status()?.int("entry_points"))),
                Err(refusal) if refusal.is(status::BAD_ARGUMENT) => Answer::fail(format!("{path} is not a coverage map this build can read.")),
                Err(refusal) => return Err(refusal.words),
            });
        }
        _ => {}
    }
    let new_only = sub == "new";
    if new_only {
        if !status()?.flag("has_mark") {
            return Ok(Answer::fail("Nothing marked yet - run `cov mark`, do the thing, then ask again."));
        }
        at += 1;
        if parts.len() <= at {
            return Ok(Answer::ok("Usage: cov new <addr> [<len>]"));
        }
    }
    let address = parse_hex(&parts[at])?;
    let length = if parts.len() > at + 1 { parse_hex(&parts[at + 1])? } else { 16 };
    if length <= 0 {
        return Ok(Answer::ok("Length must be positive."));
    }
    let range = object(&[("address", (address as u32).to_string()), ("length", length.to_string()), ("limit", "32".to_string())]);
    let query = record(op(abi::coverage::QUERY, &range))?;
    let hits = if new_only { query.int("new_since_mark") } else { query.int("executed") };
    let what = if new_only { "bytes executed since the mark" } else { "bytes executed" };
    let armed = status()?.flag("armed");
    let mut lines = vec![format!(
        "{scope_name} ${}-${}: {hits}/{length} {what}{}",
        hex(address, 6),
        hex(address.wrapping_add(length).wrapping_sub(1), 6),
        if armed { "" } else { " (recording is OFF)" }
    )];
    if hits == 0 {
        lines.push(if new_only { "  Nothing new here since the mark." } else { "  Never reached." }.to_string());
    } else {
        let executed: Vec<i64> = if new_only {
            record(op(abi::coverage::NEW_SINCE_MARK, &range))?.items().iter().filter_map(emusen_session_service::number).collect()
        } else {
            query.list("addresses").iter().filter_map(emusen_session_service::number).collect()
        };
        let shown: Vec<String> = executed.iter().map(|&a| format!("${}", hex(a as u32 as i32, 6))).collect();
        lines.push(format!("  {}{}", shown.join(" "), if hits > executed.len() as i64 { " ..." } else { "" }));
    }
    Ok(Answer::ok(lines.join("\n")))
}

pub fn framelog(call: &Call, parts: &[String]) -> Run {
    let session = session(call)?;
    if parts.len() < 2 {
        return Ok(Answer::ok("Usage: framelog add|list|show|clear|remove ..."));
    }
    let sub = parts[1].to_lowercase();
    match sub.as_str() {
        "add" => {
            if parts.len() < 4 {
                return Ok(Answer::ok("Usage: framelog add <space> <addr> [<width>]"));
            }
            find(&session, &parts[2])?;
            let addr = parse_hex(&parts[3])?;
            let width = if parts.len() >= 5 { parse_hex(&parts[4])? } else { 1 };
            if !matches!(width, 1 | 2 | 4) {
                return Ok(Answer::ok("width must be 1, 2, or 4"));
            }
            let id = session.framelog_add(&parts[2], addr as u32, width as u32)?;
            Ok(Answer::ok(format!("Frame log #{id} added: {} 0x{addr:X} (width {width})", parts[2])))
        }
        "list" => {
            let list = session.framelog_list()?;
            if list.items().is_empty() {
                return Ok(Answer::ok("No active frame logs."));
            }
            let rows: Vec<String> = list.items().iter().map(|e| format!("  #{}: {} 0x{:X} (width {})", e.int("id"), e.text("space"), e.address("address"), e.int("width"))).collect();
            Ok(Answer::ok(rows.join("\n")))
        }
        "show" => {
            if parts.len() < 3 {
                return Ok(Answer::ok("Usage: framelog show <id> [<count>]"));
            }
            let id = parse_hex(&parts[2])?;
            let count = if parts.len() >= 4 { parse_hex(&parts[3])? } else { 20 };
            let samples = match session.framelog_samples(id as u32, count.max(0) as u32) {
                Ok(samples) => samples.items().to_vec(),
                Err(refusal) if refusal.is(status::NO_SUCH_ID) => Vec::new(),
                Err(refusal) => return Err(refusal.words),
            };
            if samples.is_empty() {
                return Ok(Answer::ok(format!("No samples recorded for frame log #{id} (or it doesn't exist).")));
            }
            let rows: Vec<String> = samples.iter().map(|s| format!("  frame {}: 0x{:X}", s.int("frame"), s.int("value"))).collect();
            Ok(Answer::ok(rows.join("\n")))
        }
        "clear" => {
            if parts.len() < 3 {
                return Ok(Answer::ok("Usage: framelog clear <id>"));
            }
            match session.framelog_clear(parse_hex(&parts[2])? as u32) {
                Ok(()) => {}
                Err(refusal) if refusal.is(status::NO_SUCH_ID) => {}
                Err(refusal) => return Err(refusal.words),
            }
            Ok(Answer::ok(format!("Cleared samples for frame log #{}.", parts[2])))
        }
        "remove" => {
            if parts.len() < 3 {
                return Ok(Answer::ok("Usage: framelog remove <id>"));
            }
            Ok(Answer::ok(match session.framelog_remove(parse_hex(&parts[2])? as u32) {
                Ok(()) => format!("Frame log #{} removed.", parts[2]),
                Err(refusal) if refusal.is(status::NO_SUCH_ID) => format!("No frame log #{} found.", parts[2]),
                Err(refusal) => return Err(refusal.words),
            }))
        }
        _ => {
            let subcommands = ["add", "list", "show", "clear", "remove"];
            Ok(Answer::ok(format!("Unknown 'framelog' subcommand '{sub}'.{}.", hint_and_try(&sub, &subcommands))))
        }
    }
}

fn flow_nothing(status: &Value) -> Answer {
    Answer::ok(if status.flag("armed") {
        "Nothing logged yet - the cartridge has not touched its coprocessor registers since `copflow on`."
    } else {
        "Coprocessor register flow logging is off. Turn it on with `copflow on`."
    })
}

pub fn copflow(call: &Call, parts: &[String]) -> Run {
    let session = session(call)?;
    if parts.len() < 2 {
        return Ok(Answer::ok("Usage: copflow on|off|clear|tail|stats|poll"));
    }
    if !session.can("register_flow")? {
        return Ok(Answer::ok(format!("{} exposes no coprocessor register window to watch.", session.core_name()?)));
    }
    let op = |op: u32, args: &str| record(session.register_flow_op(op, args));
    match parts[1].to_lowercase().as_str() {
        "on" => {
            let size = if parts.len() > 2 { parse_hex(&parts[2])? } else { 0x1000 };
            let window = op(abi::flow::STATUS, "{}")?.text("window");
            let window = if window.is_empty() { "CoprocessorRegisters".to_string() } else { window };
            session.register_flow_op(abi::flow::ARM, &object(&[("window", quoted(&window)), ("size", size.to_string())]))?;
            Ok(Answer::ok(format!("Coprocessor register flow logging on ({size} registers, {} retained).", op(abi::flow::STATUS, "{}")?.int("capacity"))))
        }
        "off" => {
            session.register_flow_op(abi::flow::DISARM, "{}")?;
            Ok(Answer::ok("Coprocessor register flow logging off."))
        }
        "clear" => {
            session.register_flow_op(abi::flow::CLEAR, "{}")?;
            Ok(Answer::ok("Coprocessor register flow log cleared."))
        }
        "tail" => {
            let count = if parts.len() > 2 { parse_hex(&parts[2])? } else { 20 };
            let entries = op(abi::flow::TAIL, &object(&[("count", count.max(1).to_string())]))?;
            let status = op(abi::flow::STATUS, "{}")?;
            if entries.items().is_empty() {
                return Ok(flow_nothing(&status));
            }
            let mut out = format!("Last {} of {} access(es):\n       seq  frame  dir  register  value  by\n", entries.items().len(), status.int("accesses"));
            for e in entries.items() {
                out += &format!(
                    "  {}  {}  {}  ${:04X}     0x{:02X}   {}\n",
                    format!("{:>8}", e.int("sequence").to_string()),
                    format!("{:>5}", e.int("frame").to_string()),
                    format!("{:>3}", if e.flag("write") { "W " } else { " R" }),
                    e.int("register") as i32,
                    e.int("value"),
                    e.text("actor")
                );
            }
            Ok(Answer::ok(out.trim_end()))
        }
        "stats" => {
            let stats = op(abi::flow::STATS, "{}")?;
            let status = op(abi::flow::STATUS, "{}")?;
            if stats.items().is_empty() {
                return Ok(flow_nothing(&status));
            }
            let mut out = format!("{} register(s) touched, {} access(es) total:\n  register    reads   writes  distinct  last\n", stats.items().len(), status.int("accesses"));
            for s in stats.items() {
                out += &format!(
                    "  ${:04X}  {}  {}  {}  0x{:02X}\n",
                    s.int("register") as i32,
                    format!("{:>9}", s.int("reads").to_string()),
                    format!("{:>7}", s.int("writes").to_string()),
                    format!("{:>8}", s.int("distinct_values").to_string()),
                    s.int("last_value")
                );
            }
            Ok(Answer::ok(out.trim_end()))
        }
        "poll" => {
            let status = op(abi::flow::STATUS, "{}")?;
            if status.int("accesses") == 0 {
                return Ok(flow_nothing(&status));
            }
            let longest = status.field("longest_poll").cloned().unwrap_or(Value::Null);
            let current = status.field("current_poll").cloned().unwrap_or(Value::Null);
            let mut out = String::new();
            if longest.int("register") < 0 {
                out += "No unchanging read run recorded - every read saw a value change or was followed by a write.\n";
            } else {
                out += &format!(
                    "Longest unchanging read run: ${:04X} read {} time(s) in a row, always 0x{:02X}.\n",
                    longest.int("register") as i32,
                    longest.int("run"),
                    longest.int("value")
                );
            }
            if current.int("register") >= 0 && current.int("run") > 1 {
                out += &format!("Right now: ${:04X} has read the same value {} time(s) with no intervening write.\n", current.int("register") as i32, current.int("run"));
            }
            out += "A long run means the CPU is spinning on a status bit the chip never changed.";
            Ok(Answer::ok(out))
        }
        _ => Ok(Answer::ok(format!("Unknown copflow subcommand '{}'. Try on|off|clear|tail|stats|poll.", parts[1]))),
    }
}

pub fn cophist(call: &Call, parts: &[String]) -> Run {
    let session = session(call)?;
    session.info()?;
    if !session.can("coprocessor_history")? {
        return Ok(Answer::ok("This core does not keep coprocessor register history."));
    }
    let history = session.coprocessor_history(i32::MAX as u32)?;
    let frames = history.list("frames");
    if frames.last().is_none_or(|f| f.items().is_empty()) {
        return Ok(Answer::ok("No coprocessor present on this cartridge."));
    }
    let wanted = parts.get(1).filter(|p| p.trim().parse::<i32>().is_err());
    let count = parts.iter().skip(1).find_map(|p| p.trim().parse::<i32>().ok()).map_or(16, |c| c.max(1));
    let shown = &frames[frames.len().saturating_sub(count as usize)..];
    let first_index = history.int("refreshes") - shown.len() as i64 + 1;
    let mut out = format!(
        "Coprocessor history: {} of {} retained (capacity {}),\nunchanged for {} refresh(es).\n",
        shown.len(),
        frames.len(),
        history.int("capacity"),
        history.int("unchanged_for")
    );
    let last = shown[shown.len() - 1].items();
    let names: Vec<String> = last.iter().map(|r| r.text("name")).filter(|n| wanted.is_none_or(|w| n.eq_ignore_ascii_case(&w))).collect();
    if names.is_empty() {
        return Ok(Answer::ok(format!("No coprocessor register named '{}'.", wanted.map(String::as_str).unwrap_or(""))));
    }
    out += &format!("  refresh  {}\n", names.iter().map(|n| format!("{:>6}", n)).collect::<Vec<_>>().join("  "));
    for (i, frame) in shown.iter().enumerate() {
        let cells: Vec<String> = names
            .iter()
            .map(|n| match frame.items().iter().find(|r| r.text("name") == *n) {
                Some(r) => {
                    let digits = (r.int("bits") / 4).max(1) as usize;
                    let value = r.field("value").and_then(|v| v.as_u64()).unwrap_or(0);
                    format!("{:>6}", format!("{value:0digits$X}"))
                }
                None => format!("{:>6}", ""),
            })
            .collect();
        out += &format!("  {}  {}\n", format!("{:>7}", (first_index + i as i64).to_string()), cells.join("  "));
    }
    Ok(Answer::ok(out.trim_end()))
}

/// The core's own name for a B-bus register, or its number.
fn destination(name: Option<String>, register: i64) -> String {
    name.unwrap_or_else(|| format!("reg 0x{:02X}", register as u8))
}

fn dma_nothing(status: &Value) -> Answer {
    Answer::ok(if status.flag("armed") {
        "Nothing logged yet - no transfer has run since `dma log on`."
    } else {
        "DMA transfer logging is off. Turn it on with `dma log on`."
    })
}

pub fn dma(call: &Call, parts: &[String]) -> Run {
    let session = session(call)?;
    session.info()?;
    if parts.len() < 2 {
        let channels = session.dma_channels()?;
        if channels.items().is_empty() {
            return Ok(Answer::fail(format!("{} publishes no DMA channels.", session.core_name()?)));
        }
        let mut out = String::from("  ch  hdma  dir   mode  destination       source     length  hdma table\n");
        for c in channels.items() {
            let control = c.int("control");
            let hdma = if c.flag("hdma") { if c.flag("hdma_active") { "on " } else { "arm" } } else { "-  " };
            let table = if c.flag("hdma") {
                format!("${} line {:02X}", hex(c.int("table") as i32, 6), c.int("line_counter") as u8)
                    + &if control & 0x40 != 0 { format!(" -> ${}", hex(c.int("indirect") as i32, 6)) } else { String::new() }
            } else {
                "-".to_string()
            };
            out += &format!(
                "  {}   {hdma}   {}  {}  {}  ${}  {}  {table}\n",
                c.int("index"),
                if control & 0x80 != 0 { "B->A" } else { "A->B" },
                format!("{:>4}", (control & 0x07).to_string()),
                format!("{:<16}", destination(c.optional_text("destination_name"), c.int("destination"))),
                hex(c.address("source"), 6),
                format!("{:>7}", c.int("size").to_string())
            );
        }
        out += "  (mode is the B-bus write pattern; dir B->A reads the register instead)";
        return Ok(Answer::ok(out));
    }
    match parts[1].to_lowercase().as_str() {
        "log" => {
            if !session.can("dma_log")? {
                return Ok(Answer::fail(format!("{} records no DMA history.", session.core_name()?)));
            }
            let op = |op: u32, args: &str| record(session.dma_log_op(op, args));
            let arg = parts.get(2).map(|a| a.to_lowercase()).unwrap_or_default();
            match arg.as_str() {
                "on" => {
                    let capacity = if parts.len() > 3 { parse_hex(&parts[3])? } else { 4096 };
                    session.dma_log_op(abi::dma_log::ARM, &object(&[("capacity", capacity.to_string())]))?;
                    return Ok(Answer::ok(format!("DMA transfer logging on ({} retained).", op(abi::dma_log::STATUS, "{}")?.int("capacity"))));
                }
                "off" => {
                    session.dma_log_op(abi::dma_log::DISARM, "{}")?;
                    return Ok(Answer::ok("DMA transfer logging off."));
                }
                "clear" => {
                    session.dma_log_op(abi::dma_log::CLEAR, "{}")?;
                    return Ok(Answer::ok("DMA transfer log cleared."));
                }
                _ => {}
            }
            let count = if arg.is_empty() { 20 } else { parse_hex(&arg)? };
            let entries = op(abi::dma_log::TAIL, &object(&[("count", count.max(1).to_string())]))?;
            let status = op(abi::dma_log::STATUS, "{}")?;
            if entries.items().is_empty() {
                return Ok(dma_nothing(&status));
            }
            let mut out = format!("Last {} of {} transfer(s):\n       seq  frame  line  ch  kind  destination       source     bytes\n", entries.items().len(), status.int("transfers"));
            for e in entries.items() {
                out += &format!(
                    "  {}  {}  {}  {}   {}  {}  ${}  {}\n",
                    format!("{:>8}", e.int("sequence").to_string()),
                    format!("{:>5}", e.int("frame").to_string()),
                    format!("{:>4}", e.int("scanline").to_string()),
                    e.int("channel"),
                    if e.text("kind") == "hdma" { "hdma" } else { "gen " },
                    format!("{:<16}", destination(e.optional_text("destination_name"), e.int("destination"))),
                    hex(e.address("source"), 6),
                    format!("{:>6}", e.int("length").to_string())
                );
            }
            Ok(Answer::ok(out.trim_end()))
        }
        "stats" => {
            if !session.can("dma_log")? {
                return Ok(Answer::fail(format!("{} records no DMA history.", session.core_name()?)));
            }
            let op = |op: u32| record(session.dma_log_op(op, "{}"));
            let channels = op(abi::dma_log::CHANNELS)?;
            let status = op(abi::dma_log::STATUS)?;
            if channels.items().is_empty() {
                return Ok(dma_nothing(&status));
            }
            let frames = status.int("last_frame") - status.int("first_frame") + 1;
            let bytes = status.int("bytes");
            let mut out = format!(
                "{} transfer(s), {bytes} byte(s) over {frames} frame(s){}\n",
                status.int("transfers"),
                if frames > 0 { format!(" - {} bytes/frame.", bytes / frames) } else { ".".to_string() }
            );
            out += "  ch   general    bytes       hdma    bytes\n";
            for c in channels.items() {
                out += &format!(
                    "  {}  {}  {}  {}  {}\n",
                    c.int("channel"),
                    format!("{:>8}", c.int("general_transfers").to_string()),
                    format!("{:>7}", c.int("general_bytes").to_string()),
                    format!("{:>9}", c.int("hdma_transfers").to_string()),
                    format!("{:>7}", c.int("hdma_bytes").to_string())
                );
            }
            out += "  destination       transfers    bytes  channels\n";
            for d in op(abi::dma_log::DESTINATIONS)?.items() {
                let mask = d.int("channel_mask");
                let list: Vec<String> = (0..16).filter(|i| mask & (1 << i) != 0).map(|i| i.to_string()).collect();
                out += &format!(
                    "  {}  {}  {}  {}\n",
                    format!("{:<16}", destination(d.optional_text("destination_name"), d.int("destination"))),
                    format!("{:>9}", d.int("transfers").to_string()),
                    format!("{:>7}", d.int("bytes").to_string()),
                    if list.is_empty() { "-".to_string() } else { list.join(",") }
                );
            }
            Ok(Answer::ok(out.trim_end()))
        }
        _ => Ok(Answer::ok(format!("Unknown dma subcommand '{}'. Try log|stats, or `dma` alone for the channel table.", parts[1]))),
    }
}

fn parse_event_categories(spec: &str) -> Result<u32, String> {
    let trimmed = spec.trim();
    if trimmed.eq_ignore_ascii_case("all") {
        return Ok(0xFFF);
    }
    if let Ok(mask) = parse_hex(trimmed) {
        return Ok(mask as u32);
    }
    let mut mask = 0u32;
    for part in trimmed.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let bit = match part.to_ascii_lowercase().as_str() {
            "ppu" | "ppu_write" => 1,
            "ppu_read" => 2,
            "vram" | "vram_write" => 4,
            "pal" | "palette" | "palette_write" => 8,
            "oam" | "oam_write" => 16,
            "dma" => 32,
            "irq" => 64,
            "nmi" => 128,
            "apu" => 256,
            "mapper" => 512,
            "gpu" | "gpu_cmd" => 1024,
            "cop" | "coprocessor" => 2048,
            other => return Err(format!("unknown event category '{other}'")),
        };
        mask |= bit;
    }
    Ok(mask)
}

pub fn events(call: &Call, parts: &[String]) -> Run {
    let session = match required(call) {
        Ok(session) => session,
        Err(refused) => return Ok(refused),
    };
    if parts.len() < 2 {
        return Ok(Answer::ok(crate::usage("events")));
    }
    match parts[1].to_ascii_lowercase().as_str() {
        "on" => {
            let mask = if let Some(spec) = parts.get(2) { parse_event_categories(spec)? } else { 0xFFF };
            session.hw_events_op(abi::hw_events::ARM, &json!({"categories": mask}).to_string())?;
            Ok(Answer::ok(format!("Hardware events armed (mask 0x{mask:03X}).")))
        }
        "off" => {
            session.hw_events_op(abi::hw_events::DISARM, "{}")?;
            Ok(Answer::ok("Hardware events disabled."))
        }
        "status" => {
            let json_out = parts.iter().any(|p| p == "--json");
            let doc = record(session.hw_events_op(abi::hw_events::STATUS, "{}"))?;
            if json_out {
                return Ok(Answer::ok(doc.to_string()));
            }
            let r = doc.field("raster");
            let sl = r.map_or(-1, |x| x.int("scanline"));
            let dot = r.map_or(-1, |x| x.int("dot"));
            let total_sl = r.map_or(0, |x| x.int("total_scanlines"));
            let total_dot = r.map_or(0, |x| x.int("dots_per_scanline"));
            Ok(Answer::ok(format!(
                "Events: supported={} armed={} categories=0x{:03X} stop=({},{}) raster=({sl}/{total_sl}, {dot}/{total_dot})",
                doc.flag("supported"),
                doc.flag("armed"),
                doc.int("categories"),
                doc.int("stop_scanline"),
                doc.int("stop_dot")
            )))
        }
        "list" => {
            let mut limit = 40i64;
            let mut which = 0u32;
            let mut json_out = false;
            for p in &parts[2..] {
                match p.as_str() {
                    "--json" => json_out = true,
                    "--current" => which = 1,
                    other => {
                        if let Ok(n) = other.parse::<i64>() {
                            limit = n;
                        }
                    }
                }
            }
            let args = json!({"which": which, "limit": limit}).to_string();
            let doc = record(session.hw_events_op(abi::hw_events::SNAPSHOT, &args))?;
            if json_out {
                return Ok(Answer::ok(doc.to_string()));
            }
            let list = doc.list("events");
            if list.is_empty() {
                return Ok(Answer::ok("No hardware events captured."));
            }
            let mut lines = Vec::with_capacity(list.len());
            for ev in list {
                lines.push(format!(
                    "  SL:{:03} D:{:03} {:<14} addr=0x{:04X} val=0x{:04X} PC=0x{:06X}",
                    ev.int("scanline"),
                    ev.int("dot"),
                    ev.text("category_name"),
                    ev.int("address"),
                    ev.int("value"),
                    ev.int("pc")
                ));
            }
            Ok(Answer::ok(lines.join("\n")))
        }
        other => Ok(Answer::ok(format!("Unknown 'events' subcommand '{other}'.{} Try on/off/status/list.", emusen_suggest::hint(other, &["on", "off", "status", "list"], 2)))),
    }
}

pub fn cdl(call: &Call, parts: &[String]) -> Run {
    let session = match required(call) {
        Ok(session) => session,
        Err(refused) => return Ok(refused),
    };
    if parts.len() < 2 {
        return Ok(Answer::ok(crate::usage("cdl")));
    }
    match parts[1].to_ascii_lowercase().as_str() {
        "on" => {
            if parts.len() < 3 {
                return Ok(Answer::ok("Usage: cdl on <space>"));
            }
            let sp = find(&session, &parts[2])?;
            session.cdl_op(abi::cdl::ARM, &json!({"space": sp.name}).to_string())?;
            Ok(Answer::ok(format!("CDL armed on {}.", sp.name)))
        }
        "off" => {
            if parts.len() < 3 {
                return Ok(Answer::ok("Usage: cdl off <space>"));
            }
            let sp = find(&session, &parts[2])?;
            session.cdl_op(abi::cdl::DISARM, &json!({"space": sp.name}).to_string())?;
            Ok(Answer::ok(format!("CDL disarmed on {}.", sp.name)))
        }
        "clear" => {
            if parts.len() < 3 {
                return Ok(Answer::ok("Usage: cdl clear <space>"));
            }
            let sp = find(&session, &parts[2])?;
            session.cdl_op(abi::cdl::CLEAR, &json!({"space": sp.name}).to_string())?;
            Ok(Answer::ok(format!("CDL cleared on {}.", sp.name)))
        }
        "status" => {
            let json_out = parts.iter().any(|p| p == "--json");
            let space_filter = parts.get(2).filter(|p| !p.starts_with("--")).map(|s| s.as_str());
            let args = json!({"space": space_filter}).to_string();
            let doc = record(session.cdl_op(abi::cdl::STATUS, &args))?;
            if json_out {
                return Ok(Answer::ok(doc.to_string()));
            }
            if !doc.flag("supported") {
                return Ok(Answer::ok("CDL is not supported by this core."));
            }
            let spaces = doc.list("spaces");
            if spaces.is_empty() {
                return Ok(Answer::ok("CDL supported; no spaces armed or recorded yet."));
            }
            let mut lines = Vec::with_capacity(spaces.len());
            for s in spaces {
                let size = s.int("size").max(1) as f64;
                let reached = (s.int("size") - s.int("unreached_bytes")) as f64;
                lines.push(format!(
                    "  {:<8} {:<7} size={} code={} data={} drawn={} pcm={} subs={} jumps={} ({:.1}% classified)",
                    s.text("space"),
                    if s.flag("armed") { "armed" } else { "idle" },
                    s.int("size"),
                    s.int("code_bytes"),
                    s.int("data_bytes"),
                    s.int("drawn_bytes"),
                    s.int("pcm_bytes"),
                    s.int("sub_entries"),
                    s.int("jump_targets"),
                    reached * 100.0 / size
                ));
            }
            Ok(Answer::ok(lines.join("\n")))
        }
        "save" => {
            if parts.len() < 4 {
                return Ok(Answer::ok("Usage: cdl save <space> <path>"));
            }
            let sp = find(&session, &parts[2])?;
            let Ok(path) = call.resolve(&parts[3]) else { return Ok(Answer::fail(format!("Path outside this sandbox: {}", parts[3]))) };
            let doc = record(session.cdl_op(abi::cdl::EXPORT, &json!({"space": sp.name, "path": path}).to_string()))?;
            Ok(Answer::ok(format!("Saved {} CDL byte(s) of {} to {}.", doc.int("bytes"), sp.name, parts[3])))
        }
        "load" => {
            if parts.len() < 4 {
                return Ok(Answer::ok("Usage: cdl load <space> <path> [--merge]"));
            }
            let sp = find(&session, &parts[2])?;
            let merge = parts.iter().any(|p| p == "--merge");
            let Ok(path) = call.resolve(&parts[3]) else { return Ok(Answer::fail(format!("Path outside this sandbox: {}", parts[3]))) };
            session.cdl_op(abi::cdl::IMPORT, &json!({"space": sp.name, "path": path, "merge": merge}).to_string())?;
            Ok(Answer::ok(format!("Loaded CDL for {} from {}{}.", sp.name, parts[3], if merge { " (merged)" } else { "" })))
        }
        other => Ok(Answer::ok(format!("Unknown 'cdl' subcommand '{other}'.{} Try on/off/clear/status/save/load.", emusen_suggest::hint(other, &["on", "off", "clear", "status", "save", "load"], 2)))),
    }
}

#[cfg(test)]
mod tests {
    use emusen_dianash::shell::{Config, Shell, Submitted};
    use emusen_session_service::abi::{self, emusen_session_v1};
    use serde_json::Value;
    use std::cell::RefCell;
    use std::ffi::c_void;

    struct FakeTrace {
        ram: Vec<u8>,
        freezes: RefCell<Vec<(i32, String, u32, u64, u32, bool)>>,
        watches: RefCell<Vec<(i32, String, u32, u32, u32)>>,
    }

    unsafe extern "C" fn fake_info(_c: *mut c_void, _s: u32, o: *mut u8, l: usize) -> i64 {
        unsafe { abi::copy_answer(br#"{"id":1,"engine":"Fake","system":"n64","byte_order":"big","capabilities":["freezes","watches"]}"#, o, l) }
    }

    unsafe extern "C" fn fake_spaces(c: *mut c_void, _s: u32, o: *mut u8, l: usize) -> i64 {
        let f = unsafe { &*(c as *const FakeTrace) };
        let doc = format!(r#"[{{"name":"RDRAM","size":{},"writable":true,"side_effects":false,"byte_order":"big"}}]"#, f.ram.len());
        unsafe { abi::copy_answer(doc.as_bytes(), o, l) }
    }

    unsafe extern "C" fn fake_space_read(c: *mut c_void, _s: u32, _sp: *const u8, _sl: usize, addr: u32, o: *mut u8, l: usize) -> i64 {
        let f = unsafe { &*(c as *const FakeTrace) };
        let start = (addr as usize).min(f.ram.len());
        let n = l.min(f.ram.len() - start);
        if !o.is_null() && n > 0 {
            unsafe { std::slice::from_raw_parts_mut(o, n) }.copy_from_slice(&f.ram[start..start + n]);
        }
        l as i64
    }

    unsafe extern "C" fn fake_freeze_add_wide(c: *mut c_void, _s: u32, sp: *const u8, sl: usize, addr: u32, val: u64, w: u32, be: u32) -> i64 {
        let f = unsafe { &*(c as *const FakeTrace) };
        let space = unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(sp, sl)) }.to_string();
        let mut list = f.freezes.borrow_mut();
        let id = (list.len() + 1) as i32;
        list.push((id, space, addr, val, w, be != 0));
        i64::from(id)
    }

    unsafe extern "C" fn fake_freeze_list(c: *mut c_void, _s: u32, o: *mut u8, l: usize) -> i64 {
        let f = unsafe { &*(c as *const FakeTrace) };
        let arr: Vec<Value> = f
            .freezes
            .borrow()
            .iter()
            .map(|(id, sp, addr, val, w, be)| serde_json::json!({"id": id, "space": sp, "address": addr, "value": val, "width": w, "big_endian": be, "blocked": 3}))
            .collect();
        let doc = Value::Array(arr).to_string();
        unsafe { abi::copy_answer(doc.as_bytes(), o, l) }
    }

    unsafe extern "C" fn fake_watch_add(c: *mut c_void, _s: u32, sp: *const u8, sl: usize, addr: u32, len: u32, kind: u32) -> i64 {
        let f = unsafe { &*(c as *const FakeTrace) };
        let space = unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(sp, sl)) }.to_string();
        let mut list = f.watches.borrow_mut();
        let id = (list.len() + 1) as i32;
        list.push((id, space, addr, len, kind));
        i64::from(id)
    }

    unsafe extern "C" fn fake_watch_list(c: *mut c_void, _s: u32, o: *mut u8, l: usize) -> i64 {
        let f = unsafe { &*(c as *const FakeTrace) };
        let arr: Vec<Value> = f
            .watches
            .borrow()
            .iter()
            .map(|(id, sp, addr, len, kind)| serde_json::json!({"id": id, "space": sp, "address": addr, "length": len, "kind": kind}))
            .collect();
        let doc = Value::Array(arr).to_string();
        unsafe { abi::copy_answer(doc.as_bytes(), o, l) }
    }

    unsafe extern "C" fn fake_watch_summary(_c: *mut c_void, _s: u32, _id: u32, o: *mut u8, l: usize) -> i64 {
        unsafe { abi::copy_answer(br#"{"total":7,"retained":7,"sites":[{"context":"PC=$80012340","count":7}]}"#, o, l) }
    }

    #[test]
    fn freeze_wide_snapshot_and_watch_json() {
        let mut ram = vec![0u8; 64];
        ram[0x10..0x12].copy_from_slice(&0x1234u16.to_be_bytes());
        let mut fake = FakeTrace { ram, freezes: RefCell::new(Vec::new()), watches: RefCell::new(Vec::new()) };
        let table = emusen_session_v1 {
            ctx: (&mut fake as *mut FakeTrace).cast(),
            info: Some(fake_info),
            spaces: Some(fake_spaces),
            space_read: Some(fake_space_read),
            watch_add: Some(fake_watch_add),
            watch_list: Some(fake_watch_list),
            watch_summary: Some(fake_watch_summary),
            freeze_list: Some(fake_freeze_list),
            freeze_add_wide: Some(fake_freeze_add_wide),
            ..abi::blank_table()
        };
        let mut sh = Shell::new(Config { sessions: false, ..Config::default() });
        sh.add_module(&crate::MODULE).unwrap();
        sh.set_service_table(abi::SERVICE, abi::MAJOR, abi::MINOR, (&table as *const emusen_session_v1).cast()).unwrap();

        let mut run = |line: &str| -> Value {
            assert_eq!(sh.submit(0, line).unwrap(), Submitted::Done);
            serde_json::from_str(&sh.take_output()).unwrap()
        };
        let f1 = run("freeze add RDRAM 10 -w 2 --be --json");
        assert_eq!(f1["value"], 0x1234);
        assert_eq!(f1["width"], 2);
        assert_eq!(f1["big_endian"], true);

        let fl = run("freeze list --json");
        assert_eq!(fl["freezes"][0]["value"], 0x1234);
        assert_eq!(fl["freezes"][0]["blocked"], 3);

        let wa = run("watch add RDRAM 10 2 write --json");
        assert_eq!(wa["id"], 1);
        let wl = run("watch list --json");
        assert_eq!(wl["watches"][0]["space"], "RDRAM");
        let ws = run("watch summary 1 --json");
        assert_eq!(ws["space"], "RDRAM");
        assert_eq!(ws["hits"][0]["pc"], "PC=$80012340");
        assert_eq!(ws["hits"][0]["count"], 7);
    }

    #[test]
    fn trace_events_cdl_and_runto_dot_work_in_shell() {
        unsafe extern "C" fn mock_run_control(_c: *mut c_void, _s: u32, op: u32, _p: u32, arg: i64) -> i64 {
            assert_eq!(op, abi::run::TO_DOT);
            assert_eq!((arg >> 32) as i32, 120);
            assert_eq!((arg as u32) as i32, 88);
            0
        }
        unsafe extern "C" fn mock_trace_op(_c: *mut c_void, _s: u32, op: u32, _a: *const u8, _al: usize, o: *mut u8, l: usize) -> i64 {
            let body: &[u8] = match op {
                abi::trace::STATUS => br#"{"supported":true,"armed":true,"processor_mask":1,"capacity":65536,"buffered":1,"total_recorded":1,"streaming_path":null,"condition":null}"#,
                abi::trace::TAIL => br#"{"total":1,"rows":[{"seq":1,"cycle":42,"scanline":10,"dot":20,"processor":0,"cpu_name":"6502","pc":32768,"pc_text":"$8000","bytes_text":"EA","mnemonic":"NOP","operands":"","label":null,"regs_text":"A:00","mem_text":"","flags":0}]}"#,
                _ => b"",
            };
            unsafe { abi::copy_answer(body, o, l) }
        }
        unsafe extern "C" fn mock_hw_events_op(_c: *mut c_void, _s: u32, op: u32, _a: *const u8, _al: usize, o: *mut u8, l: usize) -> i64 {
            let body: &[u8] = match op {
                abi::hw_events::STATUS => br#"{"supported":true,"armed":true,"categories":33,"stop_scanline":-1,"stop_dot":-1,"raster":{"frame":5,"scanline":10,"dot":20,"total_scanlines":262,"dots_per_scanline":341,"flags":8}}"#,
                abi::hw_events::SNAPSHOT => br#"{"which":0,"raster":{"frame":5,"scanline":10,"dot":20,"total_scanlines":262,"dots_per_scanline":341,"flags":8},"events":[{"category":1,"category_name":"ppu_write","scanline":10,"dot":20,"address":8192,"value":128,"pc":32768,"processor":0,"channel":255,"width":1,"flags":0}]}"#,
                _ => b"",
            };
            unsafe { abi::copy_answer(body, o, l) }
        }
        unsafe extern "C" fn mock_cdl_op(_c: *mut c_void, _s: u32, op: u32, _a: *const u8, _al: usize, o: *mut u8, l: usize) -> i64 {
            let body: &[u8] = match op {
                abi::cdl::STATUS => br#"{"supported":true,"spaces":[{"space":"RDRAM","size":64,"armed":true,"code_bytes":10,"data_bytes":6,"drawn_bytes":0,"pcm_bytes":0,"unreached_bytes":48,"sub_entries":1,"jump_targets":2}]}"#,
                _ => b"",
            };
            unsafe { abi::copy_answer(body, o, l) }
        }
        unsafe extern "C" fn mock_procs(_c: *mut c_void, _s: u32, o: *mut u8, l: usize) -> i64 {
            unsafe { abi::copy_answer(br#"[]"#, o, l) }
        }

        let mut fake = FakeTrace { ram: vec![0u8; 64], freezes: RefCell::new(Vec::new()), watches: RefCell::new(Vec::new()) };
        let table = emusen_session_v1 {
            ctx: (&mut fake as *mut FakeTrace).cast(),
            info: Some(fake_info),
            spaces: Some(fake_spaces),
            processors: Some(mock_procs),
            run_control: Some(mock_run_control),
            trace_op: Some(mock_trace_op),
            hw_events_op: Some(mock_hw_events_op),
            cdl_op: Some(mock_cdl_op),
            ..abi::blank_table()
        };
        let mut sh = Shell::new(Config { sessions: false, ..Config::default() });
        sh.add_module(&crate::MODULE).unwrap();
        sh.set_service_table(abi::SERVICE, abi::MAJOR, abi::MINOR, (&table as *const emusen_session_v1).cast()).unwrap();

        assert_eq!(sh.submit(0, "runto dot 120 88").unwrap(), Submitted::Done);
        assert!(sh.take_output().contains("scanline 120 dot 88"));

        assert_eq!(sh.submit(0, "trace on --cap 1024").unwrap(), Submitted::Done);
        assert!(sh.take_output().contains("Trace armed"));
        assert_eq!(sh.submit(0, "trace tail 5").unwrap(), Submitted::Done);
        assert!(sh.take_output().contains("NOP"));

        assert_eq!(sh.submit(0, "events on ppu,dma").unwrap(), Submitted::Done);
        assert!(sh.take_output().contains("0x021"));
        assert_eq!(sh.submit(0, "events list 10").unwrap(), Submitted::Done);
        assert!(sh.take_output().contains("ppu_write"));

        assert_eq!(sh.submit(0, "cdl on RDRAM").unwrap(), Submitted::Done);
        assert!(sh.take_output().contains("CDL armed on RDRAM"));
        assert_eq!(sh.submit(0, "cdl status").unwrap(), Submitted::Done);
        assert!(sh.take_output().contains("25.0% classified"));
    }
}
