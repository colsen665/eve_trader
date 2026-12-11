//! The full-screen view. Natively it runs in a terminal (`terminal`). In the browser (`wasm32`) the
//! same state, keys, jobs, and drawing build without crossterm and tokio's runtime, and the page
//! drives them through `web` (ADR 0027).

mod app;
mod clipboard;
mod form;
pub mod keys;
mod menu;
mod order;
mod row;
mod session;
mod station;
#[cfg(not(target_arch = "wasm32"))]
mod terminal;
// Native only, as the tests that use it: wasm-bindgen-test's runner does not run `#[test]`.
#[cfg(all(test, not(target_arch = "wasm32")))]
pub(crate) mod test_support;
mod ui;
// The page sets no waypoints yet (ADR 0032), so much of it is not used there.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
mod waypoint;
#[cfg(target_arch = "wasm32")]
pub mod web;

use app::{Action, App};
use session::Session;
use std::io;
#[cfg(not(target_arch = "wasm32"))]
pub use terminal::run;

/// Does what a key asks for, between two frames. `out` is what they are written to.
fn act(out: &mut impl io::Write, app: &mut App, session: &mut Session, action: Action) {
    match action {
        Action::Send => order::send(out, app),
        Action::SendName(end) => station::send(out, app, end),
        action => session.perform(app, action),
    }
}
