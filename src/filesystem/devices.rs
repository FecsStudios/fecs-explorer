use crate::filesystem::location::Location;
use gio::prelude::*;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

const SYSTEM_MOUNTPOINTS: &[&str] = &[
    "/proc",
    "/sys",
    "/dev",
    "/run",
    "/etc",
    "/usr",
    "/var",
    "/tmp",
    "/opt",
    "/srv",
    "/root",
    "/boot",
    "/boot/efi",
    "/efi",
];

const PSEUDO_FILESYSTEMS: &[&str] = &[
    "tmpfs",
    "proc",
    "sysfs",
    "devtmpfs",
    "cgroup",
    "cgroup2",
    "overlay",
    "squashfs",
    "devpts",
    "securityfs",
    "efivarfs",
    "bpf",
    "mqueue",
    "configfs",
    "tracefs",
    "debugfs",
    "hugetlbfs",
    "fusectl",
    "pstore",
    "autofs",
    "binfmt_misc",
    "nsfs",
    "ramfs",
];

#[derive(Clone)]
pub struct Drive {
    pub name: String,
    pub location: Location,
    pub mounted: bool,
    pub source: Option<String>,
    pub volume: Option<gio::Volume>,
}

impl Drive {
    fn new(name: String, location: Location, mounted: bool) -> Self {
        Self {
            name,
            location,
            mounted,
            source: None,
            volume: None,
        }
    }

    pub fn icon_name(&self) -> &'static str {
        let text = format!(
            "{} {} {}",
            self.name,
            self.location.display(),
            self.source.as_deref().unwrap_or_default()
        )
        .to_lowercase();
        if text.contains("usb") || text.contains("/media/") || text.contains("/run/media/") {
            "drive-removable-media-usb"
        } else if text.contains("dvd") || text.contains("optical") || text.contains("cd-") {
            "drive-optical"
        } else {
            "drive-harddisk"
        }
    }
}

#[allow(dead_code)]
pub fn mount_points() -> Vec<(String, Location)> {
    drives()
        .into_iter()
        .map(|drive| (drive.name, drive.location))
        .collect()
}

pub fn drives() -> Vec<Drive> {
    let mut found = Vec::new();
    let mut seen = HashSet::new();

    for drive in proc_mount_drives() {
        push_unique(&mut found, &mut seen, drive);
    }

    let monitor = gio::VolumeMonitor::get();
    for mount in monitor.mounts() {
        let mut drive = Drive::new(
            mount.name().to_string(),
            Location::from_file(mount.root()),
            true,
        );
        drive.volume = mount.volume();
        push_unique(&mut found, &mut seen, drive);
    }

    for volume in monitor.volumes() {
        let location = location_for_volume(&volume);
        if seen.contains(&location) {
            continue;
        }
        let mut drive = Drive::new(volume.name().to_string(), location, volume.get_mount().is_some());
        drive.volume = Some(volume);
        push_unique(&mut found, &mut seen, drive);
    }

    found
}

fn push_unique(found: &mut Vec<Drive>, seen: &mut HashSet<Location>, drive: Drive) {
    if seen.insert(drive.location.clone()) {
        found.push(drive);
    }
}

fn location_for_volume(volume: &gio::Volume) -> Location {
    if let Some(mount) = volume.get_mount() {
        return Location::from_file(mount.root());
    }
    if let Some(root) = volume.activation_root() {
        return Location::from_file(root);
    }
    if let Some(device) = volume.identifier("unix-device") {
        return Location::from_path(device.as_str());
    }
    Location::from_path("/")
}

fn proc_mount_drives() -> Vec<Drive> {
    let Ok(contents) = fs::read_to_string("/proc/mounts") else {
        return Vec::new();
    };
    let mut drives = Vec::new();
    let mut seen = HashSet::new();
    for line in contents.lines() {
        let mut columns = line.split_whitespace();
        let Some(source) = columns.next() else {
            continue;
        };
        let Some(mountpoint) = columns.next() else {
            continue;
        };
        let Some(filesystem) = columns.next() else {
            continue;
        };
        if PSEUDO_FILESYSTEMS.contains(&filesystem) {
            continue;
        }
        let path = PathBuf::from(mountpoint.replace("\\040", " "));
        if !visible_mountpoint(&path) || !seen.insert(path.clone()) {
            continue;
        }
        let mut drive = Drive::new(label_for(&path, source), Location::from_path(path), true);
        drive.source = Some(source.to_string());
        drives.push(drive);
    }
    drives
}

fn visible_mountpoint(path: &Path) -> bool {
    if path == Path::new("/") {
        return true;
    }
    let text = path.to_string_lossy();
    if SYSTEM_MOUNTPOINTS.contains(&text.as_ref()) {
        return false;
    }
    if text.starts_with("/mnt/") || text.starts_with("/media/") || text.starts_with("/run/media/") {
        return true;
    }
    path.parent() == Some(Path::new("/"))
}

fn label_for(mountpoint: &Path, source: &str) -> String {
    if mountpoint == Path::new("/") {
        return "Sistema".to_string();
    }
    if let Some(label) = label_from_udev(source) {
        return label;
    }
    let name = mountpoint
        .file_name()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_default();
    if name.is_empty() {
        source.to_string()
    } else {
        name
    }
}

fn label_from_udev(source: &str) -> Option<String> {
    let device = fs::canonicalize(source).ok()?;
    let entries = fs::read_dir("/dev/disk/by-label").ok()?;
    for entry in entries.flatten() {
        if fs::canonicalize(entry.path()).ok().as_deref() == Some(device.as_path()) {
            return Some(entry.file_name().to_string_lossy().into_owned());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pseudo_filesystems_are_filtered_by_filesystem_type() {
        assert!(PSEUDO_FILESYSTEMS.contains(&"tmpfs"));
        assert!(PSEUDO_FILESYSTEMS.contains(&"proc"));
        assert!(PSEUDO_FILESYSTEMS.contains(&"squashfs"));
        assert!(!PSEUDO_FILESYSTEMS.contains(&"ext4"));
        assert!(!PSEUDO_FILESYSTEMS.contains(&"btrfs"));
    }

    #[test]
    fn only_user_visible_mountpoints_are_listed() {
        assert!(visible_mountpoint(Path::new("/")));
        assert!(visible_mountpoint(Path::new("/mnt/Games")));
        assert!(!visible_mountpoint(Path::new("/proc")));
        assert!(!visible_mountpoint(Path::new("/boot")));
        assert!(!visible_mountpoint(Path::new("/boot/efi")));
        assert!(!visible_mountpoint(Path::new("/efi")));
        assert!(!visible_mountpoint(Path::new("/var/log")));
    }
}
