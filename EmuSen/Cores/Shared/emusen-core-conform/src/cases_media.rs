//! Core ABI conformance cases C16-C19 and C22-C24: media, image lifetime, seek hints, battery, empty start, firmware checksums, and routing.

use std::path::Path;

use emusen_galaxia::mapped::Mapped;
use emusen_native::core::flags::{self, FILE_MEDIA};
use emusen_native::core::sys::{caps, status};
use serde_json::Value;

use crate::api::{self, Lib, Machine};
use crate::bytes::Bytes;
use crate::digest::Digests;
use crate::{Case, Check, Options, Session, parse};

/// C16, MEDIA (since 1.1, EmuSen_CoreAPI_Extensions.md §3.7): an insert while the lid is closed refused; the lid
/// opened, the same disc inserted, the lid closed and frames run; a state made then loading only over its disc, the
/// state unchanged by a refusal; RESTORE putting the disc back for it; an empty drive; machine info's drives. Since 1.6
/// a machine may list no drive (EmuSen_CoreAPI.md §6.26), and then every media call is refused (`c16_no_drive`).
pub(crate) fn c16(s: &mut Session<'_>) -> Case {
    let mut c = Check::new();
    let settings = s.opts.settings.clone();
    let (image, media): (Bytes, Vec<(u32, Bytes)>) = (s.opts.image.clone(), s.opts.files.iter().filter(|f| f.0 >= emusen_native::core::flags::FILE_MEDIA).cloned().collect());
    let lent = s.media_lent();
    let body = |s: &mut Session<'_>, c: &mut Check| -> Result<(), String> {
        let m = s.machine(&settings)?;
        let drives = |m: &Machine<'_>| m.machine_info().ok().and_then(|t| parse(&t)).and_then(|v| v.get("drives")?.as_array().cloned()).unwrap_or_default();
        let listed = drives(&m);
        if listed.is_empty() {
            return c16_no_drive(s, c, &m, &image, &media, lent);
        }
        let drive = listed.first().and_then(|d| d.get("drive")).and_then(Value::as_i64).unwrap_or(0) as u32;
        let lid = |m: &Machine<'_>| drives(m).iter().find(|d| d.get("drive").and_then(Value::as_i64) == Some(drive as i64)).and_then(|d| d.get("lid").and_then(Value::as_str).map(str::to_owned)).unwrap_or_default();
        let loaded = listed.first().and_then(|d| d.get("loaded")) == Some(&Value::Bool(true));
        s.play(&m, 0, 30, false)?;
        if !loaded {
            let r = m.media_insert_from(drive, None, &[], 0);
            c.that(r == status::LID_CLOSED, || format!("an insert with the lid closed answered {r}, not EMUSEN_LID_CLOSED"));
            c.that(m.media_lid(drive, true) == 0 && lid(&m) == "open", || "the lid did not open".to_owned());
            c.that(m.media_insert_from(drive, None, &[], 0) == 0, || "the empty drive was not emptied again".to_owned());
            c.that(m.media_lid(drive, false) == 0 && lid(&m) == "closed", || "the lid did not close".to_owned());
            s.play(&m, 30, 60, false)?;
            c.note(format!("drive {drive} is empty for this image, which is no disc: the lid and an empty insert only"));
            return Ok(());
        }
        let r = m.media_insert(drive, Some(&image), &media, lent);
        c.that(r == status::LID_CLOSED, || format!("an insert with the lid closed answered {r}, not EMUSEN_LID_CLOSED"));
        let r = m.media_lid(drive, true);
        c.that(r == 0 && lid(&m) == "open", || format!("opening the lid answered {r}, machine info's lid {:?}", lid(&m)));
        s.play(&m, 30, 30, false)?;
        let r = m.media_insert(drive, Some(&image), &media, lent);
        c.that(r == 0, || format!("the same disc inserted with the lid open answered {r} ({})", m.last_error()));
        let r = m.media_lid(drive, false);
        c.that(r == 0 && lid(&m) == "closed", || format!("closing the lid answered {r}, machine info's lid {:?}", lid(&m)));
        s.play(&m, 60, 120, false)?;
        let state = m.save(0).map_err(|e| format!("state_save after the swap failed with {e}"))?;
        m.media_lid(drive, true);
        let r = m.media_insert_from(drive, None, &[], 0);
        c.that(r == 0, || format!("emptying the drive answered {r}"));
        m.media_lid(drive, false);
        let before = s.state_digest(&m)?;
        let r = m.load(&state);
        c.that(r == status::WRONG_MEDIA, || format!("the state made over the disc loaded over an empty drive with {r}, not EMUSEN_WRONG_MEDIA"));
        c.that(s.state_digest(&m)? == before, || "a refused load changed the machine".to_owned());
        let r = m.media_insert(drive, Some(&image), &media, emusen_native::core::flags::MEDIA_RESTORE | lent);
        c.that(r == 0, || format!("RESTORE with the lid closed answered {r}"));
        let r = m.load(&state);
        c.that(r == 0, || format!("the state over its own disc again answered {r}"));
        s.play(&m, 180, 60, false)?;
        let r = m.media_lid(u32::MAX, true);
        c.that(r == status::NO_SUCH_DRIVE, || format!("a drive machine info does not list answered {r}, not EMUSEN_NO_SUCH_DRIVE"));
        c.note(format!("drive {drive}: insert refused closed, the disc swapped through the lid, a state kept to its disc over 240 frames"));
        Ok(())
    };
    if let Err(e) = body(s, &mut c) {
        c.that(false, || e);
    }
    c.done("C16", "media")
}

