/*!
 * Where tharhosting keeps its data on disk. Everything lives under one data
 * directory (`THARHOSTING_DATA`, see [`Config::data_dir`]):
 *
 * ```text
 * <data_dir>/
 *   tharhosting.db          the SQLite database
 *   logs/<deployment>.log   one log per deployment       (logs::DeployLogStore)
 *   checkouts/<app>/        the source a deploy builds   (checkouts::DeployCheckoutStore)
 * ```
 *
 * [`Config`] says *where* the data directory is; this module decides how it is
 * laid out. Services ask for things by app or deployment id and never build
 * paths themselves.
 *
 * [`Config`]: crate::config::Config
 * [`Config::data_dir`]: crate::config::Config::data_dir
 */

pub mod checkouts;
pub mod logs;

use std::io;
use std::path::{Path, PathBuf};

pub use checkouts::{DeployCheckoutStore, resolve_inside};
pub use logs::{DeployLogStore, DeployLogging, LogChunk};

/**
 * The data directory and the layout inside it. Cheap to clone.
 */
#[derive(Clone)]
pub struct DataDir {
    root: PathBuf,
}

impl DataDir {
    /** The data directory rooted at `root`. Nothing is created on disk. */
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    /** The data directory itself. */
    pub fn root(&self) -> &Path {
        &self.root
    }

    /** Path of the SQLite database file. */
    pub fn database_path(&self) -> PathBuf {
        const DATABASE_FILE: &str = "tharhosting.db";
        self.root.join(DATABASE_FILE)
    }

    /** The folder of deploy logs. */
    pub fn logs(&self) -> DeployLogStore {
        const LOGS_DIR: &str = "logs";
        DeployLogStore::new(self.root.join(LOGS_DIR))
    }

    /** The folder of source checkouts that deploys build from. */
    pub fn checkouts(&self) -> DeployCheckoutStore {
        const CHECKOUTS_DIR: &str = "checkouts";
        DeployCheckoutStore::new(self.root.join(CHECKOUTS_DIR))
    }

    /**
     * Creates every folder of the layout that doesn't exist yet. The database
     * file itself is created when it is first opened.
     *
     * # Errors
     *
     * Returns the I/O error for the first folder that can't be created.
     */
    pub fn create_all(&self) -> io::Result<()> {
        self.logs().create_dir()?;
        self.checkouts().create_dir()
    }
}
