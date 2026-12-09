//! The one file kept in the data directory, extracted from the static data export.

use super::StaticDataError;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const FILE: &str = "static_data.json";

/// Raised when a stored field changes meaning, so an older file is downloaded again.
///
/// 3: a station has its owner, and the file holds the corporations' trades (ADR 0029).
/// 4: a type has its kind (ADR 0030), which a file without it would read as `Other` for every type.
pub(super) const VERSION: u32 = 4;

/// What a type is, as far as a contract's items need to know (ADR 0030). Taken from the type's
/// group when the export is read, so that the file holds one word for the few types that are not
/// `Other`, and not the group table.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    #[default]
    Other,
    /// A ship of a group other than Strategic Cruiser: the category Ship.
    Ship,
    /// A T3 cruiser, the group Strategic Cruiser. Its rigs are not lost when it is repackaged.
    StrategicCruiser,
    /// A ship rig: a module of a group whose name starts with "Rig ".
    Rig,
}

impl ItemKind {
    /// Whether it is a ship, a T3 cruiser included.
    pub fn is_ship(self) -> bool {
        matches!(self, Self::Ship | Self::StrategicCruiser)
    }

    fn is_other(&self) -> bool {
        *self == Self::Other
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct TypeRow {
    pub(super) id: i32,
    pub(super) name: String,
    /// Packaged, in m³.
    pub(super) volume: f64,
    /// Left out of the file where it is `Other`.
    #[serde(default, skip_serializing_if = "ItemKind::is_other")]
    pub(super) kind: ItemKind,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct DataFile {
    pub(super) version: u32,
    /// Id and name.
    pub(super) regions: Vec<(i32, String)>,
    /// Id, name, true security, and region.
    pub(super) systems: Vec<(i32, String, f64, i32)>,
    /// Both directions of every stargate connection.
    pub(super) gates: Vec<(i32, i32)>,
    /// Id, system, and the owning corporation, 0 where the export names none (shorter in the
    /// file than `null`).
    pub(super) stations: Vec<(i64, i32, i32)>,
    pub(super) types: Vec<TypeRow>,
    /// Per corporation that trades: its id, the types it supplies (sells), and the types it
    /// demands (buys). Only the sign of the export's number is kept, which is all the lookup needs
    /// and far shorter than the number (`-0.5379809832199121`). The default lets a text without
    /// the field reach the version check.
    #[serde(default)]
    pub(super) trades: Vec<(i32, Vec<i32>, Vec<i32>)>,
}

pub(super) fn path(data: &Path) -> PathBuf {
    data.join(FILE)
}

/// The file under `data`, or `None` when it has to be downloaded: it is missing, damaged, or from
/// a build with another layout.
pub(super) fn read(data: &Path) -> Option<DataFile> {
    let text = std::fs::read_to_string(path(data)).ok()?;
    parse(&text).ok()
}

/// The file's content from its text, refused when it is damaged or from a build with another
/// layout.
pub(super) fn parse(text: &str) -> Result<DataFile, StaticDataError> {
    let file: DataFile = serde_json::from_str(text).map_err(StaticDataError::Text)?;
    if file.version != VERSION {
        return Err(StaticDataError::Version {
            found: file.version,
            expected: VERSION,
        });
    }
    Ok(file)
}

/// Native only, as the download is: the page keeps no file.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn write(data: &Path, file: &DataFile) -> Result<(), StaticDataError> {
    let path = path(data);
    let text = serde_json::to_string(file).map_err(|source| StaticDataError::Json {
        path: path.clone(),
        source,
    })?;
    let io = |source| StaticDataError::Io {
        path: path.clone(),
        source,
    };
    std::fs::create_dir_all(data).map_err(io)?;
    let temp = path.with_extension(format!("{}.tmp", crate::rt::process_id()));
    std::fs::write(&temp, text).map_err(io)?;
    std::fs::rename(&temp, &path).map_err(io)
}
