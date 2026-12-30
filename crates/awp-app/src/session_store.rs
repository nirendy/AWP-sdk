use anyhow::{Context, Result, ensure};
use awp_ui::tr_studio;
pub use awp_workspace::{SessionPage, WorkspaceSession};
use std::{
    fs::{self, OpenOptions},
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

#[derive(Debug, Clone)]
pub struct SessionStore {
    pub path: PathBuf,
    revision: Option<String>,
}

impl SessionStore {
    pub fn new(directory: &Path, workspace: &Path) -> Result<Self> {
        let key = WorkspaceSession::key(workspace)?;
        Ok(Self {
            path: directory.join("sessions").join(format!("{key}.json")),
            revision: None,
        })
    }

    fn on_disk(&self) -> Result<Option<Vec<u8>>> {
        match fs::read(&self.path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error).with_context(|| self.path.display().to_string()),
        }
    }

    pub fn load(&mut self) -> Result<WorkspaceSession> {
        self.revision = None;
        let Some(bytes) = self.on_disk()? else {
            return Ok(WorkspaceSession::default());
        };
        let session = WorkspaceSession::decode(&bytes);
        let session = session.with_context(|| self.path.display().to_string())?;
        self.revision = Some(awp_workspace::digest(&bytes));
        Ok(session)
    }

    pub fn save(&mut self, session: &WorkspaceSession) -> Result<()> {
        if let Some(bytes) = self.on_disk()? {
            let is_ours = self.revision == Some(awp_workspace::digest(&bytes));
            ensure!(is_ours, tr_studio!(session_changed));
        }
        let bytes = session.encode()?;
        save_private(&self.path, &bytes)?;
        self.revision = Some(awp_workspace::digest(&bytes));
        Ok(())
    }
}

pub(crate) fn save_private(path: &Path, content: &[u8]) -> Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let directory = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(directory)?;
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let (temp, mut file) = loop {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let temp = directory.join(format!(".awp-{}-{id}.tmp", std::process::id()));
        match options.open(&temp) {
            Ok(file) => break (temp, file),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.into()),
        }
    };
    let replace = || -> std::io::Result<()> {
        file.write_all(content)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)
    };
    let result = replace();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result.with_context(|| path.display().to_string())
}
