//! Coalesced surface feeds (Settings, Game Page, Desktop Workspace, Themes, Tools, Collections, Live Session) and thumbnail proxying.

use super::{model, qobj_model, qobject};
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QList, QString, QStringList};
use emusen_qt_models::collections_eclipse::qobject::CollectionsEclipseModel;
use emusen_qt_models::desktop::qobject::DesktopModel;
use emusen_qt_models::game_page_model::qobject::GamePageModel;
use emusen_qt_models::session_model::qobject::SessionModel;
use emusen_qt_models::settings_model::qobject::SettingsModel;
use emusen_qt_models::themes_model::qobject::ThemesModel;
use emusen_qt_models::tools_hub::qobject::ToolsHubModel;
use emusen_theme_host::host::qobject::Role;
use emusen_theme_qt::page::{action_rows, board_row_rows, card_rows, content_rows, media_tile_rows, pill_rows, PageFacts};
use emusen_theme_qt::{collections, host, session as theme_session, themes as theme_themes, tools as theme_tools, view, workspace};

impl qobject::ThemeFeed {
    /// Safety: `settings` is the window's `SettingsModel`, alive as long as the feed.
    pub unsafe fn show_settings(mut self: Pin<&mut Self>, settings: *mut cxx_qt::QObject) {
        self.as_mut().rust_mut().settings = unsafe { model::<SettingsModel>(settings) } as *mut SettingsModel;
        if self.settings_queued {
            return;
        }
        self.as_mut().rust_mut().settings_queued = true;
        // Fed once the model has finished telling its change, never from inside a call of the model's.
        let queued = self.qt_thread().queue(|mut feed| {
            feed.as_mut().rust_mut().settings_queued = false;
            feed.feed_settings();
        });
        if queued.is_err() {
            // A queue refused (cxx-qt's ThreadingQueueError) feeds at once, so no change is lost.
            self.as_mut().rust_mut().settings_queued = false;
            self.feed_settings();
        }
    }

    pub(super) fn feed_settings(&self) {
        // Safety: the model is the window's, alive as long as the feed.
        let Some(settings) = (unsafe { self.settings.as_ref() }) else { return };
        if !self.draws(Role::Settings) && !self.draws(Role::DesktopSettings) {
            return;
        }
        let mut facts = match emusen_theme_qt::settings::facts_of(settings.view(), settings.shown_rows(), *settings.focused()) {
            Ok(facts) => facts,
            Err(why) => {
                eprintln!("theme feed: Settings not shown to the theme: {why}");
                return;
            }
        };
        if !self.big_screen {
            if let Some(desktop) = unsafe { self.desktop.as_ref() } {
                facts.filter = desktop.settings_filter().to_string();
                facts.modified_only = *desktop.settings_modified_only();
                facts.tool_index = *desktop.settings_tool_index();
                facts.can_back = !settings.trail().is_empty() || facts.tool_index >= 0;
            }
        }
        if let Some(view) = self.engine().and_then(host::settings) {
            view.show(&facts);
        }
    }

    /// Safety: `desktop` is the window's `DesktopModel`, alive as long as the feed.
    pub unsafe fn show_desktop(mut self: Pin<&mut Self>, desktop: *mut cxx_qt::QObject) {
        self.as_mut().rust_mut().desktop = unsafe { qobj_model::<DesktopModel>(desktop) };
        if self.desktop_queued {
            return;
        }
        self.as_mut().rust_mut().desktop_queued = true;
        let queued = self.qt_thread().queue(|mut feed| {
            feed.as_mut().rust_mut().desktop_queued = false;
            feed.feed_desktop();
            feed.feed_session_live();
            feed.feed_settings();
        });
        if queued.is_err() {
            self.as_mut().rust_mut().desktop_queued = false;
            self.feed_desktop();
            self.feed_session_live();
            self.feed_settings();
        }
    }

    pub(super) fn feed_desktop(&self) {
        if !self.draws_any_desktop() {
            return;
        }
        let Some(desktop) = (unsafe { self.desktop.as_ref() }) else { return };
        let Some(engine) = self.engine() else { return };
        let ws = desktop.workspace_data();
        let facts = workspace::facts_of(&ws, desktop.state(), *desktop.full_screen(), &|u| self.thumb_or_url(u));
        if let Some(view) = host::workspace(engine) {
            view.show(&facts);
        }
    }

