use super::history::MoveRecord;
use std::fs;
use std::io;
use std::path::Path;

#[derive(Debug)]
pub struct UndoResult {
    pub restored: usize,
    pub skipped: usize,
    pub errors: Vec<String>,
}

pub fn undo(records_path: &Path) -> io::Result<UndoResult> {
    let records: Vec<MoveRecord> = serde_json::from_slice(&fs::read(records_path)?)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    let mut result = UndoResult {
        restored: 0,
        skipped: 0,
        errors: Vec::new(),
    };
    let mut remaining = Vec::new();
    for record in records.iter().rev() {
        if record.destination.exists() && record.source.exists() {
            result.skipped += 1;
            result
                .errors
                .push(format!("Conflicto: {}", record.source.display()));
            remaining.push(record.clone());
            continue;
        }
        if !record.destination.exists() {
            result.skipped += 1;
            continue;
        }
        if let Some(parent) = record.source.parent() {
            if let Err(error) = fs::create_dir_all(parent) {
                result.skipped += 1;
                result.errors.push(format!("{}: {error}", parent.display()));
                remaining.push(record.clone());
                continue;
            }
        }
        match fs::rename(&record.destination, &record.source) {
            Ok(()) => result.restored += 1,
            Err(error) => {
                result.skipped += 1;
                result
                    .errors
                    .push(format!("{}: {error}", record.source.display()));
                remaining.push(record.clone());
            }
        }
    }
    remaining.reverse();
    if remaining.is_empty() {
        match fs::remove_file(records_path) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => result
                .errors
                .push(format!("No se eliminó el historial: {error}")),
        }
    } else {
        super::history::write_records(records_path, &remaining)?;
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::organizer::history::{MoveRecord, write_records};
    use tempfile::tempdir;

    #[test]
    fn preserves_records_that_conflict_and_retries_only_those() {
        let directory = tempdir().unwrap();
        let source = directory.path().join("source.txt");
        let destination = directory.path().join("destination.txt");
        let records_path = directory.path().join("history.json");
        fs::write(&source, b"new source").unwrap();
        fs::write(&destination, b"organized copy").unwrap();
        write_records(
            &records_path,
            &[MoveRecord {
                source: source.clone(),
                destination: destination.clone(),
            }],
        )
        .unwrap();

        let result = undo(&records_path).unwrap();
        let remaining: Vec<MoveRecord> =
            serde_json::from_slice(&fs::read(&records_path).unwrap()).unwrap();

        assert_eq!(result.skipped, 1);
        assert_eq!(remaining.len(), 1);
        assert_eq!(fs::read(source).unwrap(), b"new source");
        assert_eq!(fs::read(destination).unwrap(), b"organized copy");
    }

    #[test]
    fn removes_history_after_successful_undo() {
        let directory = tempdir().unwrap();
        let source = directory.path().join("source.txt");
        let destination = directory.path().join("destination.txt");
        let records_path = directory.path().join("history.json");
        fs::write(&destination, b"organized").unwrap();
        write_records(
            &records_path,
            &[MoveRecord {
                source: source.clone(),
                destination: destination.clone(),
            }],
        )
        .unwrap();

        let result = undo(&records_path).unwrap();

        assert_eq!(result.restored, 1);
        assert_eq!(fs::read(source).unwrap(), b"organized");
        assert!(!records_path.exists());
    }
}
