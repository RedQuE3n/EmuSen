//! Core ABI conformance cases C20, C21, and C25: device pictures, raw pictures, and ring pictures.

use emusen_native::core::sys::{FrameInfo, caps, status};
use serde_json::Value;

use crate::api::{self, Machine};
use crate::lender;
use crate::{Case, Check, Session, parse};

/// The frames C20 runs on each machine, or the session's where they are fewer.
const DEVICE_FRAMES: u64 = 120;

/// C20, the picture on the device (since 1.9, EmuSen_CoreAPI.md §6.29). Where `DEVICE_PICTURE` is claimed: a machine
/// nobody lent a device never answers a picture on one; a lend in a struct shorter than 1.9's is refused or not read;
/// and, where the kit can lend a device of its own, a machine made with it runs as one made without it: its `frame_copy`
/// the other's at the same frame or a frame sooner, the frame of latency a core without the device pays, and every
/// picture it hands on the device its own `frame_copy`, read by the kit on its own queue once `ready` reaches the
/// picture's value; one picture is held through the next two advances before `done` lets go of it, and must still be
/// the picture it was.
pub(crate) fn c20(s: &mut Session<'_>) -> Case {
    let mut c = Check::new();
    if !s.lib.claims(caps::DEVICE_PICTURE) {
        c.note("DEVICE_PICTURE is not claimed");
        return c.done("C20", "the picture on the device");
    }
    let frames = s.opts.frames.min(DEVICE_FRAMES);
    let body = |s: &mut Session<'_>, c: &mut Check| -> Result<(), String> {
        let settings = s.opts.settings.clone();
        let step = |m: &Machine<'_>| -> Result<Option<emusen_native::core::sys::DeviceFrame>, String> {
            m.advance().map_err(|r| format!("advance answered {r}"))?;
            m.present();
            match m.frame_device() {
                Some(Ok(f)) => Ok(f),
                Some(Err(r)) => Err(format!("frame_device answered {r}")),
                None => Err("DEVICE_PICTURE is claimed but emusen_core_frame_device is missing".to_owned()),
            }
        };
        let alone = s.machine(&settings)?;
        for f in 0..frames {
            if let Some(d) = step(&alone)? {
                return Err(format!("frame {f}: a picture answered on a device nobody lent (buffer {:#x}, value {})", d.buffer, d.value));
            }
        }
        drop(alone);

        let opts = s.opts;
        let short = emusen_native::core::sys::DeviceLend { size: 32, api_version: 0, get_instance_proc_addr: None, instance: 1, physical_device: 1, device: 1, queue_family: 0, queue_index: 0, host_queue_family: 0, reserved: 0, done: 1 };
        let files = api::slices(&opts.files);
        match s.lib.create_lending(&opts.image, &settings, &files, 1, s.lent(), &short) {
            Err((code, _)) => c.that(code == status::BAD_STRUCT, || format!("a lend of 32 bytes was refused with {code}, not BAD_STRUCT")),
            Ok(m) => {
                if let Some(d) = step(&m)? {
                    return Err(format!("a lend of 32 bytes was taken: a picture answered on its device (buffer {:#x})", d.buffer));
                }
            }
        }

        let mut lender = match lender::Lender::new() {
            Ok(lender) => lender,
            Err(why) => {
                c.note(format!("not lent a device: {why}; the machine nobody lent one ran {frames} frames handing every picture by frame_copy"));
                return Ok(());
            }
        };
        let lend = lender.lend();
        let lent = s.lib.create_lending(&opts.image, &settings, &files, 1, s.lent(), &lend).map_err(|(code, text)| format!("create with a device lent refused the image: status {code} ({text})"))?;
        let plain = s.machine(&settings)?;
        let digest = |bytes: &[u8]| {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            bytes.hash(&mut h);
            h.finish()
        };
        // One picture is held through the next frame and the advance after it: done does not reach its value until the
        // core has had the time to write over it, which it must not.
        let hold = frames / 2;
        let (mut handed, mut held, mut held_expected): (u64, Option<emusen_native::core::sys::DeviceFrame>, Vec<u8>) = (0, None, Vec::new());
        let (mut lent_copies, mut plain_copies) = (Vec::new(), Vec::new());
        for f in 0..frames {
            let on_device = step(&lent)?;
            if f == hold + 2 {
                if let Some(earlier) = held.take() {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                    let picture = lender.read(&earlier, true)?;
                    c.that(picture == held_expected, || format!("frame {f}: the picture of frame {hold}, held until now, was written over before done let go of it"));
                }
            }
            step(&plain)?;
            let copied = lent.frame();
            lent_copies.push(digest(&copied));
            plain_copies.push(digest(&plain.frame()));
            let Some(d) = on_device else { continue };
            handed += 1;
            c.that(d.width > 0 && d.height > 0 && d.stride >= d.width * 4 && d.format == emusen_native::core::pixel::RGBA8888, || format!("frame {f}: a picture on the device of {}x{}, stride {}, format {}", d.width, d.height, d.stride, d.format));
            if f == hold {
                held_expected = copied;
                held = Some(d);
                continue;
            }
            // While one is held, done cannot pass it, so the next picture is read without letting go of anything.
            let picture = lender.read(&d, held.is_none())?;
            c.that(picture == copied, || format!("frame {f}: the picture on the device differs from frame_copy's in {} of its {} bytes", picture.iter().zip(&copied).filter(|(a, b)| a != b).count(), copied.len()));
        }
        if let Some(earlier) = held.take() {
            let picture = lender.read(&earlier, true)?;
            c.that(picture == held_expected, || "the last picture held was written over".to_owned());
        }
        // Lent a device, a core may hand each picture the frame it is drawn where without one it hands it a frame later.
        let n = lent_copies.len();
        let lead = (0..=1).find(|&lead| n > lead && (0..n - lead).all(|f| lent_copies[f] == plain_copies[f + lead]));
        c.that(lead.is_some(), || format!("frame_copy on the machine lent a device is not the one without's, at the same frame or a frame sooner, from frame {}", (0..n).find(|&f| lent_copies[f] != plain_copies[f]).unwrap_or(0)));
        drop(lent);
        lender.release(u64::MAX >> 1)?;
        c.note(if handed == 0 {
            format!("lent a device, the machine handed every one of {frames} pictures by frame_copy, as the one without did")
        } else {
            format!("lent a device, the machine handed {handed} of {frames} pictures on it, each its own frame_copy and the other machine's {}, one held through two advances before it was let go of", if lead == Some(1) { "a frame later" } else { "at the same frame" })
        });
        Ok(())
    };
    // A host of 1.9, the first whose create passes a lend.
    let was = s.lib.host();
    s.lib.set_host(9, 0);
    if let Err(e) = body(s, &mut c) {
        c.that(false, || e);
    }
    s.lib.set_host(was.0, was.1);
    c.done("C20", "the picture on the device")
}

