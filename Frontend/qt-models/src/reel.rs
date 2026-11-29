//! The rewind reel as the Pause Card shows it (EmuSen_Interface.md §18.5, §20.1; EmuSen_Qt.md §7.3): the moments the
//! runtime holds with pictures, newest first from the present, the strip's stops, Left and Right, the shoulders and the
//! triggers over them, and the words. Mistress's `MainWindow.Rewind`, restated as plain Rust, so both front ends agree.

/// Two snapshots a second of console time, as Mistress keeps them (EmuSen_Settings_Reference.md §4.112).
pub const SNAPSHOTS_PER_SECOND: f64 = 2.0;

/// The reel's pictures ride along with each snapshot this many pixels wide (EmuSen_Settings_Reference.md §4.49).
pub const PICTURE_WIDTH: u32 = 160;

/// The strip's stops after the present, in seconds back.
pub const STOP_SECONDS: [f64; 4] = [1.5, 4.0, 8.0, 12.0];

/// The shoulders' stride, in seconds.
pub const STRIDE_SECONDS: f64 = 5.0;

/// Seconds closer than this are one time: a moment exactly five seconds on lies an ulp short of `from + 5` (EmuSen_Qt.md §7.5).
const SAME_MOMENT: f64 = 1e-9;

/// Rewind held steps back this many times faster than the snapshots were taken (Mistress's `HeldRewindSpeedup`).
pub const HELD_SPEEDUP: f64 = 4.0;

/// The frames between two steps back while Rewind is held, for snapshots `interval` frames apart: one step every
/// interval / speedup frames, so a sparse history does not rewind in a blur (Mistress's held rewind).
pub fn held_step(interval: u32) -> u32 {
    ((f64::from(interval) / HELD_SPEEDUP).round() as u32).max(1)
}

/// The frames between two snapshots for a game at `hz`.
pub fn interval_for(hz: f64) -> u32 {
    if hz > 0.0 { (hz / SNAPSHOTS_PER_SECOND).round().max(1.0) as u32 } else { 30 }
}

/// Rewind kept for a session as Mistress keeps it for every game (`WireSession`): a snapshot every half second of
/// console time, the history's budget the runtime's own, each snapshot with its picture.
pub fn keep(runtime: &emusen_crystal_client::Runtime, session: u32) -> emusen_crystal_client::Result<u32> {
    let interval = interval_for(runtime.session_info(session)?.frame_rate_hz);
    runtime.rewind_set(session, true, interval, 0, PICTURE_WIDTH).map(|()| interval)
}

/// One moment of the reel: its frame and how far back it is; the present is `now`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub frame: u64,
    pub seconds_back: f64,
    pub now: bool,
}

impl Mark {
    /// How the moment is named on the rows and under the Rewind row's pictures.
    pub fn label(&self) -> String {
        if self.now { "Now".to_string() } else { ago(self.seconds_back) }
    }

    /// How the moment is named under its picture in the strip.
    pub fn short(&self) -> String {
        if self.now {
            "Now".to_string()
        } else if self.seconds_back < 10.0 {
            format!("{} s", tenths(self.seconds_back))
        } else {
            format!("{} s", self.seconds_back.floor())
        }
    }
}

/// So many seconds back, worded: "Now", "1.5 s ago", "28 s ago".
pub fn ago(seconds: f64) -> String {
    if seconds < 0.05 {
        "Now".to_string()
    } else if seconds < 10.0 {
        format!("{} s ago", tenths(seconds))
    } else {
        format!("{} s ago", seconds.floor())
    }
}

/// A number to a tenth, its ".0" dropped, as C#'s "0.#" writes it.
fn tenths(seconds: f64) -> String {
    let t = (seconds * 10.0).round() / 10.0;
    if t.fract() == 0.0 { format!("{t:.0}") } else { format!("{t:.1}") }
}

/// The present and the held moments with pictures before it, newest first; `held` is the frames of the moments with a
/// picture, `now` the session's frame count.
pub fn marks_of(held: &[u64], now: u64, hz: f64) -> Vec<Mark> {
    let hz = if hz > 0.0 { hz } else { 60.0 };
    let now = held.iter().copied().fold(now, u64::max);
    let mut marks = vec![Mark { frame: now, seconds_back: 0.0, now: true }];
    let mut before: Vec<u64> = held.iter().copied().filter(|&f| f < now).collect();
    before.sort_unstable_by(|a, b| b.cmp(a));
    marks.extend(before.into_iter().map(|f| Mark { frame: f, seconds_back: (now - f) as f64 / hz, now: false }));
    marks
}

