/*!
 * Deploy logs: one file per deployment, `<data_dir>/logs/<deployment id>.log`.
 * Both tharhosting and the child processes it runs (`git`, `docker`) append
 * to it.
 *
 * [`DeployLogStore`] owns the folder (where it is, creating it, finding,
 * reading and deleting a deployment's file); [`DeployLogging`] is one open log
 * being written during a deploy.
 */

use std::fs::{File, OpenOptions};
use std::io::{self, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;

use tokio::io::{AsyncReadExt, AsyncSeekExt};
use uuid::Uuid;

/**
 * The folder holding every deployment's log file, named `<deployment id>.log`.
 * Cheap to clone; shared by the services that write, read and delete logs.
 */
#[derive(Clone)]
pub struct DeployLogStore {
    dir: PathBuf,
}

/**
 * Output read from a deploy log, starting at a requested byte offset.
 */
pub struct LogChunk {
    /** The bytes from the requested offset to the current end of the file. */
    pub bytes: Vec<u8>,
    /** The offset to pass to the next read to get only newer output. */
    pub next_offset: u64,
}

impl DeployLogStore {
    /**
     * The store for the logs folder at `dir`. Nothing is created on disk
     * until [`create_dir`](Self::create_dir) or [`open`](Self::open). Get one
     * from [`DataDir::logs`](super::DataDir::logs).
     */
    pub(super) fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /** The folder holding the log files. */
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /**
     * Creates the logs folder, and any missing parents, if it doesn't exist.
     *
     * # Errors
     *
     * Returns the I/O error if the folder can't be created.
     */
    pub fn create_dir(&self) -> io::Result<()> {
        std::fs::create_dir_all(&self.dir)
    }

    /**
     * The path of a deployment's log file, whether or not it exists. Private,
     * so the file naming scheme stays inside this module.
     */
    fn path(&self, deployment_id: Uuid) -> PathBuf {
        self.dir.join(format!("{deployment_id}.log"))
    }

    /**
     * Opens a deployment's log for appending, creating the folder and the file
     * if needed.
     *
     * # Errors
     *
     * Returns the I/O error if the folder or file can't be created or opened.
     */
    pub fn open(&self, deployment_id: Uuid) -> io::Result<DeployLogging> {
        self.create_dir()?;
        DeployLogging::open(&self.path(deployment_id))
    }

    /**
     * Reads a deployment's log from byte `offset` to its current end.
     *
     * A missing file reads as empty (the deploy may not have started writing
     * yet), and an `offset` past the end is clamped to the end. Only the new
     * bytes are read, so polling a long log stays cheap.
     *
     * # Errors
     *
     * Returns the I/O error if the file exists but can't be read.
     */
    pub async fn read_from(&self, deployment_id: Uuid, offset: u64) -> io::Result<LogChunk> {
        let mut file = match tokio::fs::File::open(self.path(deployment_id)).await {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                return Ok(LogChunk {
                    bytes: Vec::new(),
                    next_offset: 0,
                });
            }
            Err(e) => return Err(e),
        };

        let start = offset.min(file.metadata().await?.len());
        file.seek(SeekFrom::Start(start)).await?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).await?;

        Ok(LogChunk {
            next_offset: start + bytes.len() as u64,
            bytes,
        })
    }

    /**
     * Deletes a deployment's log file. Best-effort: a missing file or a
     * failed delete is ignored.
     */
    pub async fn remove(&self, deployment_id: Uuid) {
        let _ = tokio::fs::remove_file(self.path(deployment_id)).await;
    }
}

/**
 * An open, append-only deploy log.
 *
 * The file is opened in append mode, so lines written by us and output
 * written by child processes land in order without overwriting each other.
 */
pub struct DeployLogging {
    file: File,
}

impl DeployLogging {
    /**
     * Opens the log at `path` for appending, creating it if it doesn't exist.
     * Called through [`DeployLogStore::open`], which picks the path.
     *
     * # Errors
     *
     * Returns the I/O error if the file can't be opened or created.
     */
    fn open(path: &Path) -> io::Result<Self> {
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        Ok(Self { file })
    }

    /**
     * Appends one line to the log.
     *
     * Writing is best-effort: a write error is ignored so that a logging
     * problem never fails a deploy.
     */
    pub fn write_line(&self, msg: &str) {
        // `&File` implements `Write`, so a shared borrow is enough to write.
        let _ = writeln!(&self.file, "{msg}");
    }

    /**
     * A handle to this log that a child process can use as its stdout or
     * stderr, so its output is appended here.
     *
     * Each call duplicates the file descriptor (`dup`); the copy shares the
     * file's append mode, so the child's output and our lines never overwrite
     * each other.
     *
     * # Errors
     *
     * Returns the I/O error if the file descriptor can't be duplicated.
     */
    pub fn as_stdio(&self) -> io::Result<Stdio> {
        Ok(Stdio::from(self.file.try_clone()?))
    }
}
