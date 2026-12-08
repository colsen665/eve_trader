//! The view in a terminal, natively: the terminal setup, the loop that draws and reads keys, the
//! panic hook, and Ctrl-C from outside. The UI runs on a blocking thread, and what it asks for runs
//! as tasks on the async runtime, which report back over a channel.

use super::act;
use super::app::{Action, App};
use super::session::{Event, Message, Session};
use super::ui;
use crate::engine::Engine;
use crate::esi::unix_now;
use crate::favorites;
use crate::options::Settings;
use crate::paths::Paths;
use crate::saved;
use crate::static_data::StaticData;
use crate::text_store::FileStore;
use crate::{EsiClient, EsiConfig};
use crossterm::event::{self, Event as TermEvent};
use ratatui::DefaultTerminal;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc::{self, UnboundedReceiver};

/// How long the loop waits for a key before it draws again.
const TICK: Duration = Duration::from_millis(100);

/// What the first thread to panic said. A panic anywhere ends the view.
static PANIC: Mutex<Option<String>> = Mutex::new(None);

/// Whether the process was asked to stop from outside.
static INTERRUPTED: AtomicBool = AtomicBool::new(false);

/// Shows the view until the user quits. What is in `given` goes over the settings of last time.
pub async fn run(
    statics: StaticData,
    config: EsiConfig,
    paths: &Paths,
    given: Settings,
) -> io::Result<()> {
    let saved = saved::load(&paths.config, &statics);
    let kept = favorites::load_from(&FileStore::new(paths.config.clone()));
    let app = App::opened(given.over(saved.settings), saved.note, kept, Vec::new());

    let (sender, receiver) = mpsc::unbounded_channel();
    let log = sender.clone();
    let client = EsiClient::new(EsiConfig {
        // Standard error is the screen.
        log: Some(Arc::new(move |line| {
            let _ = log.send(Message {
                run: None,
                event: Event::Log(line),
            });
        })),
        ..config
    });
    let engine = Engine::new(statics, Arc::new(client), &paths.data);
    let session = Session::new(Arc::new(engine), paths.config.clone(), sender);
    tokio::spawn(async {
        if tokio::signal::ctrl_c().await.is_ok() {
            INTERRUPTED.store(true, Ordering::Relaxed);
        }
    });
    // The loop waits for keys, which on a runtime thread would hold up the tasks.
    tokio::task::spawn_blocking(move || show(app, session, receiver))
        .await
        .map_err(io::Error::other)?
}

/// Sets the terminal up, runs the loop, and gives the terminal back whatever happens.
fn show(
    mut app: App,
    mut session: Session,
    mut receiver: UnboundedReceiver<Message>,
) -> io::Result<()> {
    let mut terminal = ratatui::try_init()?;
    // Over the hook that `try_init` set, which restores the terminal and then prints the panic. For
    // a task it is left to the loop, which may be drawing: what is drawn after the terminal is
    // restored lands in the shell.
    let ui = std::thread::current().id();
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Ok(mut said) = PANIC.lock() {
            said.get_or_insert_with(|| info.to_string());
        }
        if std::thread::current().id() == ui {
            hook(info);
        }
    }));
    let result = ui_loop(&mut terminal, &mut app, &mut session, &mut receiver);
    session.stop();
    ratatui::restore();
    drop(std::panic::take_hook());
    result
}

fn ui_loop(
    terminal: &mut DefaultTerminal,
    app: &mut App,
    session: &mut Session,
    receiver: &mut UnboundedReceiver<Message>,
) -> io::Result<()> {
    loop {
        if let Some(said) = PANIC.lock().ok().and_then(|said| said.clone()) {
            return Err(io::Error::other(format!("an internal error: {said}")));
        }
        if INTERRUPTED.load(Ordering::Relaxed) {
            return Ok(());
        }
        session.receive(app, receiver);
        let stats = session.engine.client.stats();
        let mut layout = app.layout;
        terminal.draw(|frame| {
            let info = ui::Info {
                statics: &session.engine.statics,
                stats: &stats,
                orders_budget: session.orders_budget(),
                orders_error_limit: session.orders_error_limit(),
                now: unix_now(),
                page: ui::IN_PAGE,
            };
            layout = ui::draw(frame, app, &info);
        })?;
        app.set_layout(layout);
        if event::poll(TICK)?
            && let TermEvent::Key(key) = event::read()?
        {
            let action = app.on_key(key);
            if action == Action::Quit {
                return Ok(());
            }
            act(terminal.backend_mut(), app, session, action);
        }
    }
}
