/// Filter rail row target addressed by Zone 0 index (`0..12`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterTarget {
    Format(&'static str),
    Compat(&'static str),
    Licence(&'static str),
    Splash(&'static str),
}

pub const FILTER_TARGETS: [FilterTarget; 12] = [
    FilterTarget::Format("all"),
    FilterTarget::Format("qml"),
    FilterTarget::Format("esde"),
    FilterTarget::Compat("all"),
    FilterTarget::Compat("verified"),
    FilterTarget::Compat("compatible"),
    FilterTarget::Compat("experimental"),
    FilterTarget::Licence("all"),
    FilterTarget::Licence("oss"),
    FilterTarget::Licence("nc"),
    FilterTarget::Splash("Eclipse"),
    FilterTarget::Splash("Moonrise"),
];

/// Focusable row kind in Zone 2 (Inspector).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InspectorRowKind {
    PreviewStage,
    PreviewMode,
    Axis { index: usize, editable: bool },
    ActionFullPreview,
    ActionVerify,
    ActionPrimary,
    ActionOpenFolder,
}

/// Direction input for the 3-zone workbench controller state machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavDir {
    Left,
    Right,
    Up,
    Down,
}

/// Action emitted by `WorkbenchNav` for `ThemesModel` to execute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavAction {
    None,
    ZoneChanged,
    SelectCard(usize),
    StepPreviewMode(i32),
    StepAxis(usize, i32),
    StepModalShot(i32),
}

/// Pure 3-zone controller focus & modal state machine for the Eclipse Themes workbench.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkbenchNav {
    pub zone: i32,
    pub filter_idx: i32,
    pub inspector_idx: i32,
    pub modal_open: bool,
    pub modal_shot: usize,
}

impl Default for WorkbenchNav {
    fn default() -> Self {
        Self { zone: 1, filter_idx: 0, inspector_idx: 0, modal_open: false, modal_shot: 0 }
    }
}

impl WorkbenchNav {
    pub fn open_modal(&mut self, shot_count: usize) {
        self.modal_open = true;
        if shot_count == 0 || self.modal_shot >= shot_count {
            self.modal_shot = 0;
        }
    }

    pub fn close_modal(&mut self) {
        self.modal_open = false;
    }

    pub fn step_modal_shot(&mut self, delta: i32, shot_count: usize) {
        if shot_count == 0 {
            self.modal_shot = 0;
            return;
        }
        let n = shot_count as i64;
        self.modal_shot = (self.modal_shot as i64 + i64::from(delta)).rem_euclid(n) as usize;
    }

    pub fn clamp_inspector(&mut self, count: usize) {
        if count == 0 {
            self.inspector_idx = 0;
        } else if self.inspector_idx as usize >= count {
            self.inspector_idx = (count - 1) as i32;
        }
    }

    pub fn filter_target(&self) -> FilterTarget {
        let idx = self.filter_idx.clamp(0, (FILTER_TARGETS.len() - 1) as i32) as usize;
        FILTER_TARGETS[idx]
    }

    pub fn move_dir(&mut self, dir: NavDir, card_idx: usize, card_count: usize, inspector: &[InspectorRowKind], modal_shots: usize) -> NavAction {
        if self.modal_open {
            return match dir {
                NavDir::Left => {
                    self.step_modal_shot(-1, modal_shots);
                    NavAction::StepModalShot(-1)
                }
                NavDir::Right => {
                    self.step_modal_shot(1, modal_shots);
                    NavAction::StepModalShot(1)
                }
                _ => NavAction::None,
            };
        }
        match self.zone {
            0 => match dir {
                NavDir::Up => {
                    if self.filter_idx > 0 {
                        self.filter_idx -= 1;
                        NavAction::ZoneChanged
                    } else {
                        NavAction::None
                    }
                }
                NavDir::Down => {
                    if (self.filter_idx as usize) + 1 < FILTER_TARGETS.len() {
                        self.filter_idx += 1;
                        NavAction::ZoneChanged
                    } else {
                        NavAction::None
                    }
                }
                NavDir::Right => {
                    self.zone = if card_count > 0 { 1 } else { 2 };
                    NavAction::ZoneChanged
                }
                NavDir::Left => NavAction::None,
            },
            1 => {
                if card_count == 0 {
                    return match dir {
                        NavDir::Left => {
                            self.zone = 0;
                            NavAction::ZoneChanged
                        }
                        NavDir::Right => {
                            self.zone = 2;
                            NavAction::ZoneChanged
                        }
                        _ => NavAction::None,
                    };
                }
                let cur = card_idx.min(card_count - 1);
                match dir {
                    NavDir::Left => {
                        if cur % 2 == 1 {
                            NavAction::SelectCard(cur - 1)
                        } else {
                            self.zone = 0;
                            NavAction::ZoneChanged
                        }
                    }
                    NavDir::Right => {
                        if cur % 2 == 0 && cur + 1 < card_count {
                            NavAction::SelectCard(cur + 1)
                        } else {
                            self.zone = 2;
                            self.clamp_inspector(inspector.len());
                            NavAction::ZoneChanged
                        }
                    }
                    NavDir::Up => {
                        let next = if cur >= 2 { cur - 2 } else if cur > 0 { cur - 1 } else { cur };
                        if next != cur { NavAction::SelectCard(next) } else { NavAction::None }
                    }
                    NavDir::Down => {
                        let next = if cur + 2 < card_count { cur + 2 } else if cur + 1 < card_count { cur + 1 } else { cur };
                        if next != cur { NavAction::SelectCard(next) } else { NavAction::None }
                    }
                }
            }
            _ => {
                self.clamp_inspector(inspector.len());
                let row = inspector.get(self.inspector_idx as usize).copied();
                match dir {
                    NavDir::Up => {
                        if self.inspector_idx > 0 {
                            self.inspector_idx -= 1;
                            NavAction::ZoneChanged
                        } else {
                            NavAction::None
                        }
                    }
                    NavDir::Down => {
                        if (self.inspector_idx as usize) + 1 < inspector.len() {
                            self.inspector_idx += 1;
                            NavAction::ZoneChanged
                        } else {
                            NavAction::None
                        }
                    }
                    NavDir::Left => match row {
                        Some(InspectorRowKind::PreviewMode) => NavAction::StepPreviewMode(-1),
                        Some(InspectorRowKind::Axis { index, editable: true }) => NavAction::StepAxis(index, -1),
                        _ => {
                            self.zone = if card_count > 0 { 1 } else { 0 };
                            NavAction::ZoneChanged
                        }
                    },
                    NavDir::Right => match row {
                        Some(InspectorRowKind::PreviewMode) => NavAction::StepPreviewMode(1),
                        Some(InspectorRowKind::Axis { index, editable: true }) => NavAction::StepAxis(index, 1),
                        _ => NavAction::None,
                    },
                }
            }
        }
    }
}
