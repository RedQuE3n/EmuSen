//! Catalog, browse, session, splash, device, and token feeds pushed into the active theme engine.

use super::{host_overrides, model, qobject, FactsRequest, HomePreview, Section, Shown};
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use emusen_kit_qt::kinds::{Form, Variant};
use emusen_qt_models::game_model::qobject::GameModel;
use emusen_qt_models::library_model::qobject::LibraryModel;
use emusen_qt_models::screens;
use emusen_theme_qt::browse::facts_of;
use emusen_theme_qt::device::DeviceFacts;
use emusen_theme_qt::session::SessionFacts;
use emusen_theme_qt::{host, view};

impl qobject::ThemeFeed {
    /// Safety: `library` is the window's `LibraryModel`, alive as long as the feed.
    pub unsafe fn show_library(mut self: Pin<&mut Self>, library: *mut cxx_qt::QObject) {
        self.as_mut().rust_mut().library = unsafe { model::<LibraryModel>(library) };
        // The library read again: the focused game's facts may have changed with it.
        self.facts_for.borrow_mut().clear();
        self.feed_library();
        // The session's console and the section's words are read from the library too.
        self.feed_session();
        self.feed_browse();
    }

    pub(super) fn feed_library(&self) {
        self.library_gen.set(self.library_gen.get().wrapping_add(1));
        self.browse_key.borrow_mut().take();
        let (Some(library), Some(engine)) = (self.library(), self.engine()) else { return };
        self.library_rev.set(*library.revision());
        let filter = unsafe { self.host.as_ref() }.map(|h| h.media_filter());
        if let Some(mut view) = host::library(engine) {
            view.as_mut().set_url_filter(filter);
            view.as_mut().show_at(library.view(), &library.home_lines().to_string(), self.at());
        }
    }

    /// Safety: `frame` is the host's Home preview video item, or null when inactive.
    pub unsafe fn show_home_preview(mut self: Pin<&mut Self>, frame: *mut qobject::QQuickItem, showing: bool, position: f64, duration: f64) {
        self.as_mut().rust_mut().home_preview = Some(HomePreview { frame, showing, position, duration });
        self.feed_home_preview();
    }

    pub(super) fn feed_home_preview(&self) {
        let Some(preview) = self.home_preview.clone() else { return };
        if let Some(library) = self.engine().and_then(host::library) {
            library.show_preview(preview.frame, preview.showing, preview.position, preview.duration);
        }
    }

    /// Safety: `frame` is the game's picture item, alive while the session runs.
    pub unsafe fn show_session(mut self: Pin<&mut Self>, game: &QString, running: bool, paused_at: f64, frame: *mut qobject::QQuickItem) {
        self.as_mut().rust_mut().session = Some(Shown { game: game.to_string(), running, paused_at, frame });
        self.feed_session();
    }

    pub(super) fn feed_session(&self) {
        let Some(shown) = self.session.clone() else { return };
        let running = shown.running;
        let library = self.library().filter(|_| running);
        let found = library.and_then(|l| l.view().game(&shown.game));
        let facts = SessionFacts {
            has_game: running,
            key: if running { shown.game.clone() } else { String::new() },
            title: library.map(|l| l.title_of(&QString::from(shown.game.as_str())).to_string()).unwrap_or_default(),
            console_id: found.as_ref().map(|g| g.system.clone()).unwrap_or_default(),
            console: found.as_ref().map(|g| g.console.clone()).unwrap_or_default(),
            engine_name: found.as_ref().map(|g| g.engine_name.clone()).unwrap_or_default(),
            libretro: found.as_ref().is_some_and(|g| g.libretro),
            hue: found.as_ref().map_or(-1.0, |g| g.hue),
            paused_since: if running { shown.paused_at as i64 } else { 0 },
            // games.db's seconds played, as the library last read them.
            played: library.and_then(|l| l.view().catalog.plays.iter().find(|(p, _)| *p == shown.game).map(|(_, n)| n.seconds)).unwrap_or(0),
        };
        let Some(mut engine) = self.engine() else { return };
        if let Some(library) = host::library(engine.as_mut()) {
            library.show_suspended(&facts.key);
        }
        if let Some(mut session) = host::session(engine) {
            session.as_mut().show(&facts);
            session.show_frame(if running { shown.frame } else { std::ptr::null_mut() });
        }
    }

