use crate::filesystem::location::Location;
use gio::prelude::*;
use std::io;

pub fn move_to_trash(path: &Location) -> io::Result<()> {
    let file = path.to_file();
    let info = file
        .query_info(
            "standard::type",
            gio::FileQueryInfoFlags::NOFOLLOW_SYMLINKS,
            gio::Cancellable::NONE,
        )
        .map_err(|error| io::Error::other(error.to_string()))?;
    if info.file_type() == gio::FileType::SymbolicLink {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "No se envían enlaces simbólicos a la papelera",
        ));
    }
    file.trash(gio::Cancellable::NONE)
        .map_err(|error| io::Error::other(error.to_string()))
}
