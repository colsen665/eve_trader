//! How text gets to the clipboard, for each target.
//!
//! Natively it is written to the terminal as the standard sequence (OSC 52), which asks the
//! terminal to put it on the clipboard. The terminal answers nothing, so whether it arrives is not
//! known. In the browser it is given to `navigator.clipboard.writeText` from the key press, which
//! the browser may refuse. That answer comes later, as a rejected promise, and is kept for the
//! page's next frame ([`take_refusal`]). Either way what is sent is the text the caller gives, as
//! it is.

use std::io::Write;

/// Whether this is the browser build, which the messages are worded for.
pub const IN_BROWSER: bool = cfg!(target_arch = "wasm32");

/// What the footer says of a clipboard write, without saying that it arrived.
fn may_fail(browser: bool) -> &'static str {
    match browser {
        false => "the terminal may block it",
        true => "the browser may refuse it",
    }
}

/// What the order window says after sending `lines` (a count in words).
pub fn sent_lines(lines: &str, browser: bool) -> String {
    match browser {
        false => format!("Sent {lines} to the clipboard through the terminal, which may block it"),
        true => format!("Sent {lines} to the clipboard; {}", may_fail(browser)),
    }
}

/// What the footer says after sending the name of the station that `called` names.
pub fn sent_name(called: &str, browser: bool) -> String {
    format!(
        "Sent the {called} station's name to the clipboard; {}",
        may_fail(browser)
    )
}

/// Sends `text` to the clipboard through the terminal that `out` writes to, or says why it could
/// not be sent.
#[cfg(not(target_arch = "wasm32"))]
pub fn copy(out: &mut impl Write, text: String) -> Result<(), String> {
    use crossterm::clipboard::CopyToClipboard;
    crossterm::execute!(out, CopyToClipboard::to_clipboard_from(text))
        .map_err(|error| format!("The terminal could not be written to: {error}"))
}

/// Gives `text` to the browser's clipboard, which answers later. A page with no clipboard, such as
/// one that is not a secure context, or a call the browser refuses at once, is said now; a promise
/// the browser rejects afterwards is said by [`take_refusal`]. `out` is not written to.
///
/// The call is made while the key press is being handled, since browsers allow it only then. It
/// goes through `js_sys::Reflect`: web-sys' `Clipboard` is behind `web_sys_unstable_apis`, which
/// the build does not set.
#[cfg(target_arch = "wasm32")]
pub fn copy(_out: &mut impl Write, text: String) -> Result<(), String> {
    let promise = write_text(&text)?;
    wasm_bindgen_futures::spawn_local(async move {
        if let Err(value) = wasm_bindgen_futures::JsFuture::from(promise).await {
            let why = format!("Not copied: the browser refused it, {}", describe(&value));
            REFUSED.with(|refused| *refused.borrow_mut() = Some(why));
        }
    });
    Ok(())
}

#[cfg(target_arch = "wasm32")]
thread_local! {
    /// What the browser said when it rejected the last write, until a frame takes it.
    static REFUSED: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// What the browser said when it rejected a write since the last call, for the view to show.
#[cfg(target_arch = "wasm32")]
pub fn take_refusal() -> Option<String> {
    REFUSED.with(|refused| refused.borrow_mut().take())
}

#[cfg(target_arch = "wasm32")]
fn write_text(text: &str) -> Result<js_sys::Promise, String> {
    use js_sys::Reflect;
    use wasm_bindgen::JsCast;
    let none = || {
        "Nothing sent: the browser offers no clipboard to this page, which needs a secure context"
            .to_string()
    };
    let window = web_sys::window().ok_or_else(none)?;
    let clipboard = Reflect::get(&window.navigator(), &"clipboard".into())
        .ok()
        .filter(|clipboard| !clipboard.is_undefined() && !clipboard.is_null())
        .ok_or_else(none)?;
    let write = Reflect::get(&clipboard, &"writeText".into())
        .ok()
        .and_then(|write| write.dyn_into::<js_sys::Function>().ok())
        .ok_or_else(none)?;
    write
        .call1(&clipboard, &text.into())
        .map_err(|value| format!("Nothing sent: the browser refused it, {}", describe(&value)))?
        .dyn_into::<js_sys::Promise>()
        .map_err(|_| "Nothing sent: the browser's clipboard gave no answer to wait for".to_string())
}

/// A thrown or rejected value as its name and message, such as a `NotAllowedError`.
#[cfg(target_arch = "wasm32")]
fn describe(value: &wasm_bindgen::JsValue) -> String {
    let field = |name: &str| {
        js_sys::Reflect::get(value, &name.into())
            .ok()
            .and_then(|field| field.as_string())
            .filter(|text| !text.is_empty())
    };
    match (field("name"), field("message")) {
        (Some(name), Some(message)) => format!("{name}: {message}"),
        (Some(text), None) | (None, Some(text)) => text,
        (None, None) => value
            .as_string()
            .unwrap_or_else(|| "no reason given".to_string()),
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::tui::test_support::clipboard;

    #[test]
    fn the_text_is_written_as_the_standard_sequence_to_the_byte() {
        // Everything a deal's text can hold: tabs, newlines, non-ASCII, and a sequence's own
        // characters, which are the caller's to remove (`order::name`, `order::text`).
        for text in [
            "",
            "A",
            "A\tB\n",
            "Winter’s Pale\u{a0}Matte ‘é’ 250\t23081\n",
            "\u{1b}]52",
        ] {
            let mut out = Vec::new();
            copy(&mut out, text.to_string()).unwrap();
            assert_eq!(clipboard(&out), [text]);
        }
    }

    #[test]
    fn a_terminal_that_cannot_be_written_to_is_said() {
        struct Closed;
        impl Write for Closed {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("closed"))
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Err(std::io::Error::other("closed"))
            }
        }
        let why = copy(&mut Closed, "A".to_string()).unwrap_err();
        assert!(
            why.starts_with("The terminal could not be written to"),
            "{why}"
        );
    }

    #[test]
    fn the_terminal_wording_is_the_one_the_views_were_written_with() {
        assert_eq!(
            sent_lines("3 lines", false),
            "Sent 3 lines to the clipboard through the terminal, which may block it"
        );
        assert_eq!(
            sent_name("source", false),
            "Sent the source station's name to the clipboard; the terminal may block it"
        );
    }

    #[test]
    fn the_page_names_the_browser_and_does_not_say_the_text_arrived() {
        let lines = sent_lines("1 line", true);
        assert_eq!(
            lines,
            "Sent 1 line to the clipboard; the browser may refuse it"
        );
        let name = sent_name("destination", true);
        assert_eq!(
            name,
            "Sent the destination station's name to the clipboard; the browser may refuse it"
        );
        for text in [lines, name] {
            assert!(!text.contains("terminal"), "{text}");
            assert!(text.len() <= 80, "fits an 80 column footer: {text}");
        }
    }
}
