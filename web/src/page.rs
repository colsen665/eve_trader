//! Starting the view in the page: the static data fetch, the screen (Ratzilla's WebGL2 backend),
//! and the keyboard.

use eve_trader::esi::CacheApiStore;
use eve_trader::esi::cache::{Cache, MemoryStore, SharedStore};
use eve_trader::text_store::{LocalStorage, MemoryTextStore, SharedTextStore};
use eve_trader::tui::web::View;
use eve_trader::{EsiConfig, StaticData};
use ratzilla::backend::webgl2::WebGl2BackendOptions;
use ratzilla::ratatui::Terminal;
use ratzilla::{WebGl2Backend, WebRenderer};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;
use url::Url;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::KeyboardEvent;

/// Where the static data is, relative to the page's address. `extract_static_data` writes it.
const STATIC_DATA: &str = "data/static_data.json";

/// The name of the Cache API cache that keeps ESI responses between visits.
const CACHE_NAME: &str = "eve_trader_esi";

/// The element the view is drawn in (`index.html`).
const SCREEN: &str = "screen";

/// The element that says what the page is doing until the view is drawn, and why it could not
/// start when it cannot (`index.html`).
const STATUS: &str = "status";

/// The banner that says the page has stopped after a panic (`say_stopped`).
const STOPPED: &str = "stopped";

/// How long the static data may take to arrive, its body included, before the page gives up on it.
const FETCH_TIMEOUT: Duration = Duration::from_secs(60);

/// Fetches the static data, then starts the view, or says in the page and the console why it
/// could not.
pub fn main() {
    std::panic::set_hook(Box::new(on_panic));
    wasm_bindgen_futures::spawn_local(async {
        if let Err(reason) = start().await {
            let message = format!("eve_trader could not start: {reason}");
            web_sys::console::error_1(&message.as_str().into());
            say(&message);
        }
    });
}

/// A panic stops the page's code, and the screen keeps its last frame. The hook writes the panic to
/// the console, as `console_error_panic_hook` does, and says on the page that it has stopped.
fn on_panic(info: &std::panic::PanicHookInfo<'_>) {
    console_error_panic_hook::hook(info);
    say_stopped(&format!(
        "eve_trader has stopped: {info}\nReload the page to start it again."
    ));
}

/// Puts `text` in a banner over the page, which keeps the screen's last frame visible, or in the
/// banner it already has. Nothing here may panic, since it runs inside the panic hook.
fn say_stopped(text: &str) {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    let banner = match document.get_element_by_id(STOPPED) {
        Some(banner) => banner,
        None => {
            let Ok(banner) = document.create_element("pre") else {
                return;
            };
            banner.set_id(STOPPED);
            let _ = banner.set_attribute(
                "style",
                "position:fixed;left:0;right:0;top:0;z-index:10;margin:0;padding:1em;\
                 background:#600;color:#fff;white-space:pre-wrap;overflow:auto;max-height:50%",
            );
            let Some(body) = document.body() else {
                return;
            };
            if body.append_child(&banner).is_err() {
                return;
            }
            banner
        }
    };
    banner.set_text_content(Some(text));
}