    /// Safety: `themes` is a `ThemesModel`, alive as long as the feed.
    pub unsafe fn show_themes(mut self: Pin<&mut Self>, themes: *mut cxx_qt::QObject) {
        self.as_mut().rust_mut().themes_model = unsafe { model::<ThemesModel>(themes) } as *mut ThemesModel;
        if self.themes_queued {
            return;
        }
        self.as_mut().rust_mut().themes_queued = true;
        let queued = self.qt_thread().queue(|mut feed| {
            feed.as_mut().rust_mut().themes_queued = false;
            feed.feed_themes();
        });
        if queued.is_err() {
            self.as_mut().rust_mut().themes_queued = false;
            self.feed_themes();
        }
    }

    pub(super) fn feed_themes(&self) {
        if !self.draws_any_desktop() {
            return;
        }
        let Some(themes) = (unsafe { self.themes_model.as_ref() }) else { return };
        let Some(engine) = self.engine() else { return };
        let snap = themes.snapshot();
        let facts = theme_themes::facts_of(&snap, &|u| self.thumb_or_url(u));
        if let Some(view) = host::themes(engine) {
            view.show(&facts);
        }
    }

    /// Safety: `tools` is a `ToolsHubModel`, alive as long as the feed.
    pub unsafe fn show_tools(mut self: Pin<&mut Self>, tools: *mut cxx_qt::QObject) {
        self.as_mut().rust_mut().tools_hub = unsafe { qobj_model::<ToolsHubModel>(tools) };
        if self.tools_queued {
            return;
        }
        self.as_mut().rust_mut().tools_queued = true;
        let queued = self.qt_thread().queue(|mut feed| {
            feed.as_mut().rust_mut().tools_queued = false;
            feed.feed_tools();
        });
        if queued.is_err() {
            self.as_mut().rust_mut().tools_queued = false;
            self.feed_tools();
        }
    }

    pub(super) fn feed_tools(&self) {
        if !self.draws_any_desktop() {
            return;
        }
        let Some(tools) = (unsafe { self.tools_hub.as_ref() }) else { return };
        let Some(engine) = self.engine() else { return };
        let snap = tools.snapshot();
        let facts = theme_tools::facts_of(&snap);
        if let Some(view) = host::tools(engine) {
            view.show(&facts);
        }
    }

    /// Safety: `collections` is a `CollectionsEclipseModel`, alive as long as the feed.
    pub unsafe fn show_collections(mut self: Pin<&mut Self>, collections_ptr: *mut cxx_qt::QObject) {
        self.as_mut().rust_mut().collections_model = unsafe { qobj_model::<CollectionsEclipseModel>(collections_ptr) };
        if self.collections_queued {
            return;
        }
        self.as_mut().rust_mut().collections_queued = true;
        let queued = self.qt_thread().queue(|mut feed| {
            feed.as_mut().rust_mut().collections_queued = false;
            feed.feed_collections();
        });
        if queued.is_err() {
            self.as_mut().rust_mut().collections_queued = false;
            self.feed_collections();
        }
    }

    pub(super) fn feed_collections(&self) {
        if !self.draws_any_desktop() {
            return;
        }
        let Some(col) = (unsafe { self.collections_model.as_ref() }) else { return };
        let Some(engine) = self.engine() else { return };
        let snap = col.snapshot();
        let facts = collections::facts_of(&snap);
        if let Some(view) = host::collections(engine) {
            view.show(&facts);
        }
    }

    /// Safety: `session` is the window's `SessionModel`, alive as long as the feed.
    pub unsafe fn show_session_live(mut self: Pin<&mut Self>, session_ptr: *mut cxx_qt::QObject) {
        self.as_mut().rust_mut().session_model = unsafe { qobj_model::<SessionModel>(session_ptr) };
        if self.session_live_queued {
            return;
        }
        self.as_mut().rust_mut().session_live_queued = true;
        let queued = self.qt_thread().queue(|mut feed| {
            feed.as_mut().rust_mut().session_live_queued = false;
            feed.feed_session_live();
        });
        if queued.is_err() {
            self.as_mut().rust_mut().session_live_queued = false;
            self.feed_session_live();
        }
    }

