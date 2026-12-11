//! The characters' assets that a scan with *Assets* on reads (ADR 0037): the assets of every
//! character logged in whose login holds the scope, read through `esi::assets`, kept in memory
//! only, and resolved by `market::assets` to the units held at each station or structure.
//!
//! The WASM build has no login (P13-3 dropped), so it has no [`Logins`] to read with: a scan there
//! asks for no character's assets and says that no character is logged in.

use super::Engine;
use crate::esi::Freshness;
use crate::format::{agree, format_number};
#[cfg(not(target_arch = "wasm32"))]
use crate::format::{cut, printable};
use crate::market::assets::Resolved;
use crate::market::snapshot::{HeldAt, Snapshot};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The most characters of a problem with a character's assets that is said.
#[cfg(not(target_arch = "wasm32"))]
const SHOWN_CHARS: usize = 400;

/// A character's assets as read.
pub(super) struct Read {
    character: u64,
    name: String,
    resolved: Resolved,
}

#[cfg(all(test, not(target_arch = "wasm32")))]
impl Read {
    /// The assets of a character that `resolved` kept, for a test.
    pub(super) fn new(character: u64, name: &str, resolved: Resolved) -> Self {
        Self {
            character,
            name: name.to_string(),
            resolved,
        }
    }
}

/// What is said where no character is logged in.
pub const NO_CHARACTER: &str = "no character is logged in. eve_trader --login logs one in, with \
                                the scope that reads its assets; the scan goes on without assets";

/// Where a scan with assets finds the characters logged in (ADR 0037).
#[derive(Default)]
pub enum Logins {
    /// None: the WASM build, which has no login, and an engine given none.
    #[default]
    None,
    /// The saved logins, shared with the waypoints.
    #[cfg(not(target_arch = "wasm32"))]
    Saved(std::sync::Arc<crate::sso::SavedLogins>),
    /// These sessions, in this order: the tests', over a stand-in of EVE's token endpoint.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    Open(Vec<std::sync::Arc<crate::sso::Session<crate::sso::TokenFile>>>),
}

/// What a scan did with the characters' assets (ADR 0037).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AssetScan {
    /// Why no character's assets were asked for: none is logged in, or the logins or the
    /// application's settings could not be read.
    pub no_login: Option<String>,
    /// Each character logged in, in the order of their login, by name.
    pub characters: Vec<(String, Result<CharacterRead, String>)>,
    /// The places at the sources where assets were kept, and the units there.
    pub places: usize,
    pub units: u64,
    /// Units kept elsewhere than at a source.
    pub elsewhere: u64,
    /// Units at structures that were left out: without `--structures`, or where the scan holds no
    /// order, so that the structure's system is not known (ADR 0009, as for contracts).
    pub at_structures: u64,
    /// The regions whose buy orders were fetched because assets are there, which a scan does not
    /// fetch otherwise: an asset counts as costing the best bid where it is.
    pub regions: usize,
}

/// What was read of one character's assets.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CharacterRead {
    /// The records of the pages read.
    pub records: usize,
    /// The units kept, in the item hangar and the containers there, wherever they are.
    pub kept: u64,
    /// What went wrong with pages after the first, a line each.
    pub problems: Vec<String>,
    /// How many pages were read, each a request.
    pub pages: usize,
}

impl AssetScan {
    /// One line for the log and standard error.
    pub fn text(&self) -> String {
        format!("Assets: {}", self.summary())
    }

