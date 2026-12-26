use gdk_pixbuf::{InterpType, Pixbuf};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::Path;

pub fn is_supported_image(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| {
            matches!(
                extension.to_lowercase().as_str(),
                "jpg" | "jpeg" | "png" | "gif" | "bmp" | "tif" | "tiff" | "webp" | "avif"
            )
        })
        .unwrap_or(false)
}

pub fn is_supported_preview(path: &Path) -> bool {
    if is_supported_image(path) {
        return true;
    }
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            matches!(
                extension.to_lowercase().as_str(),
                "pdf"
                    | "mp4"
                    | "mkv"
                    | "mov"
                    | "avi"
                    | "webm"
                    | "wmv"
                    | "flv"
                    | "m4v"
                    | "mpeg"
                    | "mpg"
                    | "ogv"
            )
        })
}

pub fn thumbnail(path: &Path, size: i32) -> Option<Pixbuf> {
    let cache_dir = dirs::cache_dir()?.join("fecs-explorer").join("thumbnails");
    std::fs::create_dir_all(&cache_dir).ok()?;

    let mut hasher = DefaultHasher::new();
    path.to_string_lossy().hash(&mut hasher);
    if let Ok(metadata) = std::fs::metadata(path) {
        if let Ok(modified) = metadata.modified() {
            modified.hash(&mut hasher);
        }
        metadata.len().hash(&mut hasher);
    }
    let cache_path = cache_dir.join(format!("{:x}.png", hasher.finish()));

    if cache_path.is_file() {
        if let Ok(pixbuf) = Pixbuf::from_file_at_scale(&cache_path, size, size, true) {
            return Some(pixbuf);
        }
    }

    let pixbuf = if is_supported_image(path) {
        Pixbuf::from_file_at_scale(path, size, size, true).ok()?
    } else {
        external_thumbnail(path, size, &cache_dir)?
    };
    let thumbnail = pixbuf.scale_simple(size, size, InterpType::Bilinear)?;
    let _ = thumbnail.savev(&cache_path, "png", &[]);
    Some(thumbnail)
}

fn external_thumbnail(path: &Path, size: i32, cache_dir: &Path) -> Option<Pixbuf> {
    let output_dir = tempfile::Builder::new()
        .prefix("fecs-explorer-preview-")
        .tempdir_in(cache_dir)
        .ok()?;
    let output = output_dir.path().join("thumbnail.png");
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();

    let result = if extension == "pdf" {
        let output_prefix = output_dir.path().join("page");
        std::process::Command::new("pdftoppm")
            .args(["-f", "1", "-l", "1", "-singlefile", "-png", "-scale-to"])
            .arg(size.to_string())
            .arg(path)
            .arg(&output_prefix)
            .status()
            .ok()?
    } else {
        std::process::Command::new("ffmpegthumbnailer")
            .arg("-i")
            .arg(path)
            .arg("-o")
            .arg(&output)
            .arg("-s")
            .arg(size.to_string())
            .arg("-q")
            .arg("8")
            .status()
            .ok()?
    };
    if !result.success() {
        return None;
    }

    let generated = if extension == "pdf" {
        output_dir.path().join("page.png")
    } else {
        output
    };
    Pixbuf::from_file_at_scale(generated, size, size, true).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_common_images() {
        assert!(is_supported_image(Path::new("photo.JPG")));
        assert!(is_supported_image(Path::new("image.webp")));
        assert!(!is_supported_image(Path::new("document.txt")));
    }

    #[test]
    fn recognizes_pdf_and_video_previews() {
        assert!(is_supported_preview(Path::new("report.PDF")));
        assert!(is_supported_preview(Path::new("movie.mkv")));
        assert!(!is_supported_preview(Path::new("archive.zip")));
    }
}