/// C16 on a machine that lists no drive (since 1.6, EmuSen_CoreAPI.md §6.26): each media call, on drive 0 and on the
/// last drive number, answers `EMUSEN_NO_SUCH_DRIVE`; none changes the state or machine info; the machine runs on.
fn c16_no_drive(s: &mut Session<'_>, c: &mut Check, m: &Machine<'_>, image: &[u8], media: &[(u32, Bytes)], lent: u32) -> Result<(), String> {
    s.play(m, 0, 30, false)?;
    let (state, info) = (s.state_digest(m)?, m.machine_info().ok());
    for drive in [0, u32::MAX] {
        let calls = [
            ("open", m.media_lid(drive, true)),
            ("a disc", m.media_insert(drive, Some(image), media, lent)),
            ("an empty drive", m.media_insert_from(drive, None, &[], 0)),
            ("a restore", m.media_insert(drive, Some(image), media, emusen_native::core::flags::MEDIA_RESTORE | lent)),
            ("close", m.media_lid(drive, false)),
        ];
        for (what, r) in calls {
            let call = if matches!(what, "open" | "close") { format!("media_lid({drive}, {what})") } else { format!("media_insert({drive}) of {what}") };
            c.that(r == status::NO_SUCH_DRIVE, || format!("{call} answered {r}, not EMUSEN_NO_SUCH_DRIVE, on a machine that lists no drive"));
        }
    }
    c.that(s.state_digest(m)? == state, || "a media call on a machine that lists no drive changed its state".to_owned());
    c.that(m.machine_info().ok() == info, || "a media call on a machine that lists no drive changed its machine info".to_owned());
    s.play(m, 30, 60, false)?;
    c.note("machine info lists no drive: the lid opened and closed and a disc, an empty drive and a restore inserted on drives 0 and 4294967295, each refused with EMUSEN_NO_SUCH_DRIVE, the machine unchanged and running 60 frames after".to_owned());
    Ok(())
}

/// The image and its media files as one leg of C17 holds them.
enum Held<'a> {
    /// The session's own bytes, left as they are.
    Own(&'a [u8], Vec<(u32, &'a [u8])>),
    /// Copies of the kit's, to overwrite once the core may no longer read them: the copies C17 must make, the one case
    /// that holds its own (§28.20).
    Copied(Vec<u8>, Vec<(u32, Vec<u8>)>),
    /// The files mapped through Galaxia, as a host lends them.
    Mapped(Mapped, Vec<(u32, Mapped)>),
}

impl<'a> Held<'a> {
    fn own(opts: &'a Options) -> Held<'a> {
        Held::Own(&opts.image, opts.files.iter().filter(|f| f.0 >= FILE_MEDIA).map(|f| (f.0, &f.1[..])).collect())
    }

    fn copied(opts: &Options) -> Held<'static> {
        Held::Copied(opts.image.to_vec(), opts.files.iter().filter(|f| f.0 >= FILE_MEDIA).map(|f| (f.0, f.1.to_vec())).collect())
    }

    /// The image's files mapped where it came from files, else copies kept in place.
    fn lent(opts: &Options) -> Result<Held<'static>, String> {
        let Some(disk) = &opts.on_disk else { return Ok(Held::copied(opts)) };
        let map = |path: &Path| Mapped::open(path).map_err(|e| format!("{} could not be mapped: {e}", path.display()));
        let files = disk.files.iter().map(|(which, path)| Ok((*which, map(path)?))).collect::<Result<Vec<_>, String>>()?;
        Ok(Held::Mapped(map(&disk.image)?, files))
    }

    /// The image as a leg of kind `how` holds it.
    fn held(opts: &'a Options, how: Leg) -> Result<Held<'a>, String> {
        match how {
            Leg::Copied => Ok(Held::own(opts)),
            Leg::Overwritten => Ok(Held::copied(opts)),
            Leg::Lent => Held::lent(opts),
        }
    }

    fn image(&self) -> &[u8] {
        match self {
            Held::Own(image, _) => image,
            Held::Copied(image, _) => image,
            Held::Mapped(image, _) => image.bytes(),
        }
    }

    fn files(&self) -> Vec<(u32, &[u8])> {
        match self {
            Held::Own(_, files) => files.clone(),
            Held::Copied(_, files) => api::slices(files),
            Held::Mapped(_, files) => files.iter().map(|(w, m)| (*w, m.bytes())).collect(),
        }
    }

    /// The kit's copies overwritten, every byte its complement: what a core reads there now is not the image.
    fn overwrite(&mut self) {
        if let Held::Copied(image, files) = self {
            image.iter_mut().chain(files.iter_mut().flat_map(|f| f.1.iter_mut())).for_each(|b| *b = !*b);
        }
    }

    /// The loan over: copies overwritten and freed, mappings unmapped, so that a core still reading them is seen.
    fn release(mut self) {
        self.overwrite();
    }

    /// The system advised to read file `file` around byte `at`, as the reference host's reader does: the bytes it
    /// took the advice for, none for bytes that are in no mapped file.
    fn advise(&self, file: u32, at: u64) -> u64 {
        let Held::Mapped(image, files) = self else { return 0 };
        let Some(mapped) = (if file == flags::FILE_IMAGE { Some(image) } else { files.iter().find(|f| f.0 == file).map(|f| &f.1) }) else { return 0 };
        let (from, to) = (at.saturating_sub(ADVISED_BEFORE) / ADVISED_PIECE * ADVISED_PIECE, (at + ADVISED_PAST).min(mapped.bytes().len() as u64));
        (from..to).step_by(ADVISED_PIECE as usize).filter(|&piece| mapped.advise(piece, ADVISED_PIECE)).map(|piece| ADVISED_PIECE.min(to - piece)).sum()
    }

    fn describe(&self) -> String {
        match self {
            Held::Mapped(image, files) => format!("{} file(s) mapped, {} bytes", 1 + files.len(), image.bytes().len() as u64 + files.iter().map(|f| f.1.bytes().len() as u64).sum::<u64>()),
            _ => "the kit's own bytes kept in place, the image having come from no file".to_owned(),
        }
    }
}