    /// What [`Self::text`] says after `Assets: `, as the scan screen has it under its own label.
    pub fn summary(&self) -> String {
        if self.no_login.is_some() {
            return "none were read".to_string();
        }
        let read = self.characters.iter().filter(|(_, read)| read.is_ok());
        let mut text = format!(
            "read for {} of {}, {} at {} at the sources",
            read.count(),
            counted(self.characters.len() as u64, "character"),
            counted(self.units, "unit"),
            counted(self.places as u64, "place"),
        );
        if self.elsewhere > 0 {
            text += &format!(", {} elsewhere", counted(self.elsewhere, "unit"));
        }
        if self.at_structures > 0 {
            text += &format!(
                ", {} at structures left out",
                counted(self.at_structures, "unit")
            );
        }
        if self.regions > 0 {
            text += &format!(
                ", the buy orders of {} fetched to value them",
                counted(self.regions as u64, "more region")
            );
        }
        text
    }

    /// What is said of it, a line each: [`Self::text`], then the warnings, with `warning: ` before
    /// each.
    pub fn lines(&self) -> Vec<String> {
        let warnings = self.warnings().into_iter();
        let warnings = warnings.map(|warning| format!("warning: {warning}"));
        std::iter::once(self.text()).chain(warnings).collect()
    }

    /// How many pages were read of the assets of the character called `name`, when they were.
    pub fn pages_of(&self, name: &str) -> Option<usize> {
        let (_, read) = self.characters.iter().find(|(it, _)| it == name)?;
        read.as_ref().ok().map(|read| read.pages)
    }

    /// What went wrong, a line each: no login, a character skipped or whose assets failed, and the
    /// pages that failed.
    pub fn warnings(&self) -> Vec<String> {
        let mut lines: Vec<String> = self.no_login.iter().cloned().collect();
        for (name, read) in &self.characters {
            match read {
                Err(problem) => {
                    lines.push(format!("the assets of {name} were not read: {problem}"))
                }
                Ok(read) => lines.extend(
                    (read.problems.iter())
                        .map(|problem| format!("the assets of {name}: {problem}")),
                ),
            }
        }
        lines
    }
}

/// [`crate::format::plural`] with thousands separators: `1 unit`, `0 units`, `1,200 units`.
fn counted(count: u64, noun: &str) -> String {
    format!("{} {}", format_number(count as f64, 0), agree(count, noun))
}

/// `error` as it may be said: printable and cut.
#[cfg(not(target_arch = "wasm32"))]
fn said(error: &impl std::fmt::Display) -> String {
    cut(&printable(&error.to_string()), SHOWN_CHARS)
}

impl Engine {
    /// The same engine, reading the characters' assets with `logins` at a scan with assets.
    #[must_use]
    pub fn with_logins(mut self, logins: Logins) -> Self {
        self.logins = logins;
        self
    }

    /// What the asset requests have cost so far, by ESI's count.
    pub fn asset_tokens(&self) -> crate::esi::Spent {
        self.client.spent_on(&crate::esi::assets::assets_path(0))
    }

    /// Reads the assets of every character logged in whose login holds the scope, one after
    /// another, and resolves them: what each kept, by character, place and type, and what was
    /// said. A character that lacks the scope is skipped; one whose refresh or first page fails is
    /// said, and the others are read.
    pub(super) async fn read_assets(&self, freshness: Freshness) -> (AssetScan, Vec<Read>) {
        // The WASM build reads nothing with it.
        let _ = freshness;
        let mut scan = AssetScan::default();
        #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
        let mut resolved = Vec::new();
        match &self.logins {
            Logins::None => scan.no_login = Some(NO_CHARACTER.to_string()),
            #[cfg(not(target_arch = "wasm32"))]
            Logins::Saved(saved) => match saved.open() {
                Ok(sessions) => {
                    self.read_each(&sessions, freshness, &mut scan, &mut resolved)
                        .await;
                }
                Err(crate::sso::SsoError::NotLoggedIn) => {
                    scan.no_login = Some(NO_CHARACTER.to_string());
                }
                Err(error) => {
                    scan.no_login = Some(format!("assets were not read: {}", said(&error)));
                }
            },
            #[cfg(all(test, not(target_arch = "wasm32")))]
            Logins::Open(sessions) => match sessions.is_empty() {
                true => scan.no_login = Some(NO_CHARACTER.to_string()),
                false => {
                    self.read_each(sessions, freshness, &mut scan, &mut resolved)
                        .await;
                }
            },
        }
        (scan, resolved)
    }