/// The frames C21 runs on each machine, or the session's where they are fewer.
const RAW_FRAMES: u64 = 120;

/// The encodings EmuSen_CoreAPI.md §6.30 registers: each name's element width and its largest value.
const RAW_REGISTER: &[(&str, u64, u64)] = &[("nes.ppu", 2, 0x1FF)];

/// Machine info's `video.raw[n]` as C21 reads it.
struct RawEntry {
    encoding: String,
    element: u64,
    max: (i64, i64),
    palette: Vec<i64>,
}

/// Whether `name` is an encoding's name as §6.30 spells one: lower-case letters, digits, `.`, `_` and `-`, a dot in it.
fn raw_name(name: &str) -> bool {
    name.contains('.') && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
}

/// Every value of a raw picture, little-endian, `element` bytes each, row by row.
fn raw_values(bytes: &[u8], f: &emusen_native::core::sys::RawFrame) -> Vec<u64> {
    let (e, w, stride) = (f.element as usize, f.width.max(0) as usize, f.stride.max(0) as usize);
    let mut out = Vec::with_capacity(w * f.height.max(0) as usize);
    for y in 0..f.height.max(0) as usize {
        for x in 0..w {
            let at = y * stride + x * e;
            out.push(bytes.get(at..at + e).map_or(u64::MAX, |v| v.iter().rev().fold(0u64, |a, &b| a << 8 | b as u64)));
        }
    }
    out
}

