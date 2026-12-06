use super::jobs::Pending;
use super::qobject;
use crate::game_model::cover_url;
use crate::game_page::{Content, Outcome};
use crate::help_model::shown_screen;
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;

impl qobject::GamePageModel {
    /// What the viewer shows, read again from it: closed where it is none.
    pub(super) fn viewed(mut self: Pin<&mut Self>) {
        // Re-sync until manual page callbacks stop mutating the viewer.
        for _ in 0..4 {
            let before = self.viewer.clone();
            self.as_mut().tell_viewer();
            if self.viewer == before {
                break;
            }
        }
    }

    fn tell_viewer(mut self: Pin<&mut Self>) {
        let shown = self.viewer.as_ref().map(|v| {
            let (kind, source, view) = match v.reading {
                Some(view) => (2, v.manual.clone().unwrap_or_default(), view),
                None => {
                    let entry = v.shown();
                    let clip = entry.is_some_and(|e| e.kind == "video");
                    (i32::from(clip), entry.map(|e| e.source.clone()).unwrap_or_default(), Default::default())
                }
            };
            let cover = self.page.viewer_cover(v).is_some();
            let help = match (v.reading, &v.manual, cover) {
                (Some(_), _, _) => crate::help::Screen::GamePageManual,
                (None, Some(_), false) => crate::help::Screen::GamePageViewerManual,
                (None, Some(_), true) => crate::help::Screen::GamePageViewerManualCover,
                (None, None, false) => crate::help::Screen::GamePageViewer,
                (None, None, true) => crate::help::Screen::GamePageViewerCover,
            };
            (kind, cover_url(&source), cover_url(v.manual.as_deref().unwrap_or("")), self.page.caption(v), view, shown_screen(help))
        });
        let viewing = shown.is_some();
        let (kind, source, manual, caption, view, help) = shown.unwrap_or((0, String::new(), String::new(), String::new(), Default::default(), self.view_help));
        macro_rules! put {
            ($field:ident, $changed:ident, $value:expr) => {{
                let value = $value;
                if self.$field != value {
                    self.as_mut().rust_mut().$field = value;
                    self.as_mut().$changed();
                }
            }};
        }
        // Kept as it was when the viewer closes, so the manual's page going away is not handed an empty file.
        if viewing {
            put!(view_manual, view_manual_changed, QString::from(manual.as_str()));
        }
        put!(view_kind, view_kind_changed, kind);
        put!(view_source, view_source_changed, QString::from(source.as_str()));
        put!(view_caption, view_caption_changed, QString::from(caption.as_str()));
        put!(view_page, view_page_changed, view.page as i32);
        put!(view_zoom, view_zoom_changed, view.zoom as i32);
        put!(view_pan_x, view_pan_x_changed, view.pan.0);
        put!(view_pan_y, view_pan_y_changed, view.pan.1);
        put!(view_help, view_help_changed, help);
        if self.viewing != viewing {
            self.as_mut().rust_mut().viewing = viewing;
            if !viewing {
                self.as_mut().helped();
            }
            self.as_mut().viewing_changed();
            if viewing {
                self.as_mut().helped();
            }
        }
    }

    pub fn view_key(mut self: Pin<&mut Self>, key: i32, modifiers: i32) -> bool {
        use emusen_esde::scene::Key;
        use emusen_kit_core::input::UiButton;
        if self.viewer.is_none() {
            return false;
        }
        // ES-DE's media viewer's buttons (USERGUIDE.md, "Game media viewer"): the triggers to the ends, the shoulders zoom.
        let key = match emusen_kit_qt::qt_keys::press_of(key, modifiers) {
            Some(UiButton::Left) => Key::Left,
            Some(UiButton::Right) => Key::Right,
            Some(UiButton::Up) => Key::Up,
            Some(UiButton::Down) => Key::Down,
            Some(UiButton::First) => Key::First,
            Some(UiButton::Last) => Key::Last,
            Some(UiButton::PageUp) => Key::ZoomOut,
            Some(UiButton::PageDown) => Key::ZoomIn,
            _ => return false,
        };
        let moved = self.as_mut().rust_mut().viewer.as_mut().and_then(|v| v.press(key)) == Some(true);
        if moved {
            self.viewed();
        }
        true
    }

    pub fn view_pages(mut self: Pin<&mut Self>, pages: i32) {
        let changed = self.as_mut().rust_mut().viewer.as_mut().is_some_and(|v| v.set_pages(pages.max(0) as usize));
        if changed {
            self.viewed();
        }
    }