/// The strip's stops as indexes of the marks: the present, the moments nearest 1.5, 4, 8 and 12 s back, and the oldest.
pub fn stops_of(marks: &[Mark]) -> Vec<usize> {
    let mut stops = vec![0];
    let Some(oldest) = marks.last() else { return stops };
    for seconds in STOP_SECONDS {
        if seconds >= oldest.seconds_back {
            break;
        }
        let nearest = (1..marks.len()).min_by(|&a, &b| (marks[a].seconds_back - seconds).abs().total_cmp(&(marks[b].seconds_back - seconds).abs()));
        if let Some(nearest) = nearest.filter(|&n| n > stops[stops.len() - 1]) {
            stops.push(nearest);
        }
    }
    if marks.len() - 1 > stops[stops.len() - 1] {
        stops.push(marks.len() - 1);
    }
    stops
}

/// The reel's state on its page: the marks, their stops, and the one focused.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reel {
    pub marks: Vec<Mark>,
    pub stops: Vec<usize>,
    pub at: usize,
}

impl Reel {
    /// The reel opened on its first stop after the present; none where there is nothing before it.
    pub fn open(marks: Vec<Mark>) -> Option<Reel> {
        if marks.len() < 2 {
            return None;
        }
        let stops = stops_of(&marks);
        let at = stops.get(1).copied().unwrap_or(0);
        Some(Reel { marks, stops, at })
    }

    pub fn focused(&self) -> Option<&Mark> {
        self.marks.get(self.at)
    }

    /// Left (-1) or Right (+1): a press goes to the next stop that way, Right further back; held, one moment at a time.
    pub fn step(&mut self, by: i32, held: bool) {
        let last = self.marks.len().saturating_sub(1);
        if held {
            self.at = (self.at as i64 + by as i64).clamp(0, last as i64) as usize;
        } else if by > 0 {
            self.at = self.stops.iter().copied().find(|&i| i > self.at).unwrap_or(last);
        } else {
            self.at = self.stops.iter().copied().rev().find(|&i| i < self.at).unwrap_or(0);
        }
    }

    /// A shoulder: the nearest moment at least five seconds further that way (+1 back, -1 towards now), else the end.
    pub fn stride(&mut self, back: i32) {
        let Some(from) = self.focused().map(|m| m.seconds_back) else { return };
        let last = self.marks.len() - 1;
        let mut target = if back > 0 { last } else { 0 };
        let mut i = self.at as i64 + back as i64;
        while i >= 0 && i <= last as i64 {
            let s = self.marks[i as usize].seconds_back;
            let apart = (s - from) * back as f64;
            if apart >= STRIDE_SECONDS - SAME_MOMENT {
                target = i as usize;
                break;
            }
            i += back as i64;
        }
        self.at = target;
    }

    /// A trigger: the oldest moment (+1) or the present (-1).
    pub fn end(&mut self, back: i32) {
        self.at = if back > 0 { self.marks.len().saturating_sub(1) } else { 0 };
    }

    /// The strip as shown: the stops, a moment scrubbed to between two of them standing in for the nearer, in order.
    pub fn strip(&self) -> Vec<usize> {
        let mut shown = self.stops.clone();
        if !shown.contains(&self.at) && shown.len() > 1 {
            let nearer = (1..shown.len()).min_by_key(|&i| shown[i].abs_diff(self.at)).unwrap_or(1);
            shown[nearer] = self.at;
            shown.sort_unstable();
        }
        shown
    }

    /// The first row's words: what A does.
    pub fn go_back_words(&self) -> String {
        match self.focused() {
            Some(m) if !m.now => format!("Go back to {}", m.label()),
            _ => "Stay at Now".to_string(),
        }
    }

    /// The pane's sentence under the strip.
    pub fn sentence(&self) -> String {
        match self.focused() {
            Some(m) if !m.now => format!("{}. A goes back there; the moments after it are kept until you play on.", m.label()),
            _ => "Now, where the game is paused. A closes the card and plays on from here.".to_string(),
        }
    }
}

