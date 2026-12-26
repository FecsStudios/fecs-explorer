use gio::prelude::*;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Location {
    Local(PathBuf),
    Uri(String),
}

impl Location {
    pub fn from_path(path: impl Into<PathBuf>) -> Self {
        Self::Local(path.into())
    }

    pub fn from_user_input(value: &str) -> Self {
        if let Some((scheme, _)) = value.split_once(':')
            && !scheme.is_empty()
            && scheme.as_bytes()[0].is_ascii_alphabetic()
            && scheme
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'.' | b'-'))
        {
            return Self::from_file(gio::File::for_uri(value));
        }

        Self::Local(PathBuf::from(value))
    }

    pub fn from_file(file: gio::File) -> Self {
        match file.path() {
            Some(path) => Self::Local(path),
            None => Self::Uri(file.uri().to_string()),
        }
    }

    pub fn to_file(&self) -> gio::File {
        match self {
            Self::Local(path) => gio::File::for_path(path),
            Self::Uri(uri) => gio::File::for_uri(uri),
        }
    }

    pub fn local_path(&self) -> Option<&Path> {
        match self {
            Self::Local(path) => Some(path),
            Self::Uri(_) => None,
        }
    }

    pub fn display(&self) -> String {
        match self {
            Self::Local(path) => path.display().to_string(),
            Self::Uri(uri) => uri.clone(),
        }
    }

    pub fn parent(&self) -> Option<Self> {
        self.to_file().parent().map(Self::from_file)
    }

    pub fn child(&self, name: &str) -> Self {
        Self::from_file(self.to_file().child(name))
    }

    pub fn basename(&self) -> Option<String> {
        self.to_file()
            .basename()
            .map(|name| name.to_string_lossy().to_string())
    }

    pub fn extension(&self) -> Option<String> {
        self.basename()
            .and_then(|name| Path::new(&name).extension()?.to_str().map(str::to_owned))
    }

    pub fn is_directory(&self) -> Result<bool, glib::Error> {
        self.to_file()
            .query_info(
                gio::FILE_ATTRIBUTE_STANDARD_TYPE,
                gio::FileQueryInfoFlags::NONE,
                gio::Cancellable::NONE,
            )
            .map(|info| info.file_type() == gio::FileType::Directory)
    }

    pub fn is_symlink(&self) -> Result<bool, glib::Error> {
        self.to_file()
            .query_info(
                "standard::type",
                gio::FileQueryInfoFlags::NOFOLLOW_SYMLINKS,
                gio::Cancellable::NONE,
            )
            .map(|info| info.file_type() == gio::FileType::SymbolicLink)
    }

    pub fn contains(&self, descendant: &Self) -> bool {
        descendant.to_file().has_prefix(&self.to_file())
    }
}

impl From<PathBuf> for Location {
    fn from(path: PathBuf) -> Self {
        Self::Local(path)
    }
}

impl Serialize for Location {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.display())
    }
}

impl<'de> Deserialize<'de> for Location {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        Ok(Self::from_user_input(&value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_file_uris_resolve_to_paths() {
        let location = Location::from_user_input("file:///tmp/fecs%20files");
        assert_eq!(location, Location::Local(PathBuf::from("/tmp/fecs files")));
    }

    #[test]
    fn remote_locations_keep_their_uri_and_join_as_uri_children() {
        let location = Location::from_user_input("sftp://example.test/home/user");
        let child = location.child("report.txt");

        assert_eq!(location.local_path(), None);
        assert_eq!(
            child,
            Location::Uri("sftp://example.test/home/user/report.txt".to_string())
        );
        assert_eq!(
            child.parent(),
            Some(Location::Uri("sftp://example.test/home/user".to_string()))
        );
    }

    #[test]
    fn paths_without_a_uri_scheme_remain_local() {
        let location = Location::from_user_input("/tmp/fecs");
        assert_eq!(location, Location::Local(PathBuf::from("/tmp/fecs")));
    }

    #[test]
    fn settings_location_strings_keep_backward_compatibility_and_uris() {
        let old_path: Location = serde_json::from_str(r#""/tmp/fecs""#).unwrap();
        let remote: Location = serde_json::from_str(r#""smb://server/share/folder""#).unwrap();

        assert_eq!(old_path, Location::Local(PathBuf::from("/tmp/fecs")));
        assert_eq!(
            serde_json::to_string(&remote).unwrap(),
            r#""smb://server/share/folder""#
        );
    }
}