    /// Closed once the press that closed it has been delivered, so the page, given the focus back, does not take it too.
    pub fn view_close(self: Pin<&mut Self>) {
        if self.viewer.is_some() || self.viewing {
            let _ = self.qt_thread().queue(|mut model| {
                model.as_mut().rust_mut().viewer = None;
                model.as_mut().viewed();
                model.as_mut().helped();
                model.returned();
            });
        }
    }

    /// Cover art closed back to Details, the focus on its row's section.
    fn close_cover_art(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().page.back();
        self.as_mut().rust_mut().focus = (None, 0);
        self.as_mut().shown(true);
        self.returned();
    }

    pub fn back(mut self: Pin<&mut Self>) -> bool {
        if self.viewing {
            self.view_close();
            return true;
        }
        if self.page.scraping_pick {
            let seq = self.scrape_search_seq.wrapping_add(1);
            self.as_mut().rust_mut().scrape_search_seq = seq;
            self.as_mut().rust_mut().page.scraping_pick = false;
            self.as_mut().rust_mut().focus = (None, 0);
            if let Some(source) = self.source.clone() {
                let _ = source.scrape_end();
            }
            self.shown(true);
            return true;
        }
        // Cover art closes once its press has been delivered, as the viewer does, so the page under it never hears that B.
        if self.page.covering {
            // A queue refused (cxx-qt's ThreadingQueueError) closes it at once, so the B is never lost.
            if self.qt_thread().queue(|model| model.close_cover_art()).is_err() {
                self.close_cover_art();
            }
            return true;
        }
        // When the theme draws Cheats as a top-level tab, B leaves the game page rather than returning to Options.
        if self.page.cheating && (self.theme_sections & crate::game_page::Tab::Cheats.flag() != 0) {
            self.as_mut().left();
            return false;
        }
        let went = self.as_mut().rust_mut().page.back();
        if went {
            self.as_mut().rust_mut().focus = (None, 0);
            self.shown(true);
        } else {
            self.as_mut().left();
        }
        went
    }

    pub fn typed(mut self: Pin<&mut Self>, kept: bool, words: &QString) {
        let field = self.as_mut().rust_mut().typing_for.take();
        // The keyboard closed once its press has been delivered, as the viewer is.
        if self.typing {
            let _ = self.qt_thread().queue(|mut model| {
                model.as_mut().rust_mut().typing = false;
                model.as_mut().helped();
                model.as_mut().typing_changed();
                model.returned();
            });
        }
        if let (true, Some(field)) = (kept, field) {
            let words = words.to_string();
            if field == crate::game_page::SCRAPE_QUERY {
                let trimmed = words.trim().to_owned();
                if !trimmed.is_empty() && self.page.scraping_pick {
                    self.as_mut().rust_mut().page.scrape_query = trimmed;
                    self.start_scrape_search();
                }
                return;
            }
            if crate::display::Edge::by_key(field).is_some() {
                let outcome = self.page.typed_board_crop(field, &words);
                self.outcome(outcome);
                return;
            }
            // Words left empty put back what was scraped, as the editor's Clear on one field does.
            let value = Some(words.trim().to_owned()).filter(|w| !w.is_empty());
            self.outcome(Outcome::Changed(crate::game_page::Change::Edit(field, value)));
        }
    }

    pub fn act(self: Pin<&mut Self>, index: i32) -> bool {
        let outcome = self.page.act_pill(index);
        self.did(outcome)
    }

    pub fn step_action(mut self: Pin<&mut Self>, index: i32, by: i32) -> bool {
        let stepped = self.as_mut().rust_mut().page.step_action(index.max(0) as usize, by);
        if stepped {
            self.shown(false);
        }
        stepped
    }

    pub fn choose(self: Pin<&mut Self>, index: i32) -> bool {
        let index = index.max(0) as usize;
        if self.page.scraping_pick {
            let matches = match &self.page.scrape_status {
                crate::game_page::ScrapeStatus::Found(list) => list.clone(),
                _ => Vec::new(),
            };
            if let Some(m) = matches.get(index) {
                self.scrape_from_picker(Some(m.pick));
                return true;
            }
            return match index.checked_sub(matches.len()) {
                Some(0) => {
                    let start = self.page.scrape_query.clone();
                    self.outcome(Outcome::Type { field: crate::game_page::SCRAPE_QUERY, title: crate::game_page::SCRAPE_TITLE.to_owned(), start });
                    true
                }
                Some(1) => {
                    self.scrape_from_picker(None);
                    true
                }
                Some(2) => self.back(),
                _ => false,
            };
        }
        if self.page.editing && (self.theme_subpages & crate::game_page::Subpage::Edit.flag() != 0) {
            let outcome = self.page.choose_board_edit(index);
            return self.did(outcome);
        }
        if self.page.cropping && (self.theme_subpages & crate::game_page::Subpage::Crop.flag() != 0) {
            let outcome = self.page.choose_board_crop(index);
            return self.did(outcome);
        }
        let outcome = match self.page.content() {
            Content::Tiles(_) => self.page.choose_tile(index),
            _ => self.page.choose_row(index),
        };
        self.did(outcome)
    }