/// The Rewind row's pane caption: what the reel holds and what A does.
pub fn held_words(seconds: f64) -> String {
    let held = if seconds >= 1.0 { format!("{} s available", seconds.floor()) } else { "Under a second available".to_string() };
    format!("{held}. A opens the reel; Left and Right step through it.")
}

/// Picture URL for a moment (`now` or `reel/<frame>`), empty when no picture prefix is set.
pub fn moment_picture(prefix: &str, frame: u64, now: bool) -> String {
    if prefix.is_empty() {
        String::new()
    } else if now {
        format!("{prefix}now")
    } else {
        format!("{prefix}reel/{frame}")
    }
}

/// Dedicated Eclipse Rewind preview window state, chronological oldest (0) to Now (last).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RewindWindow {
    pub marks: Vec<Mark>,
    pub at: usize,
    pub holding: bool,
}

impl RewindWindow {
    /// Opens the preview window one snapshot before Now; returns None when fewer than two moments exist.
    pub fn open(held: &[u64], now: u64, hz: f64) -> Option<Self> {
        let mut marks = marks_of(held, now, hz);
        if marks.len() < 2 {
            return None;
        }
        marks.reverse();
        let at = marks.len().saturating_sub(2);
        Some(RewindWindow { marks, at, holding: false })
    }

    pub fn focused(&self) -> Option<&Mark> {
        self.marks.get(self.at)
    }

    /// Steps backward (-1 older) or forward (+1 newer) along the timeline.
    pub fn step(&mut self, delta: i32, holding: bool) {
        let last = self.marks.len().saturating_sub(1);
        self.at = (self.at as i64 + delta as i64).clamp(0, last as i64) as usize;
        self.holding = holding;
    }

    /// Strides by +/- 5 seconds (shoulder) or jumps to oldest/Now (trigger).
    pub fn stride(&mut self, delta: i32, to_end: bool) {
        if self.marks.is_empty() {
            return;
        }
        let last = self.marks.len() - 1;
        if to_end {
            self.at = if delta > 0 { last } else { 0 };
            return;
        }
        let Some(from) = self.focused().map(|m| m.seconds_back) else { return };
        let dir = if delta >= 0 { 1i64 } else { -1i64 };
        let mut target = if dir > 0 { last } else { 0 };
        let mut i = self.at as i64 + dir;
        while i >= 0 && i <= last as i64 {
            let s = self.marks[i as usize].seconds_back;
            let apart = if dir < 0 { s - from } else { from - s };
            if apart >= STRIDE_SECONDS - SAME_MOMENT {
                target = i as usize;
                break;
            }
            i += dir;
        }
        self.at = target;
    }

    pub fn select(&mut self, index: usize) {
        if !self.marks.is_empty() {
            self.at = index.min(self.marks.len() - 1);
        }
        self.holding = false;
    }

    pub fn set_holding(&mut self, holding: bool) {
        self.holding = holding;
    }

    /// Selected historical frame to rewind to, or None when positioned at Now.
    pub fn selected_frame(&self) -> Option<u64> {
        self.focused().filter(|m| !m.now).map(|m| m.frame)
    }

    /// Filmstrip indices (up to 16 evenly sampled across oldest..Now).
    pub fn filmstrip_indices(&self) -> Vec<usize> {
        let len = self.marks.len();
        if len <= 16 {
            return (0..len).collect();
        }
        let last = len - 1;
        let mut out: Vec<usize> = (0..16).map(|i| (i * last) / 15).collect();
        out.dedup();
        out
    }

