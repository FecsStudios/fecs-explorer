use crate::filesystem::desktop::resolve_desktop_entry;
use crate::filesystem::location::Location;
use gio::prelude::*;
use std::io;
use std::time::{Duration, UNIX_EPOCH};

const INFO_ATTRIBUTES: &str = "standard::name,standard::type,standard::size,time::modified";

#[derive(Debug, Clone)]
pub struct FileEntry {
    pub name: String,
    pub path: Location,
    pub is_dir: bool,
    pub size_label: String,
    pub size_bytes: u64,
    pub modified: Option<std::time::SystemTime>,
    /// Valor de `Icon=` extraído del archivo `.desktop` (si aplica).
    pub desktop_icon: Option<String>,
    /// Valor de `Name=` extraído del archivo `.desktop` (si aplica).
    pub desktop_name: Option<String>,
}

fn to_io_error(error: glib::Error) -> io::Error {
    io::Error::other(error.to_string())
}

pub fn read_directory(path: &Location) -> io::Result<Vec<FileEntry>> {
    let file = path.to_file();
    let enumerator = file
        .enumerate_children(
            INFO_ATTRIBUTES,
            gio::FileQueryInfoFlags::NONE,
            gio::Cancellable::NONE,
        )
        .map_err(to_io_error)?;
    let mut entries = Vec::new();
    while let Some(info) = enumerator
        .next_file(gio::Cancellable::NONE)
        .map_err(to_io_error)?
    {
        entries.push(entry_from_info(
            &Location::from_file(enumerator.child(&info)),
            info.name().to_string_lossy().as_ref(),
            &info,
        ));
    }
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(entries)
}

pub fn entry_for_path(path: &Location) -> io::Result<FileEntry> {
    let info = path
        .to_file()
        .query_info(
            INFO_ATTRIBUTES,
            gio::FileQueryInfoFlags::NONE,
            gio::Cancellable::NONE,
        )
        .map_err(to_io_error)?;
    let name = path.basename().unwrap_or_else(|| path.display());
    Ok(entry_from_info(path, &name, &info))
}

fn entry_from_info(path: &Location, name: &str, info: &gio::FileInfo) -> FileEntry {
    let is_dir = info.file_type() == gio::FileType::Directory;
    let size_bytes = info.size().max(0) as u64;
    let modified = (info.attribute_uint64("time::modified") > 0)
        .then(|| UNIX_EPOCH + Duration::from_secs(info.attribute_uint64("time::modified")));

    // Extraer información de archivo .desktop si aplica
    let (desktop_icon, desktop_name) = if path.extension().map(|e| e == "desktop").unwrap_or(false) {
        if let Some(local_path) = path.local_path() {
            let desktop_info = resolve_desktop_entry(local_path);
            (desktop_info.icon, desktop_info.name)
        } else {
            (None, None)
        }
    } else {
        (None, None)
    };

    FileEntry {
        name: name.to_string(),
        path: path.clone(),
        is_dir,
        size_label: if is_dir {
            "Carpeta".to_string()
        } else {
            human_size(size_bytes)
        },
        size_bytes,
        modified,
        desktop_icon,
        desktop_name,
    }
}

pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

pub fn create_folder(path: &Location) -> io::Result<()> {
    path.to_file()
        .make_directory(gio::Cancellable::NONE)
        .map_err(to_io_error)
}

pub fn copy_path(source: &Location, destination: &Location) -> io::Result<()> {
    let source_file = source.to_file();
    let destination_file = destination.to_file();
    if destination_file.query_exists(gio::Cancellable::NONE) {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "El destino ya existe",
        ));
    }

    let info = source_file
        .query_info(
            "standard::type",
            gio::FileQueryInfoFlags::NOFOLLOW_SYMLINKS,
            gio::Cancellable::NONE,
        )
        .map_err(to_io_error)?;
    if info.file_type() == gio::FileType::Directory {
        destination_file
            .make_directory(gio::Cancellable::NONE)
            .map_err(to_io_error)?;
        let enumerator = source_file
            .enumerate_children(
                "standard::name",
                gio::FileQueryInfoFlags::NOFOLLOW_SYMLINKS,
                gio::Cancellable::NONE,
            )
            .map_err(to_io_error)?;
        while let Some(child_info) = enumerator
            .next_file(gio::Cancellable::NONE)
            .map_err(to_io_error)?
        {
            let name = child_info.name();
            copy_path(
                &Location::from_file(enumerator.child(&child_info)),
                &Location::from_file(destination_file.child(name)),
            )?;
        }
        Ok(())
    } else {
        source_file
            .copy(
                &destination_file,
                gio::FileCopyFlags::NONE,
                gio::Cancellable::NONE,
                None,
            )
            .map_err(to_io_error)
    }
}