    pub fn step(mut self: Pin<&mut Self>, index: i32, by: i32) -> bool {
        let index = index.max(0) as usize;
        if self.page.editing && (self.theme_subpages & crate::game_page::Subpage::Edit.flag() != 0) {
            let outcome = self.page.step_board_edit(index, by);
            return self.did(outcome);
        }
        if self.page.cropping && (self.theme_subpages & crate::game_page::Subpage::Crop.flag() != 0) {
            let outcome = self.page.step_board_crop(index, by);
            return self.did(outcome);
        }
        let outcome = self.as_mut().rust_mut().page.step_row(index, by);
        self.did(outcome)
    }

    /// What a press did carried out; whether it did anything.
    fn did(self: Pin<&mut Self>, outcome: Outcome) -> bool {
        let did = !matches!(outcome, Outcome::Nothing);
        self.outcome(outcome);
        did
    }

    pub fn place(&self, index: i32, count: i32) -> QString {
        QString::from(crate::game_page::place(index.max(0) as usize, count.max(0) as usize).as_str())
    }

    pub fn declared(self: Pin<&mut Self>, key: &QString) -> bool {
        match key.to_string().as_str() {
            crate::help::FAVOURITE => self.did(Outcome::Changed(crate::game_page::Change::Favourite)),
            crate::help::RESET => {
                let outcome = if self.page.editing && (self.theme_subpages & crate::game_page::Subpage::Edit.flag() != 0) {
                    self.page.reset_board_edit(self.focus.1)
                } else {
                    self.page.reset(self.focus.1)
                };
                self.did(outcome)
            }
            crate::help::DELETE => {
                let outcome = match self.viewer.as_ref() {
                    Some(v) => self.page.viewer_delete(v),
                    None => self.page.delete_for_now(self.focus.1, self.eclipse),
                };
                self.did(outcome)
            }
            crate::help::DEFAULT => {
                if self.focus.0.is_some() {
                    return false;
                }
                let outcome = self.page.to_default(self.focus.1);
                self.did(outcome)
            }
            crate::help::SET_COVER => {
                let kind = match self.viewer.as_ref() {
                    Some(v) => self.page.viewer_cover(v),
                    None if self.focus.0.is_none() && self.page.tab_drawn() == Some(crate::game_page::Tab::Media) => self.page.media_cover(self.focus.1),
                    None => None,
                };
                match kind {
                    Some(kind) => self.did(Outcome::Changed(crate::game_page::Change::Cover(Some(kind)))),
                    None => false,
                }
            }
            crate::help::ALL_CHEATS => {
                if self.focus.0.is_none() && self.page.tab_drawn() == Some(crate::game_page::Tab::Cheats) {
                    self.passed(key.clone());
                    true
                } else {
                    false
                }
            }
            _ => {
                self.passed(key.clone());
                true
            }
        }
    }

    /// Whether a question was asked to answer.
    pub fn answer(self: Pin<&mut Self>, index: i32) -> bool {
        let asked = self.asking;
        self.telling(|mut model| {
            let pending = model.as_mut().rust_mut().pending.take();
            if model.asking {
                model.as_mut().rust_mut().asking = false;
                model.as_mut().asking_changed();
                model.as_mut().answered();
            }
            match (index, pending) {
                (1, Some(Pending::Change(change))) => model.outcome(Outcome::Changed(change)),
                (1, Some(Pending::Play(state))) => {
                    let path = QString::from(model.file.path.as_str());
                    model.played(path, QString::from(state.as_str()));
                }
                (1, Some(Pending::Stop)) => {
                    if let Some(source) = model.source.clone() {
                        if let Err(why) = source.scrape_cancel() {
                            model.as_mut().said(format!("The scrape could not be stopped: {why}"));
                        }
                    }
                }
                _ => {}
            }
        });
        asked
    }

    pub fn choose_tab(mut self: Pin<&mut Self>, index: i32) -> bool {
        let Ok(index) = usize::try_from(index) else { return false };
        if !self.as_mut().rust_mut().page.choose_tab(index) {
            return false;
        }
        self.as_mut().rust_mut().focus = (None, 0);
        let section = self.page.section as i32;
        self.as_mut().telling(|mut model| {
            if model.section != section {
                model.as_mut().rust_mut().section = section;
                model.as_mut().section_changed();
            }
            model.shown(true);
        });
        true
    }

    /// Eclipse's tabs' words, in the board's order (R-20261116-29).
    pub fn tabs(&self) -> Vec<String> {
        self.page.tabs().iter().map(|t| t.name().to_owned()).collect()
    }

