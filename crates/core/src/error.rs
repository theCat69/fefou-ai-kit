use std::{
    io,
    path::{Path, PathBuf},
};

use crate::{
    changelog::ChangelogError, projects::ProjectsError, skill::ManifestError,
    sources::SourcesError, state::StateError,
};

/// Errors from reading skills and state files.
///
/// Each variant carries the file it is about; the parsing detail is in `source`,
/// so `anyhow` prints e.g. `invalid skills/foo/SKILL.md` / `Caused by: missing metadata.version`.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot access {}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} is a symlink: skills may only contain regular files and folders", path.display())]
    Symlink { path: PathBuf },
    #[error("invalid {}", path.display())]
    Manifest {
        path: PathBuf,
        #[source]
        source: ManifestError,
    },
    #[error("invalid {}", path.display())]
    Changelog {
        path: PathBuf,
        #[source]
        // Boxed: it would make every `Result` larger than Clippy accepts on Windows.
        source: Box<ChangelogError>,
    },
    #[error("invalid source list {}", path.display())]
    Sources {
        path: PathBuf,
        #[source]
        source: SourcesError,
    },
    #[error("invalid state file {}", path.display())]
    State {
        path: PathBuf,
        #[source]
        source: StateError,
    },
    #[error("invalid list of projects {}", path.display())]
    Projects {
        path: PathBuf,
        #[source]
        source: ProjectsError,
    },
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Adds the path to an `io::Error`: `fs::read_to_string(&p).at(&p)?`.
pub(crate) trait IoContext<T> {
    fn at(self, path: &Path) -> Result<T>;
}

impl<T> IoContext<T> for io::Result<T> {
    fn at(self, path: &Path) -> Result<T> {
        self.map_err(|source| Error::Io {
            path: path.to_path_buf(),
            source,
        })
    }
}