    /// Plain-data view model for `RewindWindowEclipse.qml`.
    pub fn to_json(&self, pictures: &str, game_title: &str, hz: f64) -> serde_json::Value {
        let Some(cur) = self.focused() else {
            return serde_json::json!({ "open": false });
        };
        let hz = if hz > 0.0 { hz } else { 60.0 };
        let total_secs = self.marks.first().map_or(0.0, |m| m.seconds_back);
        let interval_ms = (1000.0 / SNAPSHOTS_PER_SECOND).round() as u32;
        let buffer_summary = format!(
            "{} s Buffered · {} Snapshots · {} ms Interval",
            tenths(total_secs),
            crate::words::grouped(self.marks.len()),
            interval_ms
        );
        let prev = self.at.checked_sub(1).and_then(|i| self.marks.get(i));
        let next = self.marks.get(self.at + 1);
        let strip_indices = self.filmstrip_indices();
        let active_thumb = strip_indices.iter().copied().min_by_key(|&idx| idx.abs_diff(self.at)).unwrap_or(self.at);
        let strip_len = strip_indices.len();
        let filmstrip: Vec<serde_json::Value> = strip_indices
            .into_iter()
            .enumerate()
            .filter_map(|(pos, idx)| {
                self.marks.get(idx).map(|m| {
                    let milestone = strip_len >= 4 && (pos == 0 || pos == strip_len / 2 || pos + 2 == strip_len);
                    serde_json::json!({
                        "index": idx,
                        "frame": m.frame,
                        "label": if m.now { "Now".to_string() } else { format!("-{}", m.short()) },
                        "picture": moment_picture(pictures, m.frame, m.now),
                        "active": idx == active_thumb,
                        "milestone": milestone,
                    })
                })
            })
            .collect();
        let _ = hz;
        let cur_time = if cur.now { "Now".to_string() } else { format!("-{}", cur.short()) };
        let state_index_badge = format!("State {} / {}", self.at + 1, self.marks.len());
        let state_badge = format!("{state_index_badge} · {cur_time} · Frame {}", crate::words::grouped(cur.frame as usize));
        let hud_line = format!("{cur_time} · Frame {}", crate::words::grouped(cur.frame as usize));
        let window_title = if game_title.is_empty() { "Rewind".to_string() } else { format!("{game_title} · Rewind") };
        serde_json::json!({
            "open": true,
            "heading": "Rewind",
            "windowTitle": window_title,
            "gameTitle": game_title,
            "bufferSummary": buffer_summary,
            "modeLabel": if self.holding { "● REWINDING" } else { "PAUSED AT STATE" },
            "stateBadge": state_badge,
            "stateIndexBadge": state_index_badge,
            "hudLine": hud_line,
            "holding": self.holding,
            "count": self.marks.len(),
            "at": self.at,
            "canBack": prev.is_some(),
            "canForward": next.is_some(),
            "isNow": cur.now,
            "selectedFrame": cur.frame,
            "timeBadge": if cur.now { "LIVE · Now".to_string() } else { cur_time.clone() },
            "frameBadge": state_index_badge,
            "mainPicture": moment_picture(pictures, cur.frame, cur.now),
            "prevAvailable": prev.is_some(),
            "prevLabel": prev.map_or_else(|| "Buffer Start".to_string(), |m| format!("-{}", m.short())),
            "prevPicture": prev.map_or_else(String::new, |m| moment_picture(pictures, m.frame, m.now)),
            "nextAvailable": next.is_some(),
            "nextLabel": next.map_or_else(|| "Buffer End".to_string(), |m| if m.now { "Now".to_string() } else { format!("-{}", m.short()) }),
            "nextPicture": next.map_or_else(String::new, |m| moment_picture(pictures, m.frame, m.now)),
            "oldestLabel": self.marks.first().map_or_else(String::new, |m| format!("-{} (Oldest)", m.short())),
            "newestLabel": "Now (Latest)",
            "filmstrip": filmstrip,
            "labels": {
                "prevTag": "◀ EARLIER STATE",
                "nextTag": "LATER STATE ▶",
                "holdRewind": "◀◀ Hold to Rewind",
                "stepBack": "◀ -1 State",
                "stepForward": "+1 State ▶",
                "saveSlot": "Save State to Slot…",
                "back": "Back to Pause",
                "commit": if cur.now { "Resume From Now".to_string() } else { format!("Resume From {cur_time}") },
                "hintBar": "[←/→ or LB/RB] Scrub",
                "noPicture": "No Preview",
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewind_window_orders_oldest_to_now_and_navigates() {
        let mut rw = RewindWindow::open(&[60, 120, 180], 240, 60.0).expect("window");
        assert_eq!(rw.marks.len(), 4);
        assert_eq!(rw.marks[0].frame, 60);
        assert_eq!(rw.marks[3].frame, 240);
        assert!(rw.marks[3].now);
        assert_eq!(rw.at, 2);
        assert_eq!(rw.selected_frame(), Some(180));
        rw.step(-1, true);
        assert_eq!(rw.at, 1);
        assert!(rw.holding);
        rw.stride(1, true);
        assert_eq!(rw.at, 3);
        assert_eq!(rw.selected_frame(), None);
        rw.select(0);
        assert_eq!(rw.selected_frame(), Some(60));
    }
}
