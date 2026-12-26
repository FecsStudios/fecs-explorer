use super::preview::{PlanItem, PlanStatus};
use std::fs;
use std::io;

#[derive(Debug)]
pub struct ExecuteResult {
    pub moved: usize,
    pub skipped: usize,
    pub errors: Vec<String>,
    pub records: Vec<super::history::MoveRecord>,
}

pub fn execute(items: &[PlanItem]) -> io::Result<ExecuteResult> {
    let mut result = ExecuteResult {
        moved: 0,
        skipped: 0,
        errors: Vec::new(),
        records: Vec::new(),
    };

    for item in items {
        if !matches!(item.status, PlanStatus::Ready) {
            result.skipped += 1;
            continue;
        }
        let Some(destination) = &item.destination else {
            result.skipped += 1;
            continue;
        };
        if destination == &item.source || destination.starts_with(&item.source) {
            result.skipped += 1;
            result.errors.push(format!(
                "Destino igual o dentro del archivo de origen, omitido: {}",
                item.source.display()
            ));
            continue;
        }
        let already_in_own_category = item
            .source
            .parent()
            .zip(destination.parent())
            .and_then(|(from, to)| {
                let from_name = from.file_name()?.to_string_lossy().to_lowercase();
                let to_name = to.file_name()?.to_string_lossy().to_lowercase();
                Some(from_name == to_name && (to.starts_with(from) || from.starts_with(to)))
            })
            .unwrap_or(false);
        if already_in_own_category {
            result.skipped += 1;
            result.errors.push(format!(
                "El archivo ya está en su categoría, omitido: {}",
                item.source.display()
            ));
            continue;
        }
        if item.source.is_symlink() {
            result.skipped += 1;
            result.errors.push(format!(
                "Enlace simbólico omitido: {}",
                item.source.display()
            ));
            continue;
        }
        if destination.exists() {
            result.skipped += 1;
            continue;
        }
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        match fs::rename(&item.source, destination) {
            Ok(()) => {
                result.moved += 1;
                result.records.push(super::history::MoveRecord {
                    source: item.source.clone(),
                    destination: destination.clone(),
                });
            }
            Err(error) => result
                .errors
                .push(format!("{}: {}", item.source.display(), error)),
        }
    }
    Ok(result)
}
