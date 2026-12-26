use serde::{Deserialize, Serialize};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MoveRecord {
    pub source: PathBuf,
    pub destination: PathBuf,
}

pub fn save_batch(destination_dir: &Path, records: &[MoveRecord]) -> std::io::Result<()> {
    std::fs::create_dir_all(destination_dir)?;
    let path = destination_dir.join("fecs-last-organization.json");
    write_records(&path, records)
}

pub fn write_records(path: &Path, records: &[MoveRecord]) -> io::Result<()> {
    let data = serde_json::to_vec_pretty(records).map_err(io::Error::other)?;
    let parent = path.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "El historial no tiene carpeta padre",
        )
    })?;
    std::fs::create_dir_all(parent)?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    temporary.write_all(&data)?;
    temporary
        .persist(path)
        .map(|_| ())
        .map_err(|error| error.error)
}
