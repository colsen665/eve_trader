//! The view in the browser, in place of the terminal loop of `terminal` (ADR 0027).
//!
//! The page (the `web/` crate) owns the screen and the keyboard. It gives each `keydown` to
//! [`View::on_key`], and calls [`View::draw`] from Ratzilla's draw loop, once per animation frame.
//! A frame does what a turn of the terminal loop does before it waits for a key: it takes in what
//! the jobs reported since the last, draws the view with the client's counts, and keeps the layout
//! for the keys. A key does what the terminal loop does with one. There is no thread to block and
//! no tokio runtime, so the jobs run as tasks on the page's event loop (`rt::spawn`).
//!
//! The page has no quit (ADR 0027): the keys that quit the terminal view do nothing, and the
//! browser keeps Ctrl+C.
//!
//! The browser has no file system. The settings, station names, and items of interest are kept in
//! a `TextStore` the page gives: `localStorage` where it can be used, else memory for the visit.
//! Where no settings are kept, the view starts from The Forge to Domain
//! (`Settings::page_default`). A write that fails, as a full `localStorage` does, is said as
//! natively (the settings in the log, the items of interest among a scan's warnings) and does not
//! stop the view. The clipboard is the page's (`clipboard`), and a write it refuses is said in the
//! frame after.

use super::act;
use super::app::App;
use super::clipboard;
use super::keys;
use super::session::{Event, Message, Session};
use super::ui;
use crate::engine::Engine;
use crate::esi::unix_now;
use crate::favorites;
use crate::options::Settings;
use crate::saved;
use crate::static_data::StaticData;
use crate::text_store::SharedTextStore;
use crate::{EsiClient, EsiConfig};
use ratatui::Frame;
use std::io;
use std::sync::Arc;
use tokio::sync::mpsc::{self, UnboundedReceiver};

/// The view's state in the page, and the jobs it has started.
pub struct View {
    app: App,
    session: Session,
    receiver: UnboundedReceiver<Message>,
}

impl View {
    /// The view over `statics`, with a client made from `config`, which says where ESI responses
    /// are kept, and the settings, station names, and items of interest kept in `texts`. The
    /// client's log goes to the view's log, as in the terminal. `notes` are what the page found
    /// before it, such as why it fell back to memory. They go to the log and, after the notes of
    /// the saved settings and favorites, to the opening form's note (`App::opening_notes`).
    // The client and the engine are not `Send` in the browser, where the response store is not, so
    // the `Arc`s only share them on the page's one thread. They are `Arc`s because the engine and
    // the session take them on both targets.
    #[allow(clippy::arc_with_non_send_sync)]
    pub fn new(
        statics: StaticData,
        config: EsiConfig,
        texts: SharedTextStore,
        notes: Vec<String>,
    ) -> Self {
        // What is saved, or where nothing is, or nothing usable, the page's defaults.
        let saved = saved::load_from(&*texts, &statics);
        let settings = if saved.settings == Settings::default() {
            Settings::page_default(&statics)
        } else {
            saved.settings
        };
        let kept = favorites::load_from(&*texts);
        let mut app = App::opened(settings, saved.note, kept, notes);
        // The page keeps no presets, and Ctrl-S and Ctrl-O are the browser's (ADR 0033). The space
        // menu reads this too: its tree and popup have no `p` (ADR 0036).
        app.offers_presets = false;
        // It has no fetch between scans, so nothing for `a` to add (ADR 0030).
        app.offers_found = false;
        // It has no login yet (ADR 0032).
        app.offers_waypoints = false;
        let (sender, receiver) = mpsc::unbounded_channel();
        let log = sender.clone();
        let client = EsiClient::new(EsiConfig {
            log: Some(Arc::new(move |line| {
                let _ = log.send(Message {
                    run: None,
                    event: Event::Log(line),
                });
            })),
            ..config
        });
        let engine = Engine::with_store(statics, Arc::new(client), texts.clone());
        let session = Session::with_store(Arc::new(engine), texts, sender);
        Self {
            app,
            session,
            receiver,
        }
    }

    /// Takes a browser `keydown`, given as its `key` property and its modifier flags, and returns
    /// whether the page should stop the browser's own action for it (`keys::takes_from_browser`).
    /// A key the view has no use for is left to the browser. The page has no quit (ADR 0027):
    /// Esc and `q` where the terminal view quits do nothing, and Ctrl+C is the browser's
    /// (`keys::page_action`).
    pub fn on_key(&mut self, key: &str, ctrl: bool, alt: bool, shift: bool, meta: bool) -> bool {
        let Some(key) = keys::from_dom(key, ctrl, alt, shift, meta) else {
            return false;
        };
        let action = keys::page_action(&mut self.app, key);
        // Nothing is written to `out` in the browser: the clipboard is the page's (`clipboard`).
        act(&mut io::sink(), &mut self.app, &mut self.session, action);
        keys::takes_from_browser(&key)
    }

    /// Takes in what the jobs reported since the last frame, then draws the view.
    pub fn draw(&mut self, frame: &mut Frame) {
        self.session.receive(&mut self.app, &mut self.receiver);
        if let Some(why) = clipboard::take_refusal() {
            self.app.clipboard_refused(why);
        }
        let stats = self.session.engine.client.stats();
        let info = ui::Info {
            statics: &self.session.engine.statics,
            stats: &stats,
            orders_budget: self.session.orders_budget(),
            orders_error_limit: self.session.orders_error_limit(),
            now: unix_now(),
            page: ui::IN_PAGE,
        };
        let layout = ui::draw(frame, &self.app, &info);
        self.app.set_layout(layout);
    }
}