async fn start() -> Result<(), String> {
    let window = web_sys::window().ok_or("there is no window")?;
    let page = window
        .location()
        .href()
        .map_err(|error| format!("the page has no address: {error:?}"))?;
    let url = Url::parse(&page)
        .and_then(|page| page.join(STATIC_DATA))
        .map_err(|error| format!("the page's address {page} does not parse: {error}"))?;
    say(&format!("Fetching the static data from {url}"));
    let statics = fetch_static_data(url).await?;

    // The stores are opened before the view, so its first scan already has them. Where one cannot
    // be, the view keeps that for the visit only, and says why in the opening form and its log.
    let mut notes = Vec::new();
    let responses: SharedStore = match CacheApiStore::open(CACHE_NAME).await {
        Ok(store) => Arc::new(store),
        Err(error) => {
            notes.push(format!(
                "ESI responses are kept for this visit only: the Cache API cannot be used, {error}"
            ));
            Arc::new(MemoryStore::new())
        }
    };
    let texts: SharedTextStore = match LocalStorage::open() {
        Ok(store) => Arc::new(store),
        Err(error) => {
            notes.push(format!(
                "Settings, station names, and items of interest are kept for this visit only: \
                 localStorage cannot be used, {error}"
            ));
            Arc::new(MemoryTextStore::default())
        }
    };
    let config = EsiConfig {
        cache_store: Some(responses.clone()),
        ..EsiConfig::default()
    };
    let view = Rc::new(RefCell::new(View::new(statics, config, texts, notes)));

    // The status goes before the screen is made, so the screen takes the room the status had.
    if let Some(status) = window
        .document()
        .and_then(|document| document.get_element_by_id(STATUS))
    {
        status.remove();
    }
    let options = WebGl2BackendOptions::new().grid_id(SCREEN);
    let backend = WebGl2Backend::new_with_options(options)
        .map_err(|error| format!("no WebGL2 screen: {error}"))?;
    let terminal = Terminal::new(backend).map_err(|error| format!("no screen: {error}"))?;

    // Keys are taken on the window rather than through the backend's callback, which listens on
    // the canvas only once it has the focus, and cannot stop the browser's own action for a key:
    // Tab would move the focus off the canvas, and `/` would open Firefox's quick find.
    let keys = Closure::<dyn FnMut(KeyboardEvent)>::new({
        let view = view.clone();
        move |event: KeyboardEvent| {
            if event.is_composing() {
                return;
            }
            let taken = view.borrow_mut().on_key(
                &event.key(),
                event.ctrl_key(),
                event.alt_key(),
                event.shift_key(),
                event.meta_key(),
            );
            if taken {
                event.prevent_default();
            }
        }
    });
    window
        .add_event_listener_with_callback("keydown", keys.as_ref().unchecked_ref())
        .map_err(|error| format!("could not listen for keys: {error:?}"))?;
    // The listener lives as long as the page.
    keys.forget();

    terminal.draw_web(move |frame| view.borrow_mut().draw(frame));

    // Old responses are deleted once, after the first frame is queued rather than before it, as the
    // terminal does at its start. A failure costs only the room they take.
    wasm_bindgen_futures::spawn_local(async move {
        if let Err(error) = Cache::with_store(responses).prune().await {
            let message = format!("the response cache could not be pruned: {error}");
            web_sys::console::warn_1(&message.as_str().into());
        }
    });
    Ok(())
}

/// Fetches the static data and reads it, or says why it could not.
async fn fetch_static_data(url: Url) -> Result<StaticData, String> {
    let text = fetch_text(url.clone())
        .await
        .map_err(|error| match timed_out(&error) {
            true => format!(
                "the static data from {url} could not be fetched: the server did not answer \
                 within {} s",
                FETCH_TIMEOUT.as_secs()
            ),
            false => format!("the static data from {url} could not be fetched: {error}"),
        })?;
    StaticData::from_text(&text)
        .map_err(|error| format!("the static data from {url} could not be read: {error}"))
}

/// Whether a fetch ended at its time limit. reqwest says so for the request; the text is the
/// fallback for a limit that ends while the body is being read, which it may report as the abort.
fn timed_out(error: &reqwest::Error) -> bool {
    error.is_timeout() || error.to_string().contains("TimedOut")
}

/// The body of a successful response from `url`, within [`FETCH_TIMEOUT`]. A status outside 2xx,
/// such as the 404 of a page built without the static data, is an error.
async fn fetch_text(url: Url) -> Result<String, reqwest::Error> {
    let response = reqwest::Client::new()
        .get(url)
        .timeout(FETCH_TIMEOUT)
        .send()
        .await?;
    response.error_for_status()?.text().await
}

/// Puts `text` in the status line, or in the page's body once the status line is gone.
fn say(text: &str) {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    if let Some(status) = document.get_element_by_id(STATUS) {
        status.set_text_content(Some(text));
    } else if let Some(body) = document.body() {
        body.set_text_content(Some(text));
    }
}