    fn ensure_session_pictures_on_engine(&self) {
        let host_gen = unsafe { self.host.as_ref() }.map_or(-1, |h| *h.generation());
        if host_gen < 0 || self.pictures_served_gen.get() == host_gen {
            return;
        }
        let Some(sm) = (unsafe { self.session_model.as_ref() }) else { return };
        let Some(engine) = self.engine() else { return };
        if sm.serve_pictures_on(&*engine) {
            self.pictures_served_gen.set(host_gen);
        }
    }

    pub(super) fn feed_session_live(&self) {
        self.ensure_session_pictures_on_engine();
        if !self.draws_any_desktop() {
            return;
        }
        let Some(sm) = (unsafe { self.session_model.as_ref() }) else { return };
        let Some(engine) = self.engine() else { return };
        let play = unsafe { self.desktop.as_ref() }.map_or_else(Default::default, |d| d.playing_data());
        let resume = (
            *sm.resume_asked(),
            sm.resume_subject().to_string(),
            sm.resume_picture().to_string(),
            sm.resume_when().to_string(),
            sm.resume_console().to_string(),
            sm.resume_core().to_string(),
            *sm.resume_planet(),
        );
        let facts = theme_session::live_facts_of(
            &play,
            *sm.sound_volume(),
            (resume.0, &resume.1, &resume.2, &resume.3, &resume.4, &resume.5, resume.6),
            &|u| self.thumb_or_url(u),
        );
        if let Some(view) = host::session(engine) {
            view.show_live(&facts);
        }
    }

    /// Safety: `page` is the window's `GamePageModel`, alive as long as the feed.
    pub unsafe fn show_page(mut self: Pin<&mut Self>, page: *mut cxx_qt::QObject) {
        self.as_mut().rust_mut().page = unsafe { model::<GamePageModel>(page) } as *mut GamePageModel;
        self.queue_page();
    }

    /// As Settings: fed once the model has finished telling its change, at once where the queue is refused.
    fn queue_page(mut self: Pin<&mut Self>) {
        if self.page_queued {
            return;
        }
        self.as_mut().rust_mut().page_queued = true;
        let queued = self.qt_thread().queue(|mut feed| {
            feed.as_mut().rust_mut().page_queued = false;
            feed.feed_page();
        });
        if queued.is_err() {
            self.as_mut().rust_mut().page_queued = false;
            self.feed_page();
        }
    }