/// How one leg of C17 gives the core its image.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Leg {
    /// Copied by the core at create, the kit's bytes left alone: the run the others are held to.
    Copied,
    /// Not lent, and overwritten by the kit as soon as create and each insert return.
    Overwritten,
    /// Lent with `EMUSEN_CREATE_LENT` and `EMUSEN_MEDIA_LENT`, and released when each loan ends.
    Lent,
}

/// Each frame of a leg: its picture's and sound's digests and its state's.
type Steps = Vec<(Digests, u64)>;

/// The frames C17 runs after its disc swap.
const SWAP_FRAMES: u64 = 120;

/// One leg: a machine made as `how` says, the session's frames run one at a time with the state taken after each;
/// then, where the machine has a disc in a drive, the lid opened, the same disc inserted as `how` says, the first
/// disc's bytes released, the lid closed and `SWAP_FRAMES` more.
fn leg(s: &mut Session<'_>, how: Leg) -> Result<(Steps, bool, String), String> {
    let opts = s.opts;
    let mut first = Held::held(opts, how)?;
    let described = first.describe();
    let own: Vec<(u32, &[u8])> = opts.files.iter().filter(|f| f.0 < FILE_MEDIA).map(|f| (f.0, &f.1[..])).collect();
    let files: Vec<(u32, &[u8])> = own.iter().copied().chain(first.files()).collect();
    let was = s.lib.host();
    if how == Leg::Lent {
        s.lib.set_host(3, 0);
    }
    let made = s.lib.create_from(first.image(), &opts.settings, &files, 1, if how == Leg::Lent { flags::CREATE_LENT } else { 0 });
    s.lib.set_host(was.0, was.1);
    drop(files);
    let m = made.map_err(|(code, text)| {
        s.statuses.insert(code);
        format!("create refused the image: status {code} ({text})")
    })?;
    if how == Leg::Overwritten {
        first.overwrite();
    }
    let mut steps = Steps::new();
    let run = |s: &mut Session<'_>, m: &Machine<'_>, from: u64, count: u64, steps: &mut Steps| -> Result<(), String> {
        for f in from..from + count {
            let t = s.play(m, f, 1, false)?;
            steps.push((t.digests, s.state_digest(m)?));
        }
        Ok(())
    };
    run(s, &m, 0, opts.frames, &mut steps)?;
    let drive = m.machine_info().ok().and_then(|t| parse(&t)).and_then(|v| v.get("drives")?.as_array()?.first().cloned()).filter(|d| d.get("loaded") == Some(&Value::Bool(true))).and_then(|d| d.get("drive")?.as_i64());
    let Some(drive) = drive.filter(|_| s.lib.claims(caps::MEDIA)).map(|d| d as u32) else {
        drop(m);
        first.release();
        return Ok((steps, false, described));
    };
    // Nothing was lent in the overwritten leg, so its first copy is the host's since create and goes before the second is made.
    let mut first = Some(first);
    if how == Leg::Overwritten
        && let Some(copy) = first.take()
    {
        copy.release();
    }
    let mut second = Held::held(opts, how)?;
    let r = m.media_lid(drive, true);
    if r != 0 {
        return Err(format!("opening the lid answered {r}"));
    }
    let r = m.media_insert_from(drive, Some(second.image()), &second.files(), if how == Leg::Lent { flags::MEDIA_LENT } else { 0 });
    if r != 0 {
        return Err(format!("the same disc inserted with the lid open answered {r} ({})", m.last_error()));
    }
    // The insert returned success, so the core has let the first disc go (§6.24): its bytes are the host's again.
    if let Some(held) = first.take() {
        held.release();
    }
    if how == Leg::Overwritten {
        second.overwrite();
    }
    let r = m.media_lid(drive, false);
    if r != 0 {
        return Err(format!("closing the lid answered {r}"));
    }
    run(s, &m, opts.frames, SWAP_FRAMES, &mut steps)?;
    drop(m);
    second.release();
    Ok((steps, true, described))
}