/// Where a raw picture disagrees with the frame through its palette: each raw value against the frame's pixel at the
/// centre of the rectangle it covers (§6.30's rule), the first difference named.
fn raw_against_frame(values: &[u64], f: &emusen_native::core::sys::RawFrame, palette: &[i64], fi: &FrameInfo, frame: &[u8]) -> Option<String> {
    let (w, h) = (f.width as i64, f.height as i64);
    let repeat = fi.row_repeat.max(1) as i64;
    let (fw, shown) = (fi.width as i64, fi.height as i64 * repeat);
    for y in 0..h {
        for x in 0..w {
            let v = values[(y * w + x) as usize];
            let Some(&rgb) = palette.get(v as usize) else { return Some(format!("value {v:#x} at ({x}, {y}) is past the palette's {} entries", palette.len())) };
            let (px, py) = (((2 * x + 1) * fw) / (2 * w), ((2 * y + 1) * shown) / (2 * h) / repeat);
            let at = (py * fi.stride as i64 + px * 4) as usize;
            let Some(p) = frame.get(at..at + 3) else { return Some(format!("the frame has no pixel at ({px}, {py})")) };
            let drawn = (p[0] as i64) << 16 | (p[1] as i64) << 8 | p[2] as i64;
            if drawn != rgb {
                return Some(format!("value {v:#x} at ({x}, {y}) is {rgb:#08x} by the palette and the frame's pixel ({px}, {py}) is {drawn:#08x}"));
            }
        }
    }
    None
}

