//! Finds profitable hauls between EVE Online stations from live ESI market data.

pub mod cli;
pub mod deals;
pub mod engine;
pub mod esi;
pub mod favorites;
pub mod format;
pub mod graph;
pub mod interest;
pub mod market;
pub mod names;
pub mod options;
pub mod paths;
pub mod presets;
pub mod report;
pub mod rt;
pub mod saved;
pub mod sso;
pub mod static_data;
pub mod text_store;
pub mod tui;

pub use esi::error::EsiError;
pub use esi::{EsiClient, EsiConfig};
pub use paths::Paths;
pub use static_data::StaticData;
