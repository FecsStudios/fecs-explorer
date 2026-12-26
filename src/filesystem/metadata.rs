use chrono::{DateTime, Local};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct Metadata {
    pub len: u64,
    pub is_dir: bool,
    pub modified: Option<DateTime<Local>>,
    pub readonly: bool,
}

pub fn read(path: &Path) -> std::io::Result<Metadata> {
    let metadata = fs::symlink_metadata(path)?;
    let modified = metadata.modified().ok().map(DateTime::<Local>::from);
    Ok(Metadata {
        len: metadata.len(),
        is_dir: metadata.is_dir(),
        modified,
        readonly: metadata.permissions().readonly(),
    })
}