/// C17, the image's life (since 1.3, EmuSen_CoreAPI.md §6.24): a core keeps no pointer into an image it was not lent,
/// shown by the kit overwriting its bytes after create and after an insert; and, where `BORROW` is claimed, a machine
/// reading an image its host lends, mapped from its files, runs frame for frame, sample for sample and state for
/// state as one reading its copy, across a disc swap where there is a disc.
pub(crate) fn c17(s: &mut Session<'_>) -> Case {
    let mut c = Check::new();
    let compare = |c: &mut Check, copied: &Steps, other: &Steps, what: &str| {
        c.that(copied.len() == other.len(), || format!("{what} ran {} frames against {}", other.len(), copied.len()));
        if let Some(f) = copied.iter().zip(other).position(|(a, b)| a != b) {
            let (a, b) = (copied[f], other[f]);
            let which = if a.0.frames != b.0.frames { "picture" } else if (a.0.audio, a.0.samples) != (b.0.audio, b.0.samples) { "sound" } else { "state" };
            c.that(false, || format!("{what} differs from the run on a copy at frame {f}, in its {which}: {:?} state {:016X} against {:?} state {:016X}", b.0, b.1, a.0, a.1));
        }
    };
    let body = |s: &mut Session<'_>, c: &mut Check| -> Result<(), String> {
        let (copied, swapped, _) = leg(s, Leg::Copied)?;
        let (overwritten, _, _) = leg(s, Leg::Overwritten)?;
        compare(c, &copied, &overwritten, "a machine whose image the host overwrote after create");
        let lent = if s.lib.claims(caps::BORROW) {
            let (lent, _, described) = leg(s, Leg::Lent)?;
            compare(c, &copied, &lent, "a machine reading an image its host lent");
            format!("; lent ({described}), every frame's picture, sound and state as from a copy")
        } else {
            "; BORROW is not claimed, so nothing was lent".to_owned()
        };
        c.note(format!("{} frames{}: the image overwritten after create{} changes nothing{lent}", s.opts.frames, if swapped { format!(" and {SWAP_FRAMES} after a disc swap") } else { String::new() }, if swapped { " and after the insert" } else { "" }));
        Ok(())
    };
    if let Err(e) = body(s, &mut c) {
        c.that(false, || e);
    }
    c.done("C17", "the image's life")
}

/// How far before and past a named place C18's acting host advises, and in what pieces: the reference host's figures
/// (EmuSen_Galaxia.md §3.9). What a host reads ahead is its own to choose; the case needs only that it acts.
const ADVISED_BEFORE: u64 = 256 << 10;
const ADVISED_PAST: u64 = 2 << 20;
const ADVISED_PIECE: u64 = 128 << 10;

/// One leg of C18: a machine on the image as a host holds it, lent where `BORROW` is claimed, the session's frames run
/// one at a time with the events drained after each as a host drains them. Every `MEDIA_SEEK` is checked against what
/// the call passed, and where `act` is set the mapped file is advised around the place, as a host that reads ahead
/// does. The frames' digests, how many places were named and how many bytes were advised.
fn place_leg(s: &mut Session<'_>, act: bool, c: &mut Check) -> Result<(Steps, usize, u64), String> {
    let opts = s.opts;
    let lends = s.lib.claims(caps::BORROW);
    let held = if lends { Held::lent(opts)? } else { Held::own(opts) };
    let own: Vec<(u32, &[u8])> = opts.files.iter().filter(|f| f.0 < FILE_MEDIA).map(|f| (f.0, &f.1[..])).collect();
    let files: Vec<(u32, &[u8])> = own.iter().copied().chain(held.files()).collect();
    let was = s.lib.host();
    if lends {
        s.lib.set_host(4, 0);
    }
    let made = s.lib.create_from(held.image(), &opts.settings, &files, 1, if lends { flags::CREATE_LENT } else { 0 });
    s.lib.set_host(was.0, was.1);
    drop(files);
    let m = made.map_err(|(code, text)| {
        s.statuses.insert(code);
        format!("create refused the image: status {code} ({text})")
    })?;
    let drives: Vec<u32> = m.machine_info().ok().and_then(|t| parse(&t)).and_then(|v| v.get("drives")?.as_array().map(|d| d.iter().filter_map(|d| d.get("drive")?.as_i64()).map(|d| d as u32).collect())).unwrap_or_default();
    let (mut steps, mut named, mut advised) = (Steps::new(), 0usize, 0u64);
    for f in 0..opts.frames {
        let t = s.play(&m, f, 1, false)?;
        for &(drive, file, at) in &t.places {
            named += 1;
            c.that(drives.contains(&drive), || format!("frame {f}: MEDIA_SEEK names drive {drive}, which machine info does not list ({drives:?})"));
            let len = if file == flags::FILE_IMAGE { Some(held.image().len()) } else { held.files().iter().find(|h| h.0 == file).map(|h| h.1.len()) };
            let Some(len) = len else {
                c.that(false, || format!("frame {f}: MEDIA_SEEK names file {file}, which create was not passed as a media file"));
                continue;
            };
            c.that(at >= 0 && (at as u64) < len as u64, || format!("frame {f}: MEDIA_SEEK names byte {at} of file {file}, which holds {len}"));
            if act && at >= 0 {
                advised += held.advise(file, at as u64);
            }
        }
        steps.push((t.digests, s.state_digest(&m)?));
    }
    drop(m);
    held.release();
    Ok((steps, named, advised))
}

