use gdk_pixbuf::Pixbuf;
use gtk4 as gtk;
use gtk4::gdk;
use std::path::{Path, PathBuf};

/// Información extraída de un archivo `.desktop` dentro de la sección `[Desktop Entry]`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DesktopInfo {
    pub icon: Option<String>,
    pub name: Option<String>,
}

/// Lee un archivo `.desktop` línea por línea y extrae `Icon=` y `Name=`
/// de la sección `[Desktop Entry]`. Nunca hace panic: si el archivo no
/// es legible o está malformado devuelve `DesktopInfo` vacío.
pub fn resolve_desktop_entry(path: &Path) -> DesktopInfo {
    let content = match std::fs::read_to_string(path) {
        Ok(c) => c,
        Err(_) => return DesktopInfo::default(),
    };

    let mut in_desktop_entry = false;
    let mut icon = None;
    let mut name = None;

    for line in content.lines() {
        let line = line.trim();

        if line.starts_with('[') && line.ends_with(']') {
            in_desktop_entry = line == "[Desktop Entry]";
            continue;
        }

        if !in_desktop_entry {
            continue;
        }

        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        if let Some((key, value)) = line.split_once('=') {
            let key = key.trim();
            let value = value.trim();

            match key {
                "Icon" => {
                    if !value.is_empty() {
                        icon = Some(value.to_string());
                    }
                }
                "Name" => {
                    if !value.is_empty() {
                        name = Some(value.to_string());
                    }
                }
                _ => {}
            }
        }
    }

    DesktopInfo { icon, name }
}

const IMAGE_EXTENSIONS: &[&str] = &["png", "svg", "xpm", "ico"];

fn is_image_file(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| IMAGE_EXTENSIONS.contains(&&ext.to_lowercase()[..]))
}

/// Devuelve las rutas base estándar de iconos de Linux (hicolor y pixmaps).
fn standard_icon_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(home) = dirs::home_dir() {
        dirs.push(home.join(".local/share/icons/hicolor"));
        dirs.push(home.join(".local/share/flatpak/exports/share/icons/hicolor"));
    }
    dirs.push(PathBuf::from("/var/lib/flatpak/exports/share/icons/hicolor"));
    dirs.push(PathBuf::from("/usr/share/icons/hicolor"));
    dirs.push(PathBuf::from("/usr/share/pixmaps"));
    dirs
}

/// Busca manualmente `<icon_name>.png` o `<icon_name>.svg` en los directorios
/// estándar de iconos de Linux (scalable/apps, 256x256/apps, ...).
fn find_icon_file(icon_name: &str) -> Option<PathBuf> {
    let size_dirs = [
        "scalable/apps",
        "256x256/apps",
        "128x128/apps",
        "64x64/apps",
        "48x48/apps",
    ];

    for base in standard_icon_dirs() {
        for size_dir in &size_dirs {
            for ext in ["png", "svg"] {
                let p = base.join(size_dir).join(format!("{icon_name}.{ext}"));
                if p.is_file() {
                    return Some(p);
                }
            }
        }
        for ext in ["png", "svg", "xpm", "ico"] {
            let p = base.join(format!("{icon_name}.{ext}"));
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

/// Resuelve el valor de `Icon=` de un archivo `.desktop` a un `gtk::Image`.
///
/// Prioridad:
/// 1. Si es una ruta absoluta o relativa que existe en disco y tiene extensión
///    de imagen (.png, .svg, .xpm, .ico) → se carga directamente escalada.
/// 2. Si es un nombre de tema (sin `/`) → se prueba con `IconTheme::has_icon()`.
/// 3. Si no está en el tema, se busca manualmente en rutas estándar de Linux.
/// 4. Si no se encuentra en ningún sitio → devuelve `None` (el llamador usa
///    el icono genérico de aplicación).
pub fn resolve_desktop_icon(icon_value: &str, pixel_size: i32) -> Option<gtk::Image> {
    let display = gtk::gdk::Display::default()?;
    let icon_theme = gtk::IconTheme::for_display(&display);

    let path = Path::new(icon_value);

    // ── Caso 1: ruta de archivo absoluta o relativa existente ──
    if icon_value.contains('/') || icon_value.contains('\\') {
        let candidate = if path.is_absolute() {
            path.to_path_buf()
        } else {
            PathBuf::from(icon_value)
        };
        if candidate.is_file() && is_image_file(&candidate) {
            return Pixbuf::from_file_at_scale(&candidate, pixel_size, pixel_size, true)
                .ok()
                .map(|pixbuf| {
                    let texture = gdk::Texture::for_pixbuf(&pixbuf);
                    let image = gtk::Image::from_paintable(Some(&texture));
                    image.set_pixel_size(pixel_size);
                    image
                });
        }
    }

    // ── Caso 2: nombre de icono de tema ──
    if icon_theme.has_icon(icon_value) {
        let image = gtk::Image::from_icon_name(icon_value);
        image.set_pixel_size(pixel_size);
        return Some(image);
    }

    // ── Caso 3: búsqueda manual en rutas estándar ──
    if let Some(found_path) = find_icon_file(icon_value) {
        return Pixbuf::from_file_at_scale(&found_path, pixel_size, pixel_size, true)
            .ok()
            .map(|pixbuf| {
                let texture = gdk::Texture::for_pixbuf(&pixbuf);
                let image = gtk::Image::from_paintable(Some(&texture));
                image.set_pixel_size(pixel_size);
                image
            });
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    fn write_desktop(dir: &std::path::Path, filename: &str, content: &str) -> std::path::PathBuf {
        let p = dir.join(filename);
        fs::write(&p, content).unwrap();
        p
    }

    #[test]
    fn extracts_icon_and_name_from_desktop_entry() {
        let dir = tempdir().unwrap();
        let path = write_desktop(
            dir.path(),
            "test.desktop",
            "[Desktop Entry]\nName=Mi Aplicación\nIcon=mi-icono\nType=Application\n",
        );
        let info = resolve_desktop_entry(&path);
        assert_eq!(info.name, Some("Mi Aplicación".to_string()));
        assert_eq!(info.icon, Some("mi-icono".to_string()));
    }

    #[test]
    fn ignores_lines_outside_desktop_entry_section() {
        let dir = tempdir().unwrap();
        let path = write_desktop(
            dir.path(),
            "test.desktop",
            "[Desktop Action]\nIcon=wrong-icon\n\n[Desktop Entry]\nName=Correcta\nIcon=correcto\n",
        );
        let info = resolve_desktop_entry(&path);
        assert_eq!(info.name, Some("Correcta".to_string()));
        assert_eq!(info.icon, Some("correcto".to_string()));
    }

    #[test]
    fn handles_unreadable_file_gracefully() {
        let info = resolve_desktop_entry(Path::new("/no/existe/archivo.desktop"));
        assert_eq!(info, DesktopInfo::default());
    }

    #[test]
    fn handles_empty_file_gracefully() {
        let dir = tempdir().unwrap();
        let path = write_desktop(dir.path(), "empty.desktop", "");
        let info = resolve_desktop_entry(&path);
        assert_eq!(info, DesktopInfo::default());
    }
}