    /// Safety: `games` is the window's grid `GameModel`, alive as long as the feed.
    pub unsafe fn show_browse(mut self: Pin<&mut Self>, games: *mut cxx_qt::QObject, section: &QString, searching: bool, typing: bool, list_open: bool) {
        let games = unsafe { model::<GameModel>(games) };
        self.as_mut().rust_mut().section = Some(Section { games, key: section.to_string(), searching, typing, list_open });
        self.feed_browse();
    }

    pub(super) fn feed_browse(&self) {
        let Some(section) = self.section.clone() else { return };
        // Safety: the grid's model is the window's, alive as long as the feed.
        let (Some(games), Some(library)) = (unsafe { section.games.as_ref() }, self.library()) else { return };
        if *library.revision() != self.library_rev.get() {
            self.feed_library();
        }
        let Some(engine) = self.engine() else { return };
        let host_gen = unsafe { self.host.as_ref() }.map_or(-1, |h| *h.generation());
        let open = (section.searching, section.typing, section.list_open);
        let searched = !games.search().is_empty();
        let mut facts = facts_of(library.view(), &section.key, &games.count_line().to_string(), *games.focused(), open, searched);
        let (letters, letter) = games.letters();
        facts.empty_words = games.empty_words().to_owned();
        facts.filter = games.filter_key();
        facts.sort = games.sort_words().to_owned();
        facts.sort_ascending = games.sort_ascending();
        facts.letter = letter;
        facts.genre_filter = games.genre_filter();
        let cache_key = (host_gen, self.library_gen.get(), *games.revision(), section.key.clone(), self.now);
        let rebuild = *self.browse_key.borrow() != Some(cache_key.clone());
        let focused = usize::try_from(*games.focused()).ok().and_then(|i| games.rows().get(i)).map(|g| g.path.clone()).unwrap_or_default();
        if !focused.is_empty() && self.shown_section.to_string() != screens::SECTIONS[0].key {
            *self.in_hand.borrow_mut() = focused.clone();
        }
        self.ask_facts(library, focused);
        if let Some(mut browse) = host::browse(engine) {
            if rebuild {
                let mut rows = view::games(library.view(), games.rows(), self.at());
                view::map_game_urls(&mut rows, &|u| self.thumb_or_url(u));
                let (filters, letters, genres) = (view::filters(games.choices()), view::letters(&letters), view::genres(games.genres()));
                self.rebuilding_browse.set(true);
                browse.as_mut().show_games(rows);
                browse.as_mut().show_listing(filters, letters, genres);
                self.rebuilding_browse.set(false);
                *self.browse_key.borrow_mut() = Some(cache_key);
            }
            browse.show(&facts);
        }
        if let Some(host_mut) = unsafe { self.host.as_mut() } {
            unsafe { Pin::new_unchecked(host_mut) }.sync_warnings();
        }
    }

    /// Reads the focused game's facts on a single coalescing worker thread when the focus moves.
    fn ask_facts(&self, library: &LibraryModel, path: String) {
        if *self.facts_for.borrow() == path {
            return;
        }
        self.facts_for.replace(path.clone());
        let game = library.view().catalog.games.iter().find(|g| g.path == path).cloned();
        let (Some(game), Some(source)) = (game, library.source()) else {
            self.show_facts(emusen_qt_models::library::GameFacts::default());
            return;
        };
        let seconds = emusen_qt_models::library::seconds_played(&library.view().catalog, &path);
        let qt = self.qt_thread();
        let mut req = FactsRequest { source, game, seconds, qt };
        let mut worker = self.facts_worker.borrow_mut();
        if let Some((tx, handle)) = worker.take() {
            match tx.send(req) {
                Ok(()) => {
                    *worker = Some((tx, handle));
                    return;
                }
                Err(std::sync::mpsc::SendError(returned)) => {
                    req = returned;
                    drop(tx);
                    let _ = handle.join();
                }
            }
        }
        // Respawn only on first call or if a stale receiver exited after a failed queue.
        let (send, take) = std::sync::mpsc::channel::<FactsRequest>();
        let handle = emusen_platform_client::diag::spawn_comm("emu-app-work", "app-theme", emusen_platform_client::diag::ThreadRole::UiWorker, move || {
            while let Ok(mut latest) = take.recv() {
                while let Ok(newer) = take.try_recv() {
                    latest = newer;
                }
                let facts = emusen_qt_models::library::facts_of(latest.source.as_ref(), &latest.game, latest.seconds)
                    .unwrap_or_else(|_| emusen_qt_models::library::GameFacts { path: latest.game.path.clone(), ..Default::default() });
                let sent = latest.qt.queue(move |feed| {
                    if *feed.facts_for.borrow() == facts.path {
                        feed.show_facts(facts);
                    }
                });
                if sent.is_err() {
                    break;
                }
            }
        });
        let _ = send.send(req);
        *worker = Some((send, handle));
    }