/// C18, the drive's place (since 1.4, EmuSen_CoreAPI.md §6.25): every `MEDIA_SEEK` a core raises names a drive machine
/// info lists and a file and byte the call passed; and a machine whose host acts on each, advising the system to read
/// the mapped file there, runs frame for frame, sample for sample and state for state as one whose host skips them.
/// A core that raises none passes, with that said.
pub(crate) fn c18(s: &mut Session<'_>) -> Case {
    let mut c = Check::new();
    let body = |s: &mut Session<'_>, c: &mut Check| -> Result<(), String> {
        let (skipped, named, _) = place_leg(s, false, c)?;
        let (acted, named_acting, advised) = place_leg(s, true, c)?;
        c.that(skipped.len() == acted.len(), || format!("the run whose host acted ran {} frames against {}", acted.len(), skipped.len()));
        if let Some(f) = skipped.iter().zip(&acted).position(|(a, b)| a != b) {
            let (a, b) = (skipped[f], acted[f]);
            let which = if a.0.frames != b.0.frames { "picture" } else if (a.0.audio, a.0.samples) != (b.0.audio, b.0.samples) { "sound" } else { "state" };
            c.that(false, || format!("a machine whose host read ahead at each named place differs from one whose host skipped them at frame {f}, in its {which}: {:?} state {:016X} against {:?} state {:016X}", b.0, b.1, a.0, a.1));
        }
        c.that(named == named_acting, || format!("{named_acting} places were named to the host that acted and {named} to the one that did not"));
        c.note(if named == 0 {
            format!("{} frames: no MEDIA_SEEK was raised, so there was nothing to check or to act on", s.opts.frames)
        } else {
            format!("{} frames: {named} places named, each a drive of machine info and a byte inside a file of the call; acted on ({} KiB advised of the mapped files) and skipped, every frame's picture, sound and state the same", s.opts.frames, advised >> 10)
        });
        Ok(())
    };
    if let Err(e) = body(s, &mut c) {
        c.that(false, || e);
    }
    c.done("C18", "the drive's place")
}

/// A battery entry's kind (since 1.7, EmuSen_CoreAPI.md §6.27), "game" where it gives none.
pub(crate) fn battery_kind(entry: &Value) -> String {
    entry.get("kind").and_then(Value::as_str).unwrap_or("game").to_owned()
}

/// A battery file's bytes and flags, read whole.
fn battery_of(m: &Machine<'_>, which: u32) -> (Vec<u8>, u32) {
    let f = &m.lib.f;
    let mut flags = 0u32;
    let len = unsafe { (f.battery)(m.h, which, std::ptr::null_mut(), 0, &mut flags) }.max(0) as usize;
    let mut out = vec![0u8; len];
    unsafe { (f.battery)(m.h, which, out.as_mut_ptr(), out.len(), &mut flags) };
    (out, flags)
}

/// A machine of the session's image over `files`, made with `SHARED_REMOVABLE` and `SHARED_CONSOLE` by a host of 1.8,
/// for C19.
fn created_apart<'a>(s: &mut Session<'a>, settings: &str, files: &[(u32, Bytes)]) -> Result<Machine<'a>, String> {
    let lib: &'a Lib = s.lib;
    let was = lib.host();
    lib.set_host(8, 0);
    let made = lib.create_from(&s.opts.image, settings, &api::slices(files), 1, flags::CREATE_SHARED_REMOVABLE | flags::CREATE_SHARED_CONSOLE | s.lent());
    lib.set_host(was.0, was.1);
    made.map_err(|(code, text)| {
        s.statuses.insert(code);
        format!("create with SHARED_REMOVABLE and SHARED_CONSOLE refused the image: status {code} ({text})")
    })
}

/// The frames C19's first machine runs before its state is taken, or the session's where they are fewer.
const KEPT_APART_FRAMES: u64 = 120;

