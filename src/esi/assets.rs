//! A character's assets (ADR 0037), read leniently.
//!
//! The route and its fields are recalled from ESI's documentation and **unverified** until they are
//! measured (P19-3 in `TODO.md`): `GET /characters/{character_id}/assets/` lists a character's
//! assets in pages, with the scope `esi-assets.read_assets.v1`, each record with `item_id`,
//! `type_id`, `quantity`, `location_id`, `location_type`, `location_flag`, `is_singleton`, and
//! `is_blueprint_copy` where it applies. An item inside a container or a ship has that item's
//! `item_id` as its `location_id`. So unknown fields are ignored, a location type not known here is
//! [`LocationType::Unknown`], and a flag of any name reads, so that neither loses the page; the
//! resolver (`src/market/assets.rs`) leaves such an item out. A record without one of the other
//! fields does not read, and its page fails, as a page of any route does.
//!
//! The pages are asked for with the character's access token ([`EsiClient::page_authorized`]),
//! through the client's limits as other pages are, and kept in memory only, never in its cache.
//! Natively the token goes to ESI alone, over HTTPS, with no redirect followed; the browser's
//! fetch follows a 307 or 308 (ADR 0032), though the WASM build has no login to send one with.
//!
//! What is said of a failed page ([`problem`]) names no character and no item: a URL's character
//! ID is masked, and a body that does not read is said by where it fails, not by its text.

use super::{EsiClient, EsiError, Freshness, Page};
use crate::format::{cut, json_problem, printable, with_sources};
use serde::{Deserialize, Deserializer};

/// The path of a character's assets.
pub fn assets_path(character: u64) -> String {
    format!("characters/{character}/assets/")
}

/// The most pages of one character's assets that are asked for: at the 1,000 records a page that
/// other listings have (recalled for this route, not checked), 100,000 items. It bounds the
/// requests that a wrong page count would start, below [`MOST_PAGES`](super::MOST_PAGES), since
/// each carries the character's token. Chosen by the plan.
pub const MOST_ASSET_PAGES: u32 = 100;

/// The longest flag that is read as given; a longer one, or one with a character other than an
/// ASCII letter, digit, or `_`, reads as [`ODD_FLAG`]. ESI's flags are names such as `Hangar` and
/// `HiSlot0` (recalled).
const FLAG_CHARS: usize = 64;

/// What a flag that is not a name reads as. It is no flag the resolver keeps.
pub const ODD_FLAG: &str = "(odd)";

/// What an item's `location_id` is, as ESI says. ESI's names, as recalled: `station`,
/// `solar_system`, `item`, and `other`; any other, or one that is not text, reads as
/// [`Unknown`](Self::Unknown).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LocationType {
    Station,
    SolarSystem,
    Item,
    Other,
    Unknown,
}

impl LocationType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Station => "station",
            Self::SolarSystem => "solar_system",
            Self::Item => "item",
            Self::Other => "other",
            Self::Unknown => "(unknown)",
        }
    }
}

impl<'de> Deserialize<'de> for LocationType {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        Ok(match value.as_str() {
            Some("station") => Self::Station,
            Some("solar_system") => Self::SolarSystem,
            Some("item") => Self::Item,
            Some("other") => Self::Other,
            _ => Self::Unknown,
        })
    }
}

/// One record of a character's assets, with the fields ADR 0037 uses. All but
/// `is_blueprint_copy` are required, as recalled of ESI's documentation; it is `false` where ESI
/// leaves it out.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Asset {
    pub item_id: i64,
    pub type_id: i32,
    pub quantity: i64,
    pub location_id: i64,
    pub location_type: LocationType,
    /// The flag as ESI names it, or [`ODD_FLAG`] where it is not a name of [`FLAG_CHARS`] letters,
    /// digits, or `_` at most, so that it can be shown as it is. Required, of any value.
    #[serde(deserialize_with = "flag")]
    pub location_flag: String,
    pub is_singleton: bool,
    #[serde(default)]
    pub is_blueprint_copy: bool,
}

/// A flag as given where it is a name, else [`ODD_FLAG`], whatever the value is.
fn flag<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    let name = |letter: char| letter.is_ascii_alphanumeric() || letter == '_';
    Ok(match value.as_str() {
        Some(text) if !text.is_empty() && text.len() <= FLAG_CHARS && text.chars().all(name) => {
            text.to_string()
        }
        _ => ODD_FLAG.to_string(),
    })
}

/// One page that was read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageRead {
    pub number: u32,
    /// `Last-Modified`, in unix seconds. Pages that differ are from different snapshots.
    pub modified: Option<i64>,
    /// When the page stops being current, in unix seconds of this machine's clock, from `Expires`.
    pub expires: i64,
    /// How many records it held.
    pub records: usize,
}

