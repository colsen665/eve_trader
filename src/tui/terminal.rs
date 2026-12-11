//! The view in a terminal, natively: the terminal setup, the loop that draws and reads keys, the
//! panic hook, and Ctrl-C from outside. The UI runs on a blocking thread, and what it asks for runs
//! as tasks on the async runtime, which report back over a channel.

use super::act;
use super::app::{Action, App};
use super::session::{Event, Message, Session};
use super::ui;
use super::waypoint::Login;
use crate::engine::{Engine, Logins};
use crate::esi::unix_now;
use crate::favorites;
use crate::options::Settings;
use crate::paths::Paths;
use crate::presets::{self, Preset};
use crate::saved;
use crate::static_data::StaticData;
use crate::text_store::FileStore;
use crate::{EsiClient, EsiConfig};
use crossterm::event::{self, Event as TermEvent};
use ratatui::DefaultTerminal;
use std::io;
use std::path::Path;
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

/// Shows the view until the user quits. What is in `given` goes over the `preset`, if one is
/// given, and that over the settings of last time.
pub async fn run(
    statics: StaticData,
    config: EsiConfig,
    paths: &Paths,
    given: Settings,
    preset: Option<Preset>,
) -> io::Result<()> {
    let app = opening(&statics, &paths.config, given, preset.as_ref());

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
    // One set of sessions for the waypoints and the scans that read assets (ADR 0037).
    let logins = Arc::new(crate::sso::SavedLogins::new(paths.clone()));
    let engine = Engine::new(statics, Arc::new(client), &paths.data)
        .with_logins(Logins::Saved(logins.clone()));
    let session = Session::new(Arc::new(engine), paths.config.clone(), sender)
        .with_login(Login::Files(logins));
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

/// The view before its first frame: what is kept in `config`, with the `preset`'s fields over the
/// saved settings and the options `given` over both, and the presets and favorites kept.
fn opening(statics: &StaticData, config: &Path, given: Settings, preset: Option<&Preset>) -> App {
    let saved = saved::load(config, statics);
    let kept = favorites::load_from(&FileStore::new(config));
    let presets = presets::load(config);
    let settings = presets::starting(given, preset, &saved.settings);
    let notes = presets.note.into_iter().collect();
    let mut app = App::opened(settings, saved.note, kept, notes);
    app.presets = presets.presets;
    app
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
    session.quit();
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::esi::cache::scratch_dir;
    use crate::graph::tests::world;
    use crate::options::Field;

    #[test]
    fn the_view_opens_on_the_command_line_over_the_preset_over_the_saved_settings() {
        let dir = scratch_dir("terminal_opening");
        std::fs::create_dir_all(&dir).unwrap();
        let statics = world(&[(1, 0.9, 1)], &[]);
        std::fs::write(
            dir.join("settings.json"),
            r#"{"from": "S1", "budget": "2B", "depth": "30", "cargo": "10k"}"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("presets.json"),
            r#"{"presets": [{"name": "A", "fields": {"to": "R1", "cargo": "60k", "budget": ""}},
                            {"name": "B", "fields": {"cargo": 5}}]}"#,
        )
        .unwrap();
        let preset = presets::load(&dir).presets.named("A").cloned();
        assert!(preset.is_some());
        let mut given = Settings::default();
        given.set(Field::MaxJumps, Some("4"));
        let app = opening(&statics, &dir, given.clone(), preset.as_ref());
        let form = app.form.as_ref().unwrap();
        // The preset's field is over the saved one, an empty one clears a saved value, a field it
        // lacks keeps the saved value, and the option given is over all of them.
        assert_eq!(form.text(Field::Cargo), "60k");
        assert_eq!(form.text(Field::To), "R1");
        assert_eq!(form.text(Field::Budget), "");
        assert_eq!(form.text(Field::From), "S1");
        assert_eq!(form.text(Field::MaxJumps), "4");
        assert_eq!(app.settings.get(Field::Depth), Some("30"));
        given.set(Field::Cargo, Some("1k"));
        let over = opening(&statics, &dir, given.clone(), preset.as_ref());
        assert_eq!(over.form.as_ref().unwrap().text(Field::Cargo), "1k");
        // The presets are the view's, and the file's wrong value is said in the opening form.
        let names: Vec<&str> = app.presets.iter().map(|it| it.name.as_str()).collect();
        assert_eq!(names, ["A", "B"]);
        assert_eq!(app.presets.named("B").unwrap().value(Field::Cargo), None);
        let note = form.note.as_ref().unwrap();
        assert!(note.contains("'B' has cargo of the wrong type"), "{note}");
        // Without a preset, the saved settings and the options only.
        let plain = opening(&statics, &dir, given, None);
        let form = plain.form.as_ref().unwrap();
        assert_eq!(form.text(Field::Cargo), "1k");
        assert_eq!(form.text(Field::To), "");
        assert_eq!(form.text(Field::Budget), "2B");
        let _ = std::fs::remove_dir_all(dir);
    }
}
