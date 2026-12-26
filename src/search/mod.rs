use crate::filesystem::location::Location;
use gio::prelude::*;
use std::io;
use std::sync::atomic::{AtomicU64, Ordering};

pub fn search_recursive(root: &Location, query: &str) -> io::Result<Vec<Location>> {
    let generation = AtomicU64::new(0);
    search_recursive_cancellable(root, query, &generation, 0)
}

pub fn search_recursive_cancellable(
    root: &Location,
    query: &str,
    generation: &AtomicU64,
    expected_generation: u64,
) -> io::Result<Vec<Location>> {
    let mut found = Vec::new();
    let query = query.to_lowercase();
    search_directory(root, &query, &mut found, generation, expected_generation)?;
    Ok(found)
}

fn search_directory(
    root: &Location,
    query: &str,
    found: &mut Vec<Location>,
    generation: &AtomicU64,
    expected_generation: u64,
) -> io::Result<()> {
    check_generation(generation, expected_generation)?;
    let root_file = root.to_file();
    let enumerator = root_file
        .enumerate_children(
            "standard::name,standard::type",
            gio::FileQueryInfoFlags::NOFOLLOW_SYMLINKS,
            gio::Cancellable::NONE,
        )
        .map_err(to_io_error)?;
    while let Some(info) = enumerator
        .next_file(gio::Cancellable::NONE)
        .map_err(to_io_error)?
    {
        check_generation(generation, expected_generation)?;
        let name = info.name().to_string_lossy().to_string();
        let path = Location::from_file(enumerator.child(&info));
        if info.file_type() == gio::FileType::SymbolicLink {
            continue;
        }
        if name.to_lowercase().contains(query) {
            found.push(path.clone());
        }
        if info.file_type() == gio::FileType::Directory {
            search_directory(&path, query, found, generation, expected_generation)?;
        }
    }
    Ok(())
}

fn check_generation(generation: &AtomicU64, expected_generation: u64) -> io::Result<()> {
    if generation.load(Ordering::Relaxed) != expected_generation {
        Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "Búsqueda cancelada",
        ))
    } else {
        Ok(())
    }
}

fn to_io_error(error: glib::Error) -> io::Error {
    io::Error::other(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn recursively_finds_names() {
        let dir = tempdir().unwrap();
        fs::create_dir(dir.path().join("nested")).unwrap();
        fs::write(dir.path().join("nested").join("report.txt"), b"test").unwrap();
        let root = Location::from_path(dir.path());
        let found = search_recursive(&root, "REPORT").unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].local_path(),
            Some(dir.path().join("nested").join("report.txt").as_path())
        );
    }

    #[test]
    fn cancels_stale_searches() {
        let dir = tempdir().unwrap();
        let generation = AtomicU64::new(2);
        let root = Location::from_path(dir.path());
        let result = search_recursive_cancellable(&root, "anything", &generation, 1);
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::Interrupted);
    }
}