    /// The tab shown, by its place among `tabs`.
    pub fn tab(&self) -> i32 {
        self.page.tab() as i32
    }

    /// The board's line over the title and the line under it.
    pub fn kicker(&self) -> String {
        self.page.kicker()
    }

    pub fn line(&self) -> String {
        self.page.line()
    }

    /// Returns the board pills with their action index and resume tile index, or -1 if none.
    pub fn pills(&self) -> Vec<(crate::game_page::Action, i32, i32)> {
        self.page.placed_pills()
    }

    /// The board's trail and the game's console's id, which its second link opens.
    pub fn trail(&self) -> Vec<String> {
        self.page.trail()
    }

    pub fn console(&self) -> &str {
        self.file.system.as_deref().unwrap_or_default()
    }

    /// The state cards, each line written in the player's zone and clock form; pictures as URLs.
    pub fn cards(&self) -> Vec<crate::game_page::Card> {
        self.page.cards_now().into_iter().map(|c| crate::game_page::Card { picture: cover_url(&c.picture), ..c }).collect()
    }

    /// The words beside the cards where the game has no state.
    pub fn cards_note(&self) -> &'static str {
        self.page.cards_note()
    }

    /// The help as Eclipse's boards word it for the focus; none where they draw none.
    pub fn board_help_screen(&self) -> Option<crate::help::Screen> {
        if let Some(v) = self.viewer.as_ref() {
            return Some(self.page.board_viewer_help(v));
        }
        self.page.board_help(self.focus.0, self.focus.1)
    }

    /// Whether the game has its own description rather than the empty fallback.
    pub fn has_description(&self) -> bool {
        self.page.has_description()
    }

    /// Eclipse's Details, Options, Cheats or deeper page rows.
    pub fn board_rows(&self) -> Vec<crate::game_page::BoardRow> {
        self.page.board_rows()
    }

    /// The focused board item's aside/subtitle sentence and position ("2 of 5").
    pub fn board_aside(&self) -> (String, String) {
        if let Some(v) = self.viewer.as_ref() {
            return (String::new(), self.page.board_viewer_place(v));
        }
        self.page.board_aside(self.focus.0, self.focus.1)
    }

    /// Media Viewer caption in Eclipse's board format.
    pub fn board_view_caption(&self) -> String {
        self.viewer.as_ref().map(|v| self.page.board_caption(v)).unwrap_or_default()
    }

    /// Crop preview URL, edge ratios [L, R, T, B] and focused edge index (-1..3).
    pub fn crop_preview(&self) -> (String, [f64; 4], i32) {
        let (pic, ratios, edge) = self.page.crop_preview(self.focus.1);
        (cover_url(pic), ratios, edge)
    }

    /// Whether X on the focused Options row resets an override back to the console's default.
    pub fn defaultable(&self) -> bool {
        self.focus.0.is_none() && self.page.defaultable(self.focus.1)
    }

    /// The deeper page open if one is, else `Subpage::None`.
    pub fn subpage(&self) -> crate::game_page::Subpage {
        if self.viewing { crate::game_page::Subpage::Viewer } else { self.page.subpage() }
    }

    /// Eclipse's Media tiles, pictures as URLs.
    pub fn media_cards(&self) -> Vec<crate::game_page::Tile> {
        self.page.media_tiles().into_iter().map(|t| crate::game_page::Tile { picture: cover_url(&t.picture), ..t }).collect()
    }

    /// The words shown on Eclipse's Media tab when the game has no media.
    pub fn media_note(&self) -> &'static str {
        self.page.media_note()
    }

    /// Whether X on the focused Media tile sets it as the game's cover.
    pub fn coverable(&self) -> bool {
        self.focus.0.is_none() && self.page.tab_drawn() == Some(crate::game_page::Tab::Media) && self.page.media_cover(self.focus.1).is_some()
    }

    /// The deeper page's heading and subtitle where one is open.
    pub fn subpage_title(&self) -> &'static str {
        self.page.subpage_title()
    }

    pub fn subpage_subtitle(&self) -> String {
        self.page.subpage_subtitle(self.focus.1)
    }

    /// Told while the page tells QML of a change, the focus is kept and applied once the telling has finished (EmuSen_Qt.md §7.8.1).
    pub fn focus(mut self: Pin<&mut Self>, action: i32, content: i32) {
        let focus = (self.page.action_index_of(action), content.max(0) as usize);
        let moved = self.focus != focus;
        self.as_mut().rust_mut().focus = focus;
        if self.telling == 0 {
            self.as_mut().helped();
        }
        if moved {
            self.focus_moved();
        }
    }
}