/// C21, the raw picture (since 1.10, EmuSen_CoreAPI.md §6.30). Where `RAW_PICTURE` is claimed: machine info's encodings
/// are well formed, and a registered one has its registered width; a bit or an encoding past the list and a short
/// struct are refused; a machine that selects nothing is handed no raw picture; one that selects every encoding is
/// handed one for every frame, within its bounds, its values within the register's and, where a palette is declared,
/// each value drawn as the frame's pixel; the two machines' runs are the same, the selection being no part of the
/// machine; and through a state load the raw picture stays the frame's. Where it is not claimed, no encoding is listed.
pub(crate) fn c21(s: &mut Session<'_>) -> Case {
    let mut c = Check::new();
    let frames = s.opts.frames.min(RAW_FRAMES);
    let body = |s: &mut Session<'_>, c: &mut Check| -> Result<(), String> {
        let settings = s.opts.settings.clone();
        let plain = s.machine(&settings)?;
        let info = plain.machine_info().map_err(|r| format!("machine_info answered {r}"))?;
        let listed = parse(&info).and_then(|i| i.get("video")?.get("raw")?.as_array().map(|a| a.to_vec()));
        if !s.lib.claims(caps::RAW_PICTURE) {
            c.that(listed.is_none(), || "machine info lists video.raw, and RAW_PICTURE is not claimed".to_owned());
            c.note("RAW_PICTURE is not claimed, and no encoding is listed");
            return Ok(());
        }
        let entries: Vec<RawEntry> = listed
            .unwrap_or_default()
            .iter()
            .map(|e| RawEntry {
                encoding: e.get("encoding").and_then(Value::as_str).unwrap_or("").to_owned(),
                element: e.get("element").and_then(Value::as_i64).unwrap_or(0) as u64,
                max: (e.get("max_width").and_then(Value::as_i64).unwrap_or(0), e.get("max_height").and_then(Value::as_i64).unwrap_or(0)),
                palette: e.get("palette").and_then(Value::as_array).map(|p| p.iter().map(|v| v.as_i64().unwrap_or(-1)).collect()).unwrap_or_default(),
            })
            .collect();
        if entries.is_empty() {
            c.note("RAW_PICTURE is claimed and this machine lists no encoding");
        }
        for e in &entries {
            c.that(raw_name(&e.encoding), || format!("encoding {:?} is not a name as section 6.30 spells one", e.encoding));
            c.that(matches!(e.element, 1 | 2 | 4 | 8), || format!("{}: an element of {} bytes", e.encoding, e.element));
            c.that(e.max.0 > 0 && e.max.1 > 0, || format!("{}: a largest size of {}x{}", e.encoding, e.max.0, e.max.1));
            c.that(e.palette.len() <= emusen_native::core::RAW_PALETTE_MAX && e.palette.iter().all(|&v| (0..=0xFF_FFFF).contains(&v)), || format!("{}: a palette of {} entries, or one not 0xRRGGBB", e.encoding, e.palette.len()));
            if let Some(&(_, element, _)) = RAW_REGISTER.iter().find(|r| r.0 == e.encoding) {
                c.that(e.element == element, || format!("{}: an element of {} bytes, which the register gives as {element}", e.encoding, e.element));
            }
        }
        let n = entries.len() as u32;
        c.that(plain.raw_select(1u64 << n.min(63)) == status::NOT_SUPPORTED, || format!("raw_select of bit {n}, past the {n} encodings listed, was not refused"));
        c.that(plain.raw_info(n).0 == status::NOT_SUPPORTED, || format!("raw_info of encoding {n}, past the list, was not refused"));
        c.that(plain.raw_info_sized(0, 16).0 == status::BAD_STRUCT, || "raw_info with a struct of 16 bytes was not refused with BAD_STRUCT".to_owned());

        let kept = s.machine(&settings)?;
        let all = if n >= 64 { u64::MAX } else { (1u64 << n) - 1 };
        c.that(kept.raw_select(all) == 0, || format!("raw_select of every encoding listed, {all:#x}, was refused"));
        let mut handed = 0u64;
        let check = |m: &Machine<'_>, f: String, c: &mut Check, must: bool| -> Result<bool, String> {
            let mut any = false;
            for (i, e) in entries.iter().enumerate() {
                let (r, shape) = m.raw_info(i as u32);
                if r == 0 {
                    c.that(!must, || format!("{f}: no raw picture in {}, which was selected", e.encoding));
                    c.that(shape == emusen_native::core::sys::RawFrame { size: shape.size, ..Default::default() }, || format!("{f}: raw_info answered none in {} and left fields set", e.encoding));
                    continue;
                }
                c.that(r == 1, || format!("{f}: raw_info of {} answered {r}", e.encoding));
                if r != 1 {
                    continue;
                }
                any = true;
                let bytes = m.raw_copy(i as u32).map_err(|r| format!("{f}: raw_copy of {} answered {r}", e.encoding))?;
                let fits = shape.element as u64 == e.element && shape.width > 0 && shape.height > 0 && shape.width as i64 <= e.max.0 && shape.height as i64 <= e.max.1
                    && shape.stride as i64 >= shape.width as i64 * e.element as i64 && shape.bytes == bytes.len() as i64
                    && shape.bytes >= shape.stride as i64 * (shape.height as i64 - 1) + shape.width as i64 * e.element as i64;
                c.that(fits, || format!("{f}: {}'s {}x{} of {}-byte values, stride {}, {} bytes ({} copied), against an element of {} and at most {}x{}", e.encoding, shape.width, shape.height, shape.element, shape.stride, shape.bytes, bytes.len(), e.element, e.max.0, e.max.1));
                if !fits {
                    continue;
                }
                let values = raw_values(&bytes, &shape);
                if let Some(&(_, _, most)) = RAW_REGISTER.iter().find(|r| r.0 == e.encoding) {
                    c.that(values.iter().all(|&v| v <= most), || format!("{f}: a value of {} past the register's {most:#x}", e.encoding));
                }
                if !e.palette.is_empty() {
                    let fi = m.frame_info().map_err(|r| format!("{f}: frame_info answered {r}"))?;
                    if let Some(why) = raw_against_frame(&values, &shape, &e.palette, &fi, &m.frame()) {
                        c.that(false, || format!("{f}: {} does not draw the frame through its palette: {why}", e.encoding));
                    }
                }
            }
            Ok(any)
        };
        let step = |m: &Machine<'_>| -> Result<(), String> {
            m.advance().map_err(|r| format!("advance answered {r}"))?;
            m.present();
            Ok(())
        };
        let mut state = None;
        for f in 0..frames {
            step(&plain)?;
            step(&kept)?;
            for i in 0..n {
                c.that(plain.raw_info(i).0 == 0, || format!("frame {f}: a raw picture handed in encoding {i}, which nobody selected"));
            }
            if check(&kept, format!("frame {f}"), c, true)? {
                handed += 1;
            }
            c.that(plain.frame() == kept.frame(), || format!("frame {f}: the picture of the machine keeping its raw pictures differs from the one keeping none"));
            if f == frames / 2 {
                state = Some(kept.save(0).map_err(|r| format!("state_save answered {r}"))?);
            }
        }
        c.that(plain.save(0).ok() == kept.save(0).ok(), || "after the run, the state of the machine keeping its raw pictures differs from the one keeping none".to_owned());
        if let Some(state) = state {
            let r = kept.load(&state);
            c.that(r == 0, || format!("state_load answered {r}"));
            check(&kept, "after a state load".to_owned(), c, false)?;
            step(&kept)?;
            check(&kept, "the frame after a state load".to_owned(), c, true)?;
        }
        c.note(format!("{} encoding(s) listed ({}); {handed} of {frames} frames handed in every one selected, each within its bounds{}; none handed unasked, and the run the same as one keeping none", n, entries.iter().map(|e| e.encoding.as_str()).collect::<Vec<_>>().join(", "), if entries.iter().any(|e| !e.palette.is_empty()) { " and drawn as the frame through its palette" } else { "" }));
        Ok(())
    };
    if let Err(e) = body(s, &mut c) {
        c.that(false, || e);
    }
    c.done("C21", "the raw picture")
}