/// C19, battery files kept apart from the game: removable ones since 1.7 (EmuSen_CoreAPI.md §6.27) and the console's
/// own since 1.8 (§6.28). Where machine info lists such a file, a machine made with both flags and each such file
/// holding one pattern makes a state; a second machine, the files holding another pattern as if a second game had
/// written them since, loads it; each file must read as it did before the load, its changed flag not raised by it. A
/// machine that lists none passes, with that said.
pub(crate) fn c19(s: &mut Session<'_>) -> Case {
    let mut c = Check::new();
    let body = |s: &mut Session<'_>, c: &mut Check| -> Result<(), String> {
        let settings = s.opts.settings.clone();
        let m = s.machine(&settings)?;
        let info = m.machine_info().ok().and_then(|t| parse(&t)).ok_or("machine info is not JSON")?;
        let apart: Vec<(u32, usize, String)> = info
            .get("battery")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter(|b| battery_kind(b) != "game").map(|b| (b.get("which").and_then(Value::as_i64).unwrap_or(-1) as u32, b.get("length").and_then(Value::as_i64).unwrap_or(0).max(0) as usize, battery_kind(b))).collect())
            .unwrap_or_default();
        drop(m);
        if apart.is_empty() {
            c.note("the machine lists no removable or console battery file, so nothing is kept apart");
            return Ok(());
        }
        let pattern = |seed: u8, len: usize| -> Vec<u8> { (0..len).map(|i| (i as u8).wrapping_mul(37) ^ (i >> 8) as u8 ^ seed).collect() };
        let files = |seed: u8| -> Vec<(u32, Bytes)> { s.opts.files.iter().filter(|f| !apart.iter().any(|r| r.0 == f.0)).cloned().chain(apart.iter().map(|(w, len, _)| (*w, pattern(seed, *len).into()))).collect() };
        let (first, second) = (files(0x5A), files(0xA5));
        let a = created_apart(s, &settings, &first)?;
        let frames = s.opts.frames.min(KEPT_APART_FRAMES);
        s.play(&a, 0, frames, false)?;
        let state = a.save(0).map_err(|r| format!("state_save answered {r}"))?;
        drop(a);
        let b = created_apart(s, &settings, &second)?;
        s.play(&b, 0, 1, false)?;
        let before: Vec<(u32, &str, Vec<u8>, u32)> = apart.iter().map(|(w, _, k)| { let (d, f) = battery_of(&b, *w); (*w, k.as_str(), d, f) }).collect();
        let r = b.load(&state);
        c.that(r == 0, || format!("state_load of the first machine's state answered {r}"));
        for (which, kind, was, flags_were) in &before {
            let (now, flags_now) = battery_of(&b, *which);
            c.that(&now == was, || format!("{kind} battery file {which} changed across the state load: {} of its {} bytes differ", now.iter().zip(was).filter(|(x, y)| x != y).count(), was.len()));
            c.that(flags_now & flags::BATTERY_CHANGED == 0 || flags_were & flags::BATTERY_CHANGED != 0, || format!("{kind} battery file {which} reads as changed after the state load, and did not before it"));
        }
        let mut kinds: Vec<&str> = apart.iter().map(|r| r.2.as_str()).collect();
        kinds.dedup();
        c.note(format!("{} {} file(s), {}: kept as they stood across a state made {frames} frames into a machine whose files held other bytes", apart.len(), kinds.join(" and "), apart.iter().map(|r| format!("file {} ({} bytes)", r.0, r.1)).collect::<Vec<_>>().join(", ")));
        Ok(())
    };
    if let Err(e) = body(s, &mut c) {
        c.that(false, || e);
    }
    c.done("C19", "removable and console files kept apart")
}

/// The frames C22 runs a console started empty, or the session's where they are fewer.
const EMPTY_FRAMES: u64 = 240;

