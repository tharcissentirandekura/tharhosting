/*!
 * Source checkouts: the git checkout of each app's branch that a deploy uses
 * as its `docker build` context, `<data_dir>/checkouts/<app id>/`. Replaced on
 * every deploy; the built image itself lives in Docker, not here.
 */

use std::io;
use std::path::{Path, PathBuf};

use uuid::Uuid;

/**
 * The folder holding one source checkout per app, named by app id. Cheap to
 * clone.
 */
#[derive(Clone)]
pub struct DeployCheckoutStore {
    dir: PathBuf,
}

impl DeployCheckoutStore {
    /**
     * The checkouts folder at `dir`. Nothing is created on disk. Get one from
     * [`DataDir::checkouts`](super::DataDir::checkouts).
     */
    pub(super) fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /** The folder holding the checkouts. */
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /**
     * Creates the checkouts folder, and any missing parents, if it doesn't
     * exist.
     *
     * # Errors
     *
     * Returns the I/O error if the folder can't be created.
     */
    pub fn create_dir(&self) -> io::Result<()> {
        std::fs::create_dir_all(&self.dir)
    }

    /** Where an app's checkout lives, whether or not it exists. */
    fn path(&self, app_id: Uuid) -> PathBuf {
        self.dir.join(app_id.to_string())
    }

    /**
     * Makes room for a fresh checkout of the app: removes the previous one and
     * ensures the checkouts folder exists. Returns the path to clone into,
     * which does not exist yet (`git clone` requires that).
     *
     * # Errors
     *
     * Returns a message if the old checkout can't be removed or the folder
     * can't be created.
     */
    pub async fn prepare(&self, app_id: Uuid) -> Result<PathBuf, String> {
        let checkout = self.path(app_id);

        if checkout.exists() {
            tokio::fs::remove_dir_all(&checkout)
                .await
                .map_err(|e| format!("cannot clear the previous checkout: {e}"))?;
        }

        tokio::fs::create_dir_all(&self.dir)
            .await
            .map_err(|e| format!("cannot create the checkouts folder: {e}"))?;

        Ok(checkout)
    }

    /** Deletes the app's checkout. Best-effort: failures are ignored. */
    pub async fn remove(&self, app_id: Uuid) {
        let _ = tokio::fs::remove_dir_all(self.path(app_id)).await;
    }
}

/**
 * Resolves `relative` against `root` and returns it only if it is a file that
 * really lies inside `root`, after following `..` and symlinks.
 *
 * Stops a repository from pointing its Dockerfile at a file elsewhere on the
 * host (e.g. `../../etc/passwd`, or a symlink out of the checkout).
 */
pub fn resolve_inside(root: &Path, relative: &str) -> Option<PathBuf> {
    let file = root.join(relative).canonicalize().ok()?;
    let root = root.canonicalize().ok()?;
    (file.is_file() && file.starts_with(root)).then_some(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_inside_accepts_a_file_in_the_root() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("docker")).unwrap();
        std::fs::write(dir.path().join("docker/Dockerfile"), "FROM scratch").unwrap();

        assert!(resolve_inside(dir.path(), "docker/Dockerfile").is_some());
    }

    #[test]
    fn resolve_inside_rejects_missing_files_and_directories() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("docker")).unwrap();

        assert!(resolve_inside(dir.path(), "Dockerfile").is_none());
        assert!(resolve_inside(dir.path(), "docker").is_none());
    }

    #[test]
    fn resolve_inside_rejects_paths_that_escape_the_root() {
        let parent = tempfile::tempdir().unwrap();
        let root = parent.path().join("checkout");
        std::fs::create_dir(&root).unwrap();
        std::fs::write(parent.path().join("secret"), "x").unwrap();

        assert!(resolve_inside(&root, "../secret").is_none());
    }

    // #[cfg(unix)]
    #[test]
    fn resolve_inside_rejects_symlinks_out_of_the_root() {
        let parent = tempfile::tempdir().unwrap();
        let root = parent.path().join("checkout");
        std::fs::create_dir(&root).unwrap();
        std::fs::write(parent.path().join("secret"), "x").unwrap();
        std::os::unix::fs::symlink(parent.path().join("secret"), root.join("Dockerfile")).unwrap();

        assert!(resolve_inside(&root, "Dockerfile").is_none());
    }
}
