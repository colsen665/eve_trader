//! Where this program keeps its files, per platform.

use std::path::PathBuf;

/// The roots the program writes to. All are absolute, and the same wherever it is started from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    /// ESI responses. Regenerable.
    pub cache: PathBuf,
    /// What is extracted from the static data export, station names, and items of interest.
    pub data: PathBuf,
    /// Settings the user chose.
    pub config: PathBuf,
}

impl Paths {
    /// The platform locations, or `None` when the operating system reports no home directory.
    pub fn discover() -> Option<Self> {
        let project = directories::ProjectDirs::from("", "", "eve_trader")?;
        Some(Self {
            cache: project.cache_dir().to_path_buf(),
            data: project.data_local_dir().to_path_buf(),
            config: project.config_dir().to_path_buf(),
        })
    }

    /// Moves the ESI cache to `dir` when one is given, and nothing else.
    #[must_use]
    pub fn with_cache_override(self, dir: Option<&str>) -> Self {
        match dir {
            Some(dir) if !dir.trim().is_empty() => Self {
                cache: PathBuf::from(dir),
                ..self
            },
            _ => self,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_roots_are_absolute_and_separate() {
        let paths = Paths::discover().expect("the test environment has no home directory");
        for root in [&paths.cache, &paths.data, &paths.config] {
            assert!(root.is_absolute(), "{}", root.display());
        }
        assert_ne!(paths.cache, paths.data);
    }

    #[test]
    fn the_override_moves_the_cache_only() {
        let plain = Paths::discover().unwrap();
        let moved = plain.clone().with_cache_override(Some("/other"));
        assert_eq!(moved.cache, PathBuf::from("/other"));
        assert_eq!(moved.data, plain.data);
        assert_eq!(plain.clone().with_cache_override(Some(" ")), plain);
    }
}