/// The frames C25 runs a machine nobody lent a ring, or the session's where they are fewer.
const RING_FRAMES: u64 = 60;

/// C25, the picture on a ring (since 1.18, EmuSen_CoreAPI.md §6.43). Where `DEVICE_RING` is claimed: a machine nobody
/// lent a ring never answers a picture in one; a withdrawal with no ring is taken; a lend shorter than 1.18's struct and
/// a record shorter than its own are refused as `BAD_STRUCT`; a ring on a card nobody has (UUIDs of zeros, no images)
/// is refused as `NOT_SUPPORTED`; and the machine goes on handing its pictures by `frame_copy` after the refusals.
pub(crate) fn c25(s: &mut Session<'_>) -> Case {
    use emusen_native::core::sys::{RingFrame, RingLend};
    let mut c = Check::new();
    if !s.lib.claims(caps::DEVICE_RING) {
        c.note("DEVICE_RING is not claimed");
        return c.done("C25", "the picture on a ring");
    }
    let frames = s.opts.frames.min(RING_FRAMES);
    let body = |s: &mut Session<'_>, c: &mut Check| -> Result<(), String> {
        let settings = s.opts.settings.clone();
        let m = s.machine(&settings)?;
        let missing = || "DEVICE_RING is claimed but emusen_core_ring_lend or emusen_core_frame_ring is missing".to_owned();
        let none = RingLend { size: size_of::<RingLend>() as u32, count: 0, images: std::ptr::null(), image_size: 0, ready: 0, done: 0, device_uuid: [0; 16], driver_uuid: [0; 16] };
        let r = m.ring_lend(None).ok_or_else(missing)?;
        c.that(r == 0, || format!("a withdrawal with no ring lent answered {r}"));
        let r = m.ring_lend(Some(&RingLend { size: 16, ..none })).ok_or_else(missing)?;
        c.that(r == status::BAD_STRUCT, || format!("a lend of 16 bytes answered {r}, not BAD_STRUCT"));
        let r = m.ring_lend(Some(&none)).ok_or_else(missing)?;
        c.that(r == status::NOT_SUPPORTED, || format!("a ring on a card nobody has answered {r}, not NOT_SUPPORTED"));
        for f in 0..frames {
            m.advance().map_err(|r| format!("advance answered {r}"))?;
            let (r, out) = m.frame_ring_sized(size_of::<RingFrame>() as u32).ok_or_else(missing)?;
            if r != 0 {
                return Err(format!("frame {f}: frame_ring answered {r} with no ring lent (slot {}, value {})", out.slot, out.value));
            }
            if f == 0 {
                let (r, _) = m.frame_ring_sized(8).ok_or_else(missing)?;
                c.that(r == status::BAD_STRUCT, || format!("a frame record of 8 bytes answered {r}, not BAD_STRUCT"));
            }
            c.that(!m.frame().is_empty(), || format!("frame {f}: no picture by frame_copy after the refusals"));
        }
        c.note(format!("no ring lent, {frames} frames handed by frame_copy; the refusals as specified"));
        Ok(())
    };
    if let Err(e) = body(s, &mut c) {
        c.that(false, || e);
    }
    c.done("C25", "the picture on a ring")
}