/// What was read of a character's assets.
#[derive(Debug)]
pub struct AssetPages {
    /// The records of every page read, in page order.
    pub assets: Vec<Asset>,
    /// How many pages the first said there are.
    pub pages: u32,
    pub read: Vec<PageRead>,
    /// The pages after the first that failed, each with its error.
    pub failed: Vec<(u32, EsiError)>,
    /// Pages that were not asked for: those past [`MOST_ASSET_PAGES`], and those after a page that
    /// ESI did not answer ([`EsiError::is_unanswered`]), which would only wait out their retries.
    pub unasked: u32,
}

impl AssetPages {
    /// Whether every page the first said there are was read.
    pub fn complete(&self) -> bool {
        self.failed.is_empty() && self.unasked == 0
    }

    /// Whether the pages read are from more than one snapshot, by their `Last-Modified`: an item
    /// that moved between them may be on two pages, or on none.
    pub fn mixed(&self) -> bool {
        let mut times = self.read.iter().filter_map(|page| page.modified);
        times
            .next()
            .is_some_and(|first| times.any(|time| time != first))
    }

    /// What went wrong, a line each, with ESI's text made printable: each page that failed, the
    /// pages not asked for, and pages from different snapshots.
    pub fn said(&self) -> Vec<String> {
        let mut lines: Vec<String> = self
            .failed
            .iter()
            .map(|(number, error)| {
                format!("page {number} of {} failed: {}", self.pages, problem(error))
            })
            .collect();
        if self.unasked > 0 {
            lines.push(format!(
                "{} of {} pages were not asked for",
                self.unasked, self.pages
            ));
        }
        if self.mixed() {
            lines.push("the pages are from different times, by their Last-Modified".to_string());
        }
        lines
    }
}

/// Every page of the assets of `character`, asked for with the access token `token` of its login:
/// page 1, then each later page it announces, one at a time, up to [`MOST_ASSET_PAGES`]. A later
/// page that fails is kept in [`AssetPages::failed`] and the others are still read; once a page
/// gets no answer from ESI, the rest are not asked for. Page 1 failing is the error.
pub async fn character_assets(
    client: &EsiClient,
    character: u64,
    token: &str,
    freshness: Freshness,
) -> Result<AssetPages, EsiError> {
    let path = assets_path(character);
    let (first, expires) = client
        .page_authorized::<Asset>(&path, 1, token, freshness)
        .await?;
    let pages = first.pages;
    let (mut read, mut assets, mut failed) = (Vec::new(), Vec::new(), Vec::new());
    let mut keep = |page: Page<Asset>, expires| {
        read.push(PageRead {
            number: page.number,
            modified: page.modified,
            expires,
            records: page.items.len(),
        });
        assets.extend(page.items);
    };
    keep(first, expires);
    let last = pages.min(MOST_ASSET_PAGES);
    let mut unasked = pages.saturating_sub(last);
    for number in 2..=last {
        match client
            .page_authorized::<Asset>(&path, number, token, freshness)
            .await
        {
            Ok((page, expires)) => keep(page, expires),
            Err(error) => {
                let unanswered = error.is_unanswered();
                failed.push((number, error));
                if unanswered {
                    unasked += last - number;
                    break;
                }
            }
        }
    }
    Ok(AssetPages {
        assets,
        pages,
        read,
        failed,
        unasked,
    })
}

/// The most characters of an error that [`problem`] gives: a transport error's causes name the
/// proxy's fault, which runs past 200.
const SHOWN_CHARS: usize = 400;

/// `error`, an error of this route, as it may be shown: printable and cut, without the URL of a
/// transport error, with any character ID in it masked ([`masked`]), and a body that does not
/// read said by its kind, line and column alone, since its text can quote an item ID.
pub fn problem(error: &EsiError) -> String {
    let text = match error {
        EsiError::Http(error) => {
            let text = with_sources(error);
            match error.url() {
                Some(url) => text.replace(&format!(" for url ({url})"), ""),
                None => text,
            }
        }
        EsiError::Deserialize(error) => {
            format!("the answer does not read: {}", json_problem(error))
        }
        error => error.to_string(),
    };
    cut(&printable(&masked(&text)), SHOWN_CHARS)
}

/// `text` with the ID after each `/characters/` replaced by `{character_id}`, as in a URL of a
/// route about a character.
pub fn masked(text: &str) -> String {
    const BEFORE: &str = "/characters/";
    let mut shown = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(BEFORE) {
        let (before, after) = rest.split_at(at + BEFORE.len());
        shown.push_str(before);
        let digits = after.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 {
            shown.push_str("{character_id}");
        }
        rest = &after[digits..];
    }
    shown.push_str(rest);
    shown
}

// Native only: tokio's runtime and the local test server.
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
