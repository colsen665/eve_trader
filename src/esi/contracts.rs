//! Public contracts and their items (ADR 0030), read leniently.
//!
//! The routes and their fields are recalled from ESI's documentation and **unverified** until they
//! are measured (P11-2 in `TODO.md`): `GET /contracts/public/{region_id}/` lists a region's public
//! contracts in pages, read with [`EsiClient::page`] as orders are, and
//! `GET /contracts/public/items/{contract_id}/` one contract's items, also in pages. So unknown
//! fields are ignored, a field the program can do without is optional, and a contract type not
//! known here is [`ContractType::Unknown`] rather than an error that loses the page. Only the
//! fields ADR 0030 uses are kept. `src/market/contracts.rs` chooses which contracts' items a scan
//! asks for.

use super::markets::{optional_unix_seconds, unix_seconds};
use super::{EsiClient, EsiError, Page};
use serde::Deserialize;

/// The path of a region's public contracts.
pub fn contracts_path(region_id: i32) -> String {
    format!("contracts/public/{region_id}/")
}

/// The path of one public contract's items.
pub fn items_path(contract_id: i64) -> String {
    format!("contracts/public/items/{contract_id}/")
}

/// What a contract is. ESI's names, as recalled: `item_exchange`, `auction`, `courier`, `loan`,
/// and `unknown`, which, like any name not listed here or a missing type, reads as
/// [`Unknown`](Self::Unknown).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContractType {
    ItemExchange,
    Auction,
    Courier,
    Loan,
    #[default]
    #[serde(other)]
    Unknown,
}

impl ContractType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ItemExchange => "item_exchange",
            Self::Auction => "auction",
            Self::Courier => "courier",
            Self::Loan => "loan",
            Self::Unknown => "unknown",
        }
    }
}

/// A public contract, with the fields ADR 0030 uses. Which of them ESI always sends is recalled,
/// not checked, so only the ID and the expiry are required: without them a contract cannot be
/// named or its items kept. Times are unix seconds.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Contract {
    pub contract_id: i64,
    #[serde(rename = "type", default)]
    pub kind: ContractType,
    /// In ISK. What an item exchange asks, or an auction's starting bid.
    pub price: Option<f64>,
    /// In m³, of the items given, as ESI reports it.
    pub volume: Option<f64>,
    pub start_location_id: Option<i64>,
    #[serde(default, deserialize_with = "optional_unix_seconds")]
    pub date_issued: Option<i64>,
    #[serde(deserialize_with = "unix_seconds")]
    pub date_expired: i64,
    /// Whether only a corporation can accept it. One that does not say is taken as open to anyone.
    #[serde(default)]
    pub for_corporation: bool,
    pub issuer_id: Option<i64>,
    pub title: Option<String>,
}

impl Contract {
    /// An item exchange that anyone can accept: the contracts ADR 0030 takes as a source, before
    /// their items are known.
    pub fn is_open_item_exchange(&self) -> bool {
        self.kind == ContractType::ItemExchange && !self.for_corporation
    }
}

/// One item line of a contract, with the fields ADR 0030 uses, recalled and not checked: the
/// type, the quantity, and whether it is given or asked for are required, and the flags are
/// `false` when ESI leaves them out.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ContractItem {
    pub type_id: i32,
    pub quantity: i64,
    /// `true` for an item the contract gives, `false` for one it asks for in return.
    pub is_included: bool,
    /// Read where ESI gives it, which it did not for any item of the contract observed on
    /// 2026-12-09; no rule relies on it (ADR 0030).
    #[serde(default)]
    pub is_singleton: bool,
    #[serde(default)]
    pub is_blueprint_copy: bool,
}

/// What ESI said of a contract's items.
#[derive(Debug, Clone, PartialEq)]
pub enum Items {
    /// The items, from every page.
    Listed(Vec<ContractItem>),
    /// The contract is gone or not open to this request: ESI answered `status`, a 204 with no
    /// body, a 403, or a 404, as recalled for a contract that was accepted, expired, or deleted.
    /// So is a contract whose pages stop partway: a later page answered so, or with no items
    /// (status 200), where the first said there are more (chosen by the user on 2026-12-08).
    /// This is an answer, not an error, so it does not count toward stopping a job (ADR 0026).
    Gone { status: u16 },
}

/// The items of `contract`, every page. They are kept in the cache until the contract expires and
/// not asked for again before ([`EsiClient::page_until`]), since a contract cannot change once
/// issued (ADR 0030, a recalled game rule). A 204 is kept the same way, so a contract once seen
/// gone is not asked for again; a 403 or a 404 is not kept. A contract whose pages stop partway
/// is gone, and none of its pages is kept.
pub async fn contract_items(client: &EsiClient, contract: &Contract) -> Result<Items, EsiError> {
    let path = items_path(contract.contract_id);
    let until = contract.date_expired;
    let page = |number| client.page_until::<ContractItem>(&path, number, until);
    let gone = |error: &EsiError| match error {
        EsiError::Esi {
            status: status @ (403 | 404),
            ..
        } => Some(*status),
        _ => None,
    };
    let (items, stopped_at) = every_page(page, gone).await?;
    client.unkeep_pages(&path, stopped_at).await;
    Ok(items)
}

/// The items of `contract` if the cache keeps them ([`contract_items`]), every page, or `None`
/// when any page would have to be asked for. Nothing is asked of ESI, so a scan can tell the
/// contracts whose items cost a request from those it knows already (ADR 0030).
pub async fn cached_items(client: &EsiClient, contract: &Contract) -> Option<Items> {
    let path = items_path(contract.contract_id);
    let path = &path;
    let page = |number| async move {
        client
            .kept_page::<ContractItem>(path, number)
            .await
            .ok_or(())
    };
    let (items, _) = every_page(page, |_| None).await.ok()?;
    Some(items)
}

/// A contract's items from `page`, every page, and the page at which they stopped partway, or 0.
/// An empty first page, as ESI's 204, is the contract gone, and so is an error that `gone` gives a
/// status for. A later page that is empty, that has no items, or that `gone` gives a status for
/// is the contract gone partway.
async fn every_page<E, F: Future<Output = Result<Page<ContractItem>, E>>>(
    page: impl Fn(u32) -> F,
    gone: impl Fn(&E) -> Option<u16>,
) -> Result<(Items, u32), E> {
    let first = match page(1).await {
        Ok(first) => first,
        Err(error) => {
            return gone(&error)
                .map(|status| (Items::Gone { status }, 0))
                .ok_or(error);
        }
    };
    if first.pages == 0 {
        return Ok((Items::Gone { status: 204 }, 0));
    }
    let mut items = first.items;
    for number in 2..=first.pages {
        let status = match page(number).await {
            Ok(page) if page.pages == 0 => 204,
            Ok(page) if page.items.is_empty() => 200,
            Ok(page) => {
                items.extend(page.items);
                continue;
            }
            Err(error) => gone(&error).ok_or(error)?,
        };
        return Ok((Items::Gone { status }, number));
    }
    Ok((Items::Listed(items), 0))
}

// Native only: tokio's runtime and the local test server.
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