pub fn move_path(source: &Location, destination: &Location) -> io::Result<()> {
    let source_file = source.to_file();
    let destination_file = destination.to_file();
    if destination_file.query_exists(gio::Cancellable::NONE) {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "El destino ya existe",
        ));
    }
    source_file
        .move_(
            &destination_file,
            gio::FileCopyFlags::NONE,
            gio::Cancellable::NONE,
            None,
        )
        .map_err(to_io_error)
}

pub fn rename_path(source: &Location, destination: &Location) -> io::Result<()> {
    let source_file = source.to_file();
    let destination_file = destination.to_file();
    if destination_file.query_exists(gio::Cancellable::NONE) {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "Ya existe un elemento con ese nombre",
        ));
    }
    let source_parent = source_file.parent();
    let destination_parent = destination_file.parent();
    if source_parent == destination_parent {
        let name = destination
            .basename()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Nombre inválido"))?;
        source_file
            .set_display_name(&name, gio::Cancellable::NONE)
            .map(|_| ())
            .map_err(to_io_error)
    } else {
        move_path(source, destination)
    }
}

pub fn delete_path(path: &Location) -> io::Result<()> {
    let file = path.to_file();
    let info = file
        .query_info(
            "standard::type",
            gio::FileQueryInfoFlags::NOFOLLOW_SYMLINKS,
            gio::Cancellable::NONE,
        )
        .map_err(to_io_error)?;
    if info.file_type() == gio::FileType::Directory {
        let enumerator = file
            .enumerate_children(
                "standard::name",
                gio::FileQueryInfoFlags::NOFOLLOW_SYMLINKS,
                gio::Cancellable::NONE,
            )
            .map_err(to_io_error)?;
        while let Some(child_info) = enumerator
            .next_file(gio::Cancellable::NONE)
            .map_err(to_io_error)?
        {
            delete_path(&Location::from_file(enumerator.child(&child_info)))?;
        }
    }
    file.delete(gio::Cancellable::NONE).map_err(to_io_error)
}

pub fn open_with_default(path: &Location) -> io::Result<()> {
    gio::AppInfo::launch_default_for_uri(path.to_file().uri().as_str(), gio::AppLaunchContext::NONE)
        .map_err(to_io_error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn copies_without_overwriting() {
        let dir = tempdir().unwrap();
        let source = Location::from_path(dir.path().join("source.txt"));
        let destination = Location::from_path(dir.path().join("destination.txt"));
        fs::write(source.local_path().unwrap(), b"data").unwrap();
        copy_path(&source, &destination).unwrap();
        assert_eq!(
            fs::read(destination.local_path().unwrap()).unwrap(),
            b"data"
        );
        assert!(copy_path(&source, &destination).is_err());
    }

    #[test]
    fn copies_nested_directories_without_overwriting() {
        let dir = tempdir().unwrap();
        let source_root = dir.path().join("source");
        let nested = source_root.join("nested");
        fs::create_dir_all(&nested).unwrap();
        fs::write(nested.join("report.txt"), b"report").unwrap();
        let source = Location::from_path(&source_root);
        let destination = Location::from_path(dir.path().join("copy"));

        copy_path(&source, &destination).unwrap();

        let copied = destination.child("nested").child("report.txt");
        assert_eq!(fs::read(copied.local_path().unwrap()).unwrap(), b"report");
        assert!(copy_path(&source, &destination).is_err());
    }

    #[test]
    fn creates_and_reads_directory() {
        let dir = tempdir().unwrap();
        let root = Location::from_path(dir.path());
        let folder = root.child("folder");
        create_folder(&folder).unwrap();
        assert!(folder.is_directory().unwrap());
        assert!(!read_directory(&root).unwrap().is_empty());
    }

    #[test]
    fn renames_and_deletes_without_overwrite() {
        let dir = tempdir().unwrap();
        let source = Location::from_path(dir.path().join("old.txt"));
        let destination = Location::from_path(dir.path().join("new.txt"));
        fs::write(source.local_path().unwrap(), b"data").unwrap();
        rename_path(&source, &destination).unwrap();
        assert_eq!(
            fs::read(destination.local_path().unwrap()).unwrap(),
            b"data"
        );
        delete_path(&destination).unwrap();
        assert!(!destination.to_file().query_exists(gio::Cancellable::NONE));
    }
}