/// C22 (since 1.11, EmuSen_CoreAPI.md §6.31): each system whose core info says `starts_empty` is created with an image of
/// no bytes and its id; two such machines run alike frame for frame, sample for sample and state for state; a state
/// round trip holds, its states equal 60 frames on (pictures after a load are C7's); a drive listed is empty and `MEDIA` claimed. Every other system, an unknown one, and an empty
/// image naming none are refused with `EMUSEN_BAD_IMAGE`. A library older than 1.11 is judged by none of it.
pub(crate) fn c22(s: &mut Session<'_>) -> Case {
    let mut c = Check::new();
    let minor = unsafe { (s.lib.f.abi_version)() } & 0xFFFF;
    if minor < 11 {
        c.note(format!("the library is of core ABI 1.{minor}, before a console could start empty"));
        return c.done("C22", "a console started empty");
    }
    let systems: Vec<(String, bool)> = s
        .lib
        .info()
        .ok()
        .and_then(|t| parse(&t))
        .and_then(|v| v.get("systems")?.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .map(|v| (v.get("id").and_then(Value::as_str).unwrap_or("").to_owned(), v.get("starts_empty") == Some(&Value::Bool(true))))
        .collect();
    let files: Vec<(u32, Bytes)> = s.opts.files.iter().filter(|f| f.0 < FILE_MEDIA).cloned().collect();
    let files: Vec<(u32, &[u8])> = api::slices(&files);
    let settings = s.opts.settings.clone();
    let refused = |s: &mut Session<'_>, id: &str| -> Option<i32> {
        let name = std::ffi::CString::new(id).ok()?;
        match s.lib.create_empty(&name, &settings, &files) {
            Ok(_) => None,
            Err((code, _)) => {
                s.statuses.insert(code);
                Some(code)
            }
        }
    };
    for id in systems.iter().filter(|x| !x.1).map(|x| x.0.clone()).chain(["x-no-such-system".to_owned()]) {
        let r = refused(s, &id);
        c.that(r == Some(status::BAD_IMAGE), || format!("an empty start of {id}, which does not start empty, answered {r:?}, not EMUSEN_BAD_IMAGE"));
    }
    let none = s.lib.create(&[], &settings, &s.opts.files.iter().filter(|f| f.0 < FILE_MEDIA).cloned().collect::<Vec<_>>(), 1).err().map(|e| e.0);
    c.that(none == Some(status::BAD_IMAGE), || format!("an empty image naming no system answered {none:?}, not EMUSEN_BAD_IMAGE"));
    let frames = s.opts.frames.min(EMPTY_FRAMES);
    let starting: Vec<String> = systems.iter().filter(|x| x.1).map(|x| x.0.clone()).collect();
    if starting.is_empty() {
        c.note("no system starts empty; the refusals only");
        return c.done("C22", "a console started empty");
    }
    for id in &starting {
        let body = |s: &mut Session<'_>, c: &mut Check| -> Result<(), String> {
            let name = std::ffi::CString::new(id.as_str()).map_err(|_| format!("{id} holds a NUL"))?;
            let lib = s.lib;
            let make = || lib.create_empty(&name, &settings, &files).map_err(|(code, text)| format!("an empty start of {id} was refused: status {code} ({text})"));
            let (one, two) = (make()?, make()?);
            let drives = one.machine_info().ok().and_then(|t| parse(&t)).and_then(|v| v.get("drives")?.as_array().cloned()).unwrap_or_default();
            for d in &drives {
                c.that(d.get("loaded") == Some(&Value::Bool(false)), || format!("{id} started empty lists drive {:?} loaded", d.get("drive")));
            }
            c.that(drives.is_empty() || s.lib.claims(caps::MEDIA), || format!("{id} starts empty with a drive, and MEDIA is not claimed, so no disc could ever go in"));
            let a = s.play(&one, 0, frames, false)?;
            let b = s.play(&two, 0, frames, false)?;
            c.that(a.digests == b.digests, || format!("two machines of {id} started empty differ over {frames} frames"));
            c.that(a.problems.is_empty(), || format!("{id} started empty: {}", a.problems.join("; ")));
            let (sa, sb) = (s.state_digest(&one)?, s.state_digest(&two)?);
            c.that(sa == sb, || format!("two machines of {id} started empty end in different states"));
            let state = one.save(0).map_err(|e| format!("state_save of {id} started empty failed with {e}"))?;
            let three = make()?;
            let r = three.load(&state);
            c.that(r == 0, || format!("a state of {id} started empty did not load into another: {r}"));
            c.that(s.state_digest(&three)? == sa, || format!("{id}: the machine given the state saves another"));
            s.play(&one, frames, 60, false)?;
            s.play(&three, frames, 60, false)?;
            c.that(s.state_digest(&three)? == s.state_digest(&one)?, || format!("{id}: 60 frames after the load the machine given the state is in another state than its source"));
            c.note(format!("{id} started empty: {} drive(s) empty, two machines alike over {frames} frames, a state carried to a third", drives.len()));
            Ok(())
        };
        if let Err(e) = body(s, &mut c) {
            c.that(false, || e);
        }
    }
    c.done("C22", "a console started empty")
}

/// C23 (since 1.12, EmuSen_CoreAPI.md §6.32): every `md5` of core info's firmware lists and of `firmware_for`'s answer
/// on the session's image is 32 lower-case hexadecimal digits, none repeated within an entry, and an entry in both, by
/// `which` and `name`, lists the same checksums. The kit carries no firmware and checks no content. A library older than
/// 1.12 lists none.
pub(crate) fn c23(s: &mut Session<'_>) -> Case {
    let mut c = Check::new();
    let minor = unsafe { (s.lib.f.abi_version)() } & 0xFFFF;
    let entries = |v: Option<Value>| -> Vec<Value> { v.and_then(|v| v.as_array().cloned()).unwrap_or_default() };
    let info = s.lib.info().ok().and_then(|t| parse(&t));
    let listed: Vec<Value> = entries(info.and_then(|v| v.get("systems").cloned())).iter().flat_map(|sys| entries(sys.get("firmware").cloned())).collect();
    let image = s.opts.image.clone();
    let asked = entries(api::text(|o, l| unsafe { (s.lib.f.firmware_for)(image.as_ptr(), image.len(), o, l) }).ok().and_then(|t| parse(&t)));
    let key = |f: &Value| (f.get("which").and_then(Value::as_i64), f.get("name").and_then(Value::as_str).map(str::to_owned));
    let sums = |f: &Value| -> Option<Vec<String>> { f.get("md5").map(|m| entries(Some(m.clone())).iter().map(|x| x.as_str().unwrap_or("").to_owned()).collect()) };
    let mut count = 0;
    for (from, f) in listed.iter().map(|f| ("core info", f)).chain(asked.iter().map(|f| ("firmware_for", f))) {
        let name = f.get("name").and_then(Value::as_str).unwrap_or("?");
        let Some(list) = sums(f) else { continue };
        c.that(minor >= 12, || format!("{from}: {name} lists md5, which core ABI 1.{minor} does not have"));
        for (i, m) in list.iter().enumerate() {
            c.that(m.len() == 32 && m.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)), || format!("{from}: {name}'s md5 {m:?} is not 32 lower-case hexadecimal digits"));
            c.that(!list[..i].contains(m), || format!("{from}: {name} lists md5 {m} twice"));
        }
        count += list.len();
    }
    for f in &asked {
        if let Some(i) = listed.iter().find(|i| key(i) == key(f)) {
            let (a, b) = (sums(f).unwrap_or_default(), sums(i).unwrap_or_default());
            c.that(a == b, || format!("{}: firmware_for lists md5 {a:?} and core info {b:?}", f.get("name").and_then(Value::as_str).unwrap_or("?")));
        }
    }
    c.note(format!("{count} checksum(s) over {} entries of core info and {} of firmware_for", listed.len(), asked.len()));
    c.done("C23", "firmware checksums")
}