    pub(super) fn feed_page(&self) {
        // Safety: the model is the window's, alive as long as the feed.
        let Some(page) = (unsafe { self.page.as_ref() }) else { return };
        if !self.draws(Role::Game) {
            return;
        }
        let text = |t: &QString| t.to_string();
        let words = |l: &QStringList| QList::<QString>::from(l).iter().map(|w| w.to_string()).collect::<Vec<_>>();
        let (row_sentence, row_place) = page.board_aside();
        let (crop_picture, crop_ratios, crop_edge) = page.crop_preview();
        let page_cards = page.cards();
        let state_count = page_cards.iter().filter(|c| c.key != emusen_qt_models::game_page::EMPTY_CARD).count() as i32;
        let (disc_count, patched) = self
            .library()
            .and_then(|l| l.view().game(page.game_key()))
            .map_or((1, false), |g| (g.disc_count.max(1) as i32, g.patched));
        let mut cards = card_rows(&page_cards);
        // ThemeRows `cards` places `picture` at column 3 (page::PAGE_CARD_ROLES).
        for row in &mut cards {
            if let Some(view::Cell::Text(u)) = row.get_mut(3) {
                *u = self.thumb_or_url(std::mem::take(u));
            }
        }
        let mut media_tiles = media_tile_rows(&page.media_cards());
        // ThemeRows `mediaTiles` places `picture` at column 2 (page::PAGE_MEDIA_TILE_ROLES).
        for row in &mut media_tiles {
            if let Some(view::Cell::Text(u)) = row.get_mut(2) {
                *u = self.thumb_or_url(std::mem::take(u));
            }
        }
        let mut rows = content_rows(page.shown_items());
        // ThemeRows `rows` places `picture` at column 4 (page::PAGE_ROW_ROLES).
        for row in &mut rows {
            if let Some(view::Cell::Text(u)) = row.get_mut(4) {
                *u = self.thumb_or_url(std::mem::take(u));
            }
        }
        let view_kind = *page.view_kind();
        let view_source = if view_kind == 0 { self.thumb_or_url(text(page.view_source())) } else { text(page.view_source()) };
        let facts = PageFacts {
            ready: *page.ready(),
            key: page.game_key().to_owned(),
            title: text(page.title()),
            facts: text(page.facts()),
            cover: self.thumb_or_url(text(page.cover())),
            hero: self.thumb_or_url(text(page.hero())),
            clip: text(page.clip()),
            actions: action_rows(&page.shown_actions()),
            sections: words(page.sections()),
            section: *page.section(),
            shows: *page.shows(),
            words: text(page.words()),
            picture: self.thumb_or_url(text(page.picture())),
            rows,
            cover_art: *page.cover_art(),
            focused: page.focused(),
            help: emusen_theme_qt::help::kind_of(page.help_screen()).map_or(-1, |k| k.repr),
            asking: *page.asking(),
            question_title: text(page.question_title()),
            question_sentences: words(page.question_sentences()),
            question_choices: words(page.question_choices()),
            question_back: *page.question_back(),
            tabs: page.tabs(),
            tab: page.tab(),
            kicker: page.kicker(),
            line: page.line(),
            pills: pill_rows(&page.pills()),
            cards,
            note: page.cards_note().to_owned(),
            trail: page.trail(),
            trail_section: "consoles".to_owned(),
            console: page.console().to_owned(),
            board_help: page.board_help_screen().and_then(emusen_theme_qt::help::kind_of).map_or(-1, |k| k.repr),
            has_description: page.has_description(),
            board_rows: board_row_rows(&page.board_rows()),
            row_sentence,
            row_place,
            defaultable: page.defaultable(),
            media_tiles,
            media_note: page.media_note().to_owned(),
            coverable: page.coverable(),
            subpage: page.subpage() as i32,
            subpage_title: page.subpage_title().to_owned(),
            subpage_subtitle: page.subpage_subtitle(),
            view_kind,
            view_source,
            view_manual: text(page.view_manual()),
            view_caption: page.board_view_caption(),
            view_page: *page.view_page(),
            view_zoom: *page.view_zoom(),
            view_pan_x: *page.view_pan_x(),
            view_pan_y: *page.view_pan_y(),
            crop_picture: self.thumb_or_url(crop_picture),
            crop_left: crop_ratios[0],
            crop_right: crop_ratios[1],
            crop_top: crop_ratios[2],
            crop_bottom: crop_ratios[3],
            crop_edge,
            state_count,
            disc_count,
            patched,
        };
        if let Some(view) = self.engine().and_then(host::page) {
            view.show(&facts);
        }
        if let Some(host_mut) = unsafe { self.host.as_mut() } {
            unsafe { Pin::new_unchecked(host_mut) }.sync_warnings();
        }
    }
}

pub(super) fn proxy_thumb_url(host: Option<&qobject::ThemeHost>, url: String) -> String {
    if url.is_empty() || url.starts_with("qrc:") || url.starts_with("image:") {
        return url;
    }
    let Some(host) = host else { return String::new() };
    if host.allows_url(&url) {
        return url;
    }
    host.allow_thumb(&url)
}

#[cfg(test)]
mod tests {
    use super::proxy_thumb_url;

    #[test]
    fn thumb_or_url_rejects_raw_file_urls_without_host() {
        assert_eq!(proxy_thumb_url(None, "file:///home/player/Roms/snes/cover.png".to_owned()), "");
        assert_eq!(proxy_thumb_url(None, "/home/player/Roms/snes/cover.png".to_owned()), "");
        assert_eq!(proxy_thumb_url(None, "image://thumb/42".to_owned()), "image://thumb/42");
        assert_eq!(proxy_thumb_url(None, "qrc:/emusen/icons/pad.svg".to_owned()), "qrc:/emusen/icons/pad.svg");
        assert_eq!(proxy_thumb_url(None, String::new()), "");
    }
}