    #[cfg(not(target_arch = "wasm32"))]
    async fn read_each(
        &self,
        sessions: &[std::sync::Arc<crate::sso::Session<crate::sso::TokenFile>>],
        freshness: Freshness,
        scan: &mut AssetScan,
        resolved: &mut Vec<Read>,
    ) {
        for session in sessions {
            let (name, read) = self.read_character(session, freshness).await;
            match read {
                Ok((read, kept)) => {
                    scan.characters.push((name, Ok(read)));
                    resolved.push(kept);
                }
                Err(problem) => scan.characters.push((name, Err(problem))),
            }
        }
    }

    /// Reads the assets of the character of `session`, with its name: what was read of them and
    /// what they resolve to, or why they were not read.
    #[cfg(not(target_arch = "wasm32"))]
    async fn read_character(
        &self,
        session: &crate::sso::Session<crate::sso::TokenFile>,
        freshness: Freshness,
    ) -> (String, Result<(CharacterRead, Read), String>) {
        use crate::esi::assets::{character_assets, problem};
        use crate::market::assets::resolve;
        use crate::sso::{ASSETS_SCOPE, name_of};
        let character = session.character().await;
        let name = name_of(character.as_ref()).to_string();
        let Some(character) = character else {
            let why = "its login names no character, so its assets cannot be asked for";
            return (name, Err(why.to_string()));
        };
        if let Some(lacking) = session.lacking(ASSETS_SCOPE).await {
            return (name, Err(said(&lacking)));
        }
        let token = match session.access_token().await {
            Ok(token) => token,
            Err(error) => return (name, Err(said(&error))),
        };
        let pages = character_assets(&self.client, character.id, &token, freshness).await;
        match pages {
            Ok(pages) => {
                let is_ship = |type_id| self.statics.kind(type_id).is_ship();
                let kept = resolve(character.id, &pages.assets, is_ship);
                let read = CharacterRead {
                    records: pages.assets.len(),
                    kept: kept.kept.values().map(|&units| units.max(0) as u64).sum(),
                    problems: pages.said(),
                    pages: pages.read.len(),
                };
                let kept = Read {
                    character: character.id,
                    name: name.clone(),
                    resolved: kept,
                };
                (name, Ok((read, kept)))
            }
            Err(error) => (name, Err(problem(&error))),
        }
    }