/// The frames C24 runs a named machine beside an unnamed one, or the session's where they are fewer.
const ROUTED_FRAMES: u64 = 60;

/// C24 (since 1.15, EmuSen_CoreAPI.md §6.40), on a library that lists two or more systems. The session's image created
/// naming no system is made as some listed system, its own; created naming that system it is accepted, reports it and
/// runs as the unnamed machine does, frame for frame and to the same state. Created naming each other listed system it
/// is refused, or made as that system (honoured), or made exactly as the unnamed machine (kept, the core's rule telling
/// its systems apart); never anything between. Created naming a system the library does not list it is refused with
/// `EMUSEN_BAD_IMAGE`. A library of one system, or older than 1.15, passes unrun.
pub(crate) fn c24(s: &mut Session<'_>) -> Case {
    let mut c = Check::new();
    let minor = unsafe { (s.lib.f.abi_version)() } & 0xFFFF;
    let systems: Vec<String> = s.lib.info().ok().and_then(|t| parse(&t)).and_then(|v| v.get("systems")?.as_array().cloned()).unwrap_or_default().iter().filter_map(|v| v.get("id")?.as_str().map(str::to_owned)).collect();
    if minor < 15 {
        c.note(format!("the library is of core ABI 1.{minor}, before a host named the system it routed an image to"));
        return c.done("C24", "the routed system");
    }
    if systems.len() < 2 {
        c.note("the library lists one system, so a routed system is always its own");
        return c.done("C24", "the routed system");
    }
    let system_of = |m: &Machine<'_>| m.machine_info().ok().and_then(|t| parse(&t)).and_then(|v| v.get("system")?.as_str().map(str::to_owned)).unwrap_or_default();
    let body = |s: &mut Session<'_>, c: &mut Check| -> Result<(), String> {
        let settings = s.opts.settings.clone();
        let own = system_of(&s.machine(&settings)?);
        c.that(systems.contains(&own), || format!("unnamed, the image is made as {own:?}, which core info does not list"));
        let frames = s.opts.frames.min(ROUTED_FRAMES);
        // Whether `m` runs as a machine made unnamed does over the frames, to the same state.
        let alike = |s: &mut Session<'_>, m: &Machine<'_>| -> Result<bool, String> {
            let unnamed = s.machine(&settings)?;
            let (a, b) = (s.play(&unnamed, 0, frames, false)?, s.play(m, 0, frames, false)?);
            Ok(a.digests == b.digests && s.state_digest(&unnamed)? == s.state_digest(m)?)
        };
        let (image, files) = (s.opts.image.clone(), s.opts.files.clone());
        let mut notes = Vec::new();
        for id in systems.iter().chain(std::iter::once(&"x-no-such-system".to_owned())) {
            let name = std::ffi::CString::new(id.as_str()).map_err(|_| format!("{id} holds a NUL"))?;
            let made = s.lib.create_as(&name, &image, &settings, &files, s.lent());
            if let Err((code, _)) = &made {
                s.statuses.insert(*code);
            }
            match (made, systems.contains(id)) {
                (Err((code, _)), false) => c.that(code == status::BAD_IMAGE, || format!("named {id}, which core info does not list, the image was refused with {code}, not EMUSEN_BAD_IMAGE")),
                (Ok(_), false) => c.that(false, || format!("named {id}, which core info does not list, the image was accepted")),
                (Err((code, text)), true) if *id == own => c.that(false, || format!("named {id}, the system it is made as unnamed, the image was refused: status {code} ({text})")),
                (Err((code, _)), true) => notes.push(format!("{id} refused ({code})")),
                (Ok(m), true) => {
                    let reported = system_of(&m);
                    if *id == own {
                        c.that(reported == own, || format!("named {id}, the system it is made as unnamed, the machine reports {reported:?}"));
                        c.that(alike(s, &m)?, || format!("named {id}, the system it is made as unnamed, the machine runs otherwise over {frames} frames or ends in another state"));
                        notes.push(format!("{id} as unnamed"));
                    } else if reported == *id {
                        notes.push(format!("{id} honoured"));
                    } else if reported == own {
                        c.that(alike(s, &m)?, || format!("named {id}, the machine reports {own:?}, its own choice, yet runs otherwise than the unnamed one over {frames} frames or ends in another state"));
                        notes.push(format!("{id} kept as {own}"));
                    } else {
                        c.that(false, || format!("named {id}, the machine reports {reported:?}, neither the system named nor its own choice, {own}"));
                    }
                }
            }
        }
        c.note(format!("{} systems, unnamed {own}; named: {}; an unlisted one refused; {frames} frames compared", systems.len(), notes.join(", ")));
        Ok(())
    };
    if let Err(e) = body(s, &mut c) {
        c.that(false, || e);
    }
    c.done("C24", "the routed system")
}