    fn show_facts(&self, facts: emusen_qt_models::library::GameFacts) {
        if let Some(browse) = self.engine().and_then(host::browse) {
            browse.show_facts(&facts);
        }
    }

    pub(super) fn feed_section(&self) {
        if let Some(library) = self.engine().and_then(host::library) {
            library.show_section(&self.shown_section.to_string());
        }
    }

    pub(super) fn feed_splash(&self) {
        // Safety: the host is the window's, alive as long as the feed it is handed to.
        let Some(generation) = unsafe { self.host.as_ref() }.map(|h| *h.generation()) else { return };
        if self.engine().is_none() {
            return;
        }
        let (at, kept) = self.splash.get();
        let splash = if at == generation && !kept.is_null() {
            kept
        } else {
            // Safety: the engine keeps its singleton alive as long as itself, and a new engine moves the generation.
            let found = self.engine().and_then(host::splash).map_or(std::ptr::null_mut(), |s| unsafe { s.get_unchecked_mut() } as *mut _);
            self.splash.set((generation, found));
            found
        };
        // Safety: as above.
        if let Some(splash) = unsafe { splash.as_mut() } {
            let moonrise = self.splash_moonrise
                || self.library().is_some_and(|l| {
                    l.view().catalog.settings.get("EmuSenSplash").and_then(serde_json::Value::as_str).is_some_and(|s| s.eq_ignore_ascii_case("moonrise"))
                });
            unsafe { Pin::new_unchecked(splash) }.show(self.splash_shown, self.splash_time, self.splash_ease, moonrise);
        }
    }

    pub(super) fn feed_device(&self) {
        let facts = DeviceFacts {
            controllers: self.controllers,
            family: self.family,
            clock: self.clock.to_string(),
            short_time: self.short_time.to_string(),
            battery: self.battery,
            charging: self.charging,
            big_screen: self.big_screen,
            form: if self.big_screen { Form::BigScreen.repr } else { Form::Desktop.repr },
            ..DeviceFacts::default()
        };
        if let Some(device) = self.engine().and_then(host::device) {
            device.show(&facts);
        }
    }

    pub(super) fn feed_words(&self) {
        if let Some(words) = self.engine().and_then(host::words) {
            words.show_now(self.now as f64);
        }
    }

    pub(super) fn feed_motion(&self) {
        if let Some(tokens) = self.engine().and_then(host::kit_tokens) {
            tokens.set_reduced_motion(self.reduced_motion);
        }
    }

    pub(super) fn feed_swap(&self) {
        if let Some(router) = self.engine().and_then(host::pad_router) {
            router.set_swap_accept_back(self.swap);
        }
    }

    /// The theme's own tokens on its engine's; `ThemeStyle` sets the chosen theme's on the program's engine by the same call.
    pub(super) fn feed_tokens(&self) {
        let overrides = host_overrides(self.host, self.big_screen);
        let form = if self.big_screen { Form::BigScreen } else { Form::Desktop };
        let variant = if self.variant == Variant::Light.repr { Variant::Light } else { Variant::Dark };
        if let Some(mut tokens) = self.engine().and_then(host::kit_tokens) {
            tokens.as_mut().set_form(form);
            tokens.as_mut().set_variant(variant);
            tokens.set_tone(self.tone.clone());
        }
        if let Some(engine) = self.engine() {
            host::set_token_overrides(engine, &overrides);
        }
    }
}