    /// Reads the assets of `character` again, for a re-check: what they resolve to now, or why
    /// they could not be read. ESI answers from its own cache for an hour (observed in P19-3, as
    /// `Expires`), so a re-check within it finds what the scan did.
    pub(super) async fn reread_assets(&self, character: u64) -> Result<Read, String> {
        // The WASM build has no login.
        let _ = character;
        match &self.logins {
            Logins::None => Err(NO_CHARACTER.to_string()),
            #[cfg(not(target_arch = "wasm32"))]
            Logins::Saved(saved) => match saved.open() {
                Ok(sessions) => self.reread_from(&sessions, character).await,
                Err(error) => Err(said(&error)),
            },
            #[cfg(all(test, not(target_arch = "wasm32")))]
            Logins::Open(sessions) => self.reread_from(sessions, character).await,
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    async fn reread_from(
        &self,
        sessions: &[std::sync::Arc<crate::sso::Session<crate::sso::TokenFile>>],
        character: u64,
    ) -> Result<Read, String> {
        for session in sessions {
            if session.character().await.map(|it| it.id) != Some(character) {
                continue;
            }
            // Assets with a page missing, or pages from different times, would drop types that
            // the character holds, so such a read is no read: the scan's stay (ADR 0037).
            return match self.read_character(session, Freshness::Revalidate).await {
                (_, Ok((read, _))) if !read.problems.is_empty() => Err(read.problems.join("; ")),

                (_, Ok((_, read))) => Ok(read),
                (_, Err(problem)) => Err(problem),
            };
        }
        Err("the character is no longer logged in".to_string())
    }

    /// The regions of the sources where `resolved` holds assets whose buy orders `held_buys` does
    /// not have, so that the assets there can be valued at the best bid where they are. A
    /// structure's system is known from `structures`, the systems of the structures with orders.
    pub(super) fn asset_regions(
        &self,
        resolved: &[Read],
        sources: &[usize],
        structures: Option<&HashMap<i64, i32>>,
        held_buys: &BTreeSet<i32>,
    ) -> Vec<i32> {
        let is_source: BTreeSet<usize> = sources.iter().copied().collect();
        let regions = resolved
            .iter()
            .flat_map(|read| read.resolved.kept.keys())
            .filter_map(|holding| self.system_of(holding.location, structures))
            .filter_map(|system| self.graph.number(system))
            .filter(|number| is_source.contains(number))
            .map(|number| self.graph.region(number))
            .filter(|region| !held_buys.contains(region));
        regions.collect::<BTreeSet<i32>>().into_iter().collect()
    }

    /// The system of a station, by the static data, or of a structure with orders in the scan,
    /// where structures are traded in.
    fn system_of(&self, location: i64, structures: Option<&HashMap<i64, i32>>) -> Option<i32> {
        match location >= crate::esi::markets::FIRST_STRUCTURE_ID {
            true => structures?.get(&location).copied(),
            false => self.statics.station_system(location),
        }
    }

    /// Puts what `read` kept at the sources into `snapshot` in place of what it held of that
    /// character, for a re-check (ADR 0037). The units are counted as a scan counts them, and the
    /// count is dropped.
    pub(super) fn replace_assets(
        &self,
        snapshot: &mut Snapshot,
        read: Read,
        sources: &[usize],
        structures: Option<&HashMap<i64, i32>>,
    ) {
        let character = read.character;
        snapshot.assets.retain(|_, at| {
            at.units.retain(|(held_by, _), _| *held_by != character);
            !at.units.is_empty()
        });
        let mut dropped = AssetScan::default();
        self.put_assets(snapshot, vec![read], sources, structures, &mut dropped);
    }

    /// Puts what `resolved` kept at the sources into `snapshot`, with the characters' names, and
    /// counts it in `scan`. Units at a structure are kept only where `structures` names its
    /// system: with `--structures`, at a structure where the scan holds an order (ADR 0037, as
    /// ADR 0030 has it for contracts).
    pub(super) fn put_assets(
        &self,
        snapshot: &mut Snapshot,
        resolved: Vec<Read>,
        sources: &[usize],
        structures: Option<&HashMap<i64, i32>>,
        scan: &mut AssetScan,
    ) {
        let is_source: BTreeSet<usize> = sources.iter().copied().collect();
        for read in resolved {
            snapshot.characters.insert(read.character, read.name);
            for (holding, units) in read.resolved.kept {
                let units = units.max(0) as u64;
                let Some(system) = self.system_of(holding.location, structures) else {
                    match holding.at_structure() {
                        true => scan.at_structures += units,
                        false => scan.elsewhere += units,
                    }
                    continue;
                };
                let number = self.graph.number(system);
                if !number.is_some_and(|number| is_source.contains(&number)) {
                    scan.elsewhere += units;
                    continue;
                }
                let at = snapshot
                    .assets
                    .entry(holding.location)
                    .or_insert_with(|| HeldAt {
                        system,
                        units: BTreeMap::new(),
                    });
                let held = at
                    .units
                    .entry((holding.character, holding.type_id))
                    .or_default();
                *held = held.saturating_add(units);
                scan.units += units;
            }
        }
        scan.places = snapshot.assets.len();
    }
}
