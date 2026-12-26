use crate::filesystem::desktop::resolve_desktop_icon;
use crate::filesystem::devices::Drive;
use crate::filesystem::location::Location;
use crate::filesystem::operations::{self, FileEntry};
use crate::settings::Settings;
use adw::prelude::*;
use gio::prelude::*;
use gtk4 as gtk;
use gtk4::prelude::*;
use glib::Propagation;
use gdk_pixbuf::PixbufLoader;
use gtk4::gdk;

use libadwaita as adw;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use std::sync::mpsc;
use std::thread;
use crate::update;

#[derive(Clone)]
struct TabState {
    path: Location,
    back: Vec<Location>,
    forward: Vec<Location>,
}

/// Modo de selección durante el arrastre de goma (rubberband).
#[derive(Clone, Copy, PartialEq)]
enum RubberbandMode {
    Replace, // Sin teclas: reemplaza la selección
    Toggle,  // Ctrl: invierte el estado de los elementos tocados
    Add,     // Shift: añade los elementos tocados
}

/// Estado de selección por arrastre (rubberband) para una lista de archivos.
#[derive(Clone)]
struct RubberbandState {
    start: Rc<Cell<(f64, f64)>>,
    current: Rc<Cell<(f64, f64)>>,
    active: Rc<Cell<bool>>,
    mode: Rc<Cell<RubberbandMode>>,
    modifiers: Rc<Cell<gtk::gdk::ModifierType>>,
    drawing: Rc<RefCell<Option<gtk::DrawingArea>>>,
    /// Fila ancla para selección por rango (Shift+clic).
    anchor_row: Rc<RefCell<Option<gtk::ListBoxRow>>>,
}

impl RubberbandState {
    fn new() -> Self {
        Self {
            start: Rc::new(Cell::new((0.0, 0.0))),
            current: Rc::new(Cell::new((0.0, 0.0))),
            active: Rc::new(Cell::new(false)),
            mode: Rc::new(Cell::new(RubberbandMode::Replace)),
            modifiers: Rc::new(Cell::new(gtk::gdk::ModifierType::empty())),
            drawing: Rc::new(RefCell::new(None)),
            anchor_row: Rc::new(RefCell::new(None)),
        }
    }
}

#[derive(Clone, Debug)]
struct DistroInfo {
    id: String,
    id_like: String,
    logo: String,
}

fn detect_distro() -> DistroInfo {
    let mut id = "linux".to_string();
    let mut id_like = String::new();
    let mut logo = String::new();

    let content = match std::fs::read_to_string("/etc/os-release") {
        Ok(c) => c,
        Err(_) => return DistroInfo { id, id_like, logo },
    };

    for line in content.lines() {
        let line = line.trim();
        if line.starts_with("ID=") {
            id = line[3..].trim().trim_matches('"').to_lowercase();
        } else if line.starts_with("ID_LIKE=") {
            id_like = line[8..].trim().trim_matches('"').to_lowercase();
        } else if line.starts_with("LOGO=") {
            logo = line[5..].trim().trim_matches('"').to_lowercase();
        }
    }
    DistroInfo { id, id_like, logo }
}

fn detect_distro_info() -> (String, String, String) {
    let info = detect_distro();
    (info.id, info.id_like, info.logo)
}

fn distro_id() -> String {
    detect_distro().id
}

fn build_system_disk_svg() -> String {
    let (_accent, _) = match distro_id().as_str() {
        "cachyos" => (
            "#00e5a3",
            r##"<path d="M3,5 L21,5 L23,15 L21,25 L3,25 Z" fill="#00e5a3"/>
<path d="M3,15 L11,15 L11,17 L3,17 Z" fill="#00b4d8"/>
<rect x="24" y="12" width="4" height="4" rx="1" fill="#00e5a3"/>
<rect x="28" y="16" width="4" height="4" rx="1" fill="#00b4d8"/>"##,
        ),
        "arch" | "manjaro" | "endeavouros" => (
            "#1793d1",
            r##"<path d="M13,2 L17,2 L14,12 Z" fill="#1793d1"/>
<path d="M13,8 L15,8" stroke="white" stroke-width="1.6" stroke-linecap="round"/>"##,
        ),
        "ubuntu" | "kubuntu" | "pop" => (
            "#e95420",
            r##"<circle cx="14" cy="14" r="11" fill="#e95420"/>"##,
        ),
        "linuxmint" => (
            "#87cf3e",
            r##"<circle cx="14" cy="14" r="11" fill="#87cf3e"/>"##,
        ),
        "fedora" | "nobara" => (
            "#294172",
            r##"<circle cx="14" cy="14" r="11" fill="#294172"/>
<text x="11.5" y="17.5" font-family="sans-serif" font-size="14" fill="white" font-weight="bold">f</text>"##,
        ),
        "debian" => (
            "#d70a53",
            r##"<path d="M14,3 A11,11 0 0,1 25,14 A11,11 0 0,1 14,25 A11,11 0 0,1 3,14 Z" fill="#d70a53"/>"##,
        ),
        _ => (
            "#00d4aa",
            r##"<path d="M14,2 L19,4 L19,14 L14,16 L9,14 L9,4 Z" fill="#00d4aa"/>
<circle cx="14" cy="9" r="3" fill="white"/>"##,
        ),
    };

    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <defs>
    <linearGradient id="top" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#f1f5f9"/>
      <stop offset="100%" stop-color="#cbd5e1"/>
    </linearGradient>
    <linearGradient id="side" x1="0%" y1="0%" x2="0%" y2="100%">
      <stop offset="0%" stop-color="#94a3b8"/>
      <stop offset="100%" stop-color="#64748b"/>
    </linearGradient>
  </defs>
  <polygon points="8,51 34,62 58,49 32,38" fill="#000000" opacity="0.28"/>
  <polygon points="8,41 33,29 56,39 31,51" fill="url(#top)" stroke="#e2e8f0" stroke-width="0.6"/>
  <polygon points="31,51 56,39 56,48 31,60" fill="url(#side)"/>
  <polygon points="8,41 31,51 31,60 8,50" fill="#1e293b"/>
  <line x1="12" y1="46" x2="25" y2="52" stroke="#475569" stroke-width="2" stroke-linecap="round"/>
  <circle cx="28" cy="54" r="2" fill="#38bdf8"/>
</svg>"##,
    )
}

const SVG_DRIVE_HOME: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <defs>
    <linearGradient id="top" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#f1f5f9"/>
      <stop offset="100%" stop-color="#cbd5e1"/>
    </linearGradient>
    <linearGradient id="side" x1="0%" y1="0%" x2="0%" y2="100%">
      <stop offset="0%" stop-color="#94a3b8"/>
      <stop offset="100%" stop-color="#64748b"/>
    </linearGradient>
  </defs>
  <polygon points="8,44 34,55 58,42 32,31" fill="#000000" opacity="0.28"/>
  <polygon points="8,33 33,21 56,31 31,43" fill="url(#top)" stroke="#e2e8f0" stroke-width="0.6"/>
  <polygon points="31,43 56,31 56,40 31,52" fill="url(#side)"/>
  <polygon points="8,33 31,43 31,52 8,42" fill="#1e293b"/>
  <line x1="12" y1="38" x2="25" y2="44" stroke="#475569" stroke-width="2" stroke-linecap="round"/>
  <circle cx="28" cy="46" r="2.2" fill="#10b981"/>
</svg>"##;

const SVG_DRIVE_GAMES: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <defs>
    <linearGradient id="top" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#f1f5f9"/>
      <stop offset="100%" stop-color="#cbd5e1"/>
    </linearGradient>
    <linearGradient id="side" x1="0%" y1="0%" x2="0%" y2="100%">
      <stop offset="0%" stop-color="#94a3b8"/>
      <stop offset="100%" stop-color="#64748b"/>
    </linearGradient>
  </defs>
  <polygon points="8,44 34,55 58,42 32,31" fill="#000000" opacity="0.28"/>
  <polygon points="8,33 33,21 56,31 31,43" fill="url(#top)" stroke="#e2e8f0" stroke-width="0.6"/>
  <polygon points="31,43 56,31 56,40 31,52" fill="url(#side)"/>
  <polygon points="8,33 31,43 31,52 8,42" fill="#1e293b"/>
  <line x1="12" y1="38" x2="25" y2="44" stroke="#475569" stroke-width="2" stroke-linecap="round"/>
  <circle cx="28" cy="46" r="2.2" fill="#8b5cf6"/>
</svg>"##;

fn drive_svg(drive: &Drive) -> String {
    let name = drive.name.to_lowercase();
    let loc = drive.location.display().to_string().to_lowercase();
    if name == "sistema" || loc == "/" || loc.contains("/sistema") {
        build_system_disk_svg()
    } else if name.contains("home") || name.contains("inicio") || loc.contains("/home") {
        SVG_DRIVE_HOME.to_string()
    } else if name.contains("games") || name.contains("juegos") || loc.contains("/games") || loc.contains("/mnt/games") {
        SVG_DRIVE_GAMES.to_string()
    } else {
        SVG_DRIVE_HOME.to_string()
    }
}

fn drive_svg_image(svg: &str, pixel_size: i32) -> gtk::Image {
    let loader = PixbufLoader::new();
    if loader.write(svg.as_bytes()).is_err() {
        return gtk::Image::from_icon_name("drive-harddisk-symbolic");
    }
    let _ = loader.close();
    let Some(pixbuf) = loader.pixbuf() else {
        return gtk::Image::from_icon_name("drive-harddisk-symbolic");
    };
    let texture = gdk::Texture::for_pixbuf(&pixbuf);
    let image = gtk::Image::from_paintable(Some(&texture));
    image.set_pixel_size(pixel_size);
    image
}

fn distro_system_image(distro_id: &str, id_like: &str, pixel_size: i32) -> Option<gtk::Image> {
    let display = gtk::gdk::Display::default()?;
    let icon_theme = gtk::IconTheme::for_display(&display);

    let mut candidates: Vec<String> = Vec::new();
    candidates.push(distro_id.to_string());
    candidates.push(format!("{}-logo", distro_id));
    candidates.push(format!("{}-logo-icon", distro_id));
    candidates.push(format!("distributor-logo-{}", distro_id));
    candidates.push("distributor-logo".to_string());
    candidates.push("computer-symbolic".to_string());

    if id_like.contains("fedora") {
        candidates.push("fedora".to_string());
        candidates.push("distributor-logo-fedora".to_string());
    }
    if id_like.contains("ubuntu") {
        candidates.push("ubuntu".to_string());
        candidates.push("distributor-logo-ubuntu".to_string());
    }

    for name in candidates {
        if icon_theme.has_icon(name.as_str()) {
            let img = gtk::Image::from_icon_name(&name);
            let logo_size = match pixel_size {
                52 => 24,
                26 => 14,
                _ => (pixel_size as f64 * 0.45) as i32,
            };
            img.set_pixel_size(logo_size);
            img.set_halign(gtk::Align::Start);
            img.set_valign(gtk::Align::Start);
            return Some(img);
        }
    }
    None
}

fn distro_logo_svg(distro_id: &str) -> Option<&'static str> {
    match distro_id {
        "cachyos" => Some(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <path d="M8,8 L24,8 L32,16 L24,24 L8,24 Z" fill="#00e5a3"/>
  <path d="M16,16 L24,16 L24,20 L16,20 Z" fill="#00b4d8"/>
  <circle cx="40" cy="16" r="3" fill="#0284c7"/>
  <circle cx="46" cy="20" r="2" fill="#0284c7" opacity="0.8"/>
  <circle cx="52" cy="14" r="2.5" fill="#0284c7" opacity="0.6"/>
</svg>"##,
        ),
        "fedora" | "nobara" => Some(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <text x="28" y="40" font-family="sans-serif" font-size="24" fill="#3c6eb4" font-weight="bold">f</text>
</svg>"##,
        ),
        "ubuntu" | "kubuntu" | "pop" => Some(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <path d="M32,6 A26,26 0 0,1 58,32 A26,26 0 0,1 32,58 A26,26 0 0,1 6,32 Z" fill="none" stroke="#e95420" stroke-width="3"/>
  <circle cx="14" cy="32" r="3" fill="#e95420"/>
  <circle cx="32" cy="14" r="3" fill="#e95420"/>
  <circle cx="50" cy="32" r="3" fill="#e95420"/>
</svg>"##,
        ),
        "bazzite" => Some(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <path d="M14,14 L20,14 L20,20 M14,20 L20,20 M14,14 L14,20" stroke="#2563eb" stroke-width="4" stroke-linecap="round"/>
</svg>"##,
        ),
        _ => None,
    }
}

fn drive_system_overlay(distro_id: &str, id_like: &str, pixel_size: i32) -> gtk::Overlay {
    let overlay = gtk::Overlay::new();

    let base_image = drive_svg_image(&build_system_disk_svg(), pixel_size);
    overlay.set_child(Some(&base_image));

    let mut logo_added = false;
    if let Some(logo_img) = distro_system_image(distro_id, id_like, pixel_size) {
        overlay.add_overlay(&logo_img);
        logo_added = true;
    }

    if !logo_added {
        if let Some(logo_svg) = distro_logo_svg(distro_id) {
            let logo_img = drive_svg_image(logo_svg, pixel_size);
            logo_img.set_halign(gtk::Align::Start);
            logo_img.set_valign(gtk::Align::Start);
            overlay.add_overlay(&logo_img);
        }
    }

    overlay
}

pub fn run() -> glib::ExitCode {
    let app = adw::Application::builder()
        .application_id("com.fecsstudios.FecsExplorer")
        .flags(gio::ApplicationFlags::HANDLES_OPEN)
        .build();
    app.connect_activate(build_ui);
    app.connect_open(|application, files, _| {
        if application.active_window().is_none() {
            application.activate();
        }
        let Some(file) = files.first() else {
            return;
        };
        if let Some(action) = application.lookup_action("open-location") {
            action.activate(Some(&file.uri().to_variant()));
        }
    });
    app.run()
}

fn install_fluent_style() {
    let Some(display) = gtk::gdk::Display::default() else {
        return;
    };
    let provider = gtk::CssProvider::new();
    provider.load_from_string(
        "
        window.fecs-window {
            background: #f3f5f8;
            color: #202124;
        }
        .fecs-root {
            background: #f3f5f8;
        }
        .fecs-header {
            background: #f3f5f8;
            box-shadow: none;
            border-bottom: 1px solid alpha(#000000, 0.06);
        }
        .fecs-toolbar,
        .fecs-location,
        .fecs-tabs {
            background: transparent;
            border: 0;
            box-shadow: none;
        }
        .fecs-toolbar button,
        .fecs-header button,
        .fecs-tabs button,
        .fecs-context-menu button {
            background: transparent;
            border: 1px solid transparent;
            border-radius: 7px;
            min-height: 32px;
            padding: 0 10px;
        }
        .fecs-toolbar button:hover,
        .fecs-header button:hover,
        .fecs-tabs button:hover,
        .fecs-context-menu button:hover {
            background: alpha(#000000, 0.055);
            border-color: alpha(#000000, 0.05);
            border-radius: 8px;
        }
        .fecs-toolbar button:active,
        .fecs-header button:active,
        .fecs-context-menu button:active {
            background: alpha(#000000, 0.10);
        }
        .fecs-tabs {
            padding: 4px 8px 0;
        }
        .fecs-tabs button {
            padding: 0 14px;
            border-radius: 8px 8px 0 0;
        }
        .fecs-tabs button.suggested-action {
            background: alpha(#ffffff, 0.92);
            border-color: alpha(#000000, 0.06);
            color: #075fba;
        }
        .fecs-sidebar {
            background: alpha(#ffffff, 0.45);
            padding: 10px 8px;
            border-right: 1px solid alpha(#000000, 0.06);
        }
        .fecs-sidebar row {
            border-radius: 8px;
            margin: 2px 0;
            padding: 6px 8px;
            border: 1px solid transparent;
        }
        .fecs-sidebar image {
            margin-right: 8px;
            -gtk-icon-style: regular;
        }
        .fecs-sidebar row:selected {
            background: alpha(#2b88d8, 0.16);
            border-color: alpha(#2b88d8, 0.18);
            color: #075fba;
        }
        .fecs-sidebar-divider {
            margin: 10px 12px 0;
            background: alpha(#000000, 0.08);
        }
        .fecs-sidebar-title {
            font-size: 11px;
            font-weight: 600;
            margin: 10px 12px 2px;
            opacity: 0.65;
        }
        .fecs-home-section {
            margin: 6px 12px 10px;
            padding-bottom: 10px;
            border-bottom: 1px solid alpha(#000000, 0.06);
        }
        .fecs-home-title {
            font-size: 15px;
            font-weight: 700;
            margin-bottom: 8px;
        }
        .fecs-drive-card {
            background: transparent;
            border: 1px solid rgba(0, 0, 0, 0.08);
            border-radius: 14px;
            padding: 12px;
            min-width: 230px;
            transition: all 160ms cubic-bezier(0.22, 1, 0.36, 1);
        }
        .fecs-drive-card:hover {
            border-color: rgba(147, 197, 253, 0.62);
            background: linear-gradient(180deg, rgba(255, 255, 255, 0.20) 0%, rgba(255, 255, 255, 0.07) 100%);
            box-shadow: 0 6px 16px rgba(0, 0, 0, 0.15);
            transition: all 160ms cubic-bezier(0.22, 1, 0.36, 1);
        }
        .fecs-drive-card image {
            -gtk-icon-style: regular;
        }
        .fecs-drive-unmounted {
            opacity: 0.7;
            border-style: dashed;
        }
        .fecs-drive-usage progress,
        .fecs-drive-critical progress {
            border-radius: 4px;
        }
        .fecs-drive-usage progress {
            background-color: #2b88d8;
        }
        .fecs-drive-critical progress {
            background-color: #d13438;
        }
        .fecs-pane {
            background: #ffffff;
        }
        .fecs-pane entry,
        .fecs-pane searchentry,
        .fecs-toolbar entry {
            background: alpha(#ffffff, 0.9);
            border: 1px solid alpha(#000000, 0.10);
            border-radius: 8px;
            min-height: 34px;
            padding: 0 10px;
        }
        .fecs-pane entry:focus,
        .fecs-pane searchentry:focus,
        .fecs-toolbar entry:focus {
            border-color: alpha(#3584d4, 0.65);
            box-shadow: 0 0 0 2px alpha(#3584d4, 0.16);
        }
        .fecs-file-list {
            background: #ffffff;
            padding: 6px 10px;
        }
        .fecs-file-list row {
            border: 1px solid transparent;
            border-radius: 8px;
            margin: 1px 4px;
            padding: 4px 8px;
        }
        .fecs-file-list.density-compact row {
            padding-top: 1px;
            padding-bottom: 1px;
        }
        .fecs-file-list.density-comfortable row {
            padding-top: 4px;
            padding-bottom: 4px;
        }
        .fecs-file-list.density-spacious row {
            padding-top: 9px;
            padding-bottom: 9px;
        }
        .fecs-file-list row:hover {
            background: alpha(#000000, 0.045);
            border-color: alpha(#000000, 0.05);
            border-radius: 8px;
        }
        .fecs-file-list row:selected {
            background: alpha(#2b88d8, 0.16);
            border-color: alpha(#2b88d8, 0.22);
            color: #174e82;
        }
        .fecs-item-icon {
            color: #55718c;
            -gtk-icon-style: regular;
        }
        .fecs-item-icon.fecs-folder-icon {
            color: #e4ad34;
        }
        .fecs-sidebar-icon {
            -gtk-icon-style: regular;
        }
        .fecs-drive-icon {
            -gtk-icon-style: regular;
            color: #ffffff;
        }
        .fecs-context-menu {
            background: #ffffff;
            border: 1px solid alpha(#000000, 0.08);
            border-radius: 8px;
            padding: 4px;
        }
        .fecs-context-menu button {
        }
        .fecs-pane label {
            color: #242a31;
        }
        window.fecs-window.dark,
        .fecs-window.dark .fecs-root,
        .fecs-window.dark .fecs-header,
        .fecs-window.dark .fecs-pane,
        .fecs-window.dark .fecs-file-list {
            background: #202020;
            color: #f3f3f3;
        }
        .fecs-window.dark .fecs-header {
            border-bottom-color: alpha(#ffffff, 0.07);
        }
        .fecs-window.dark .fecs-sidebar {
            background: #282828;
            color: #f3f3f3;
            border-right-color: alpha(#ffffff, 0.07);
        }
        .fecs-window.dark .fecs-tabs button.suggested-action {
            background: #333333;
            border-color: alpha(#ffffff, 0.08);
            color: #9ccaff;
        }
        .fecs-window.dark .fecs-pane entry,
        .fecs-window.dark .fecs-pane searchentry,
        .fecs-window.dark .fecs-toolbar entry {
            background: #2b2b2b;
            border-color: alpha(#ffffff, 0.09);
            color: #f3f3f3;
        }
        .fecs-window.dark .fecs-toolbar button:hover,
        .fecs-window.dark .fecs-header button:hover,
        .fecs-window.dark .fecs-tabs button:hover,
        .fecs-window.dark .fecs-context-menu button:hover {
            background: alpha(#ffffff, 0.06);
            border-color: alpha(#ffffff, 0.05);
        }
        .fecs-window.dark .fecs-toolbar button:active,
        .fecs-window.dark .fecs-header button:active,
        .fecs-window.dark .fecs-context-menu button:active {
            background: alpha(#ffffff, 0.10);
        }
        .fecs-window.dark .fecs-sidebar-divider {
            background: alpha(#ffffff, 0.08);
        }
        .fecs-window.dark .fecs-home-section {
            border-bottom-color: alpha(#ffffff, 0.07);
        }
        .fecs-window.dark .fecs-drive-card {
            background: rgba(255, 255, 255, 0.03);
            border-color: rgba(255, 255, 255, 0.08);
        }
        .fecs-window.dark .fecs-drive-card:hover {
            border-color: rgba(147, 197, 253, 0.62);
            background: linear-gradient(180deg, rgba(255, 255, 255, 0.20) 0%, rgba(255, 255, 255, 0.07) 100%);
            box-shadow: 0 6px 16px rgba(0, 0, 0, 0.35);
            transition: all 160ms cubic-bezier(0.22, 1, 0.36, 1);
        }
        .fecs-window.dark .fecs-item-icon.fecs-folder-icon {
            color: #f0c45a;
        }
        .fecs-window.dark .fecs-drive-icon {
            color: #ffffff;
        }
        .fecs-window.dark .fecs-drive-badge-sistema {
            box-shadow: 0 2px 12px rgba(59, 130, 246, 0.45);
        }
        .fecs-window.dark .fecs-drive-badge-home {
            box-shadow: 0 2px 12px rgba(16, 185, 129, 0.45);
        }
        .fecs-window.dark .fecs-drive-badge-games {
            box-shadow: 0 2px 12px rgba(139, 92, 246, 0.45);
        }
        .fecs-window.dark .fecs-drive-badge-generic {
            box-shadow: 0 2px 12px rgba(100, 116, 139, 0.45);
        }
        .fecs-window.dark .fecs-pane label {
            color: #f3f3f3;
        }
        .fecs-window.dark .fecs-file-list row:hover {
            background: alpha(#ffffff, 0.05);
            border-color: alpha(#ffffff, 0.05);
        }
        .fecs-window.dark .fecs-file-list row:selected,
        .fecs-window.dark .fecs-sidebar row:selected {
            background: alpha(#60cdff, 0.16);
            border-color: alpha(#60cdff, 0.22);
            color: #d1e5ff;
        }
        .fecs-window.dark .fecs-context-menu {
            background: #2b2b2b;
            border-color: alpha(#ffffff, 0.08);
            color: #f3f3f3;
        }
        .fecs-status-bar {
            background: #ffffff;
            border-top: 1px solid alpha(#000000, 0.06);
            color: #202124;
            padding: 6px 12px;
            min-height: 28px;
        }
        .fecs-status-bar label {
            font-size: 12px;
        }
        .fecs-window.dark .fecs-status-bar {
            background: #202020;
            border-top-color: alpha(#ffffff, 0.07);
            color: #f3f3f3;
        }
        window.fecs-window.theme-glass,
window.fecs-window.theme-glass.background {
  background-color: transparent;
  background-image: linear-gradient(145deg, rgba(16, 28, 52, 0.88) 0%, rgba(11, 20, 38, 0.92) 55%, rgba(7, 14, 28, 0.96) 100%);
  border: 1px solid rgba(255, 255, 255, 0.28);
  border-top-width: 1.5px;
  border-top-style: solid;
  border-top-color: rgba(255, 255, 255, 0.45);
  box-shadow: inset 0 1px 1px rgba(255, 255, 255, 0.35), 0 12px 36px rgba(0, 0, 0, 0.35);
}
window.fecs-window.theme-glass *,
window.fecs-window.dark.theme-glass * {
  background-color: transparent;
  background-image: none;
}
window.fecs-window.dark.theme-glass headerbar,
window.fecs-window.dark.theme-glass .fecs-sidebar,
window.fecs-window.dark.theme-glass .fecs-toolbar,
window.fecs-window.dark.theme-glass .fecs-drive-card,
window.fecs-window.dark.theme-glass .fecs-status-bar,
window.fecs-window.dark.theme-glass .fecs-preview-pane,
window.fecs-window.dark.theme-glass .fecs-file-pane,
window.fecs-window.theme-glass headerbar,
window.fecs-window.theme-glass .fecs-sidebar,
window.fecs-window.theme-glass .fecs-toolbar,
window.fecs-window.theme-glass .fecs-drive-card,
window.fecs-window.theme-glass .fecs-status-bar,
window.fecs-window.theme-glass .fecs-preview-pane,
window.fecs-window.theme-glass .fecs-file-pane {
  background-image: linear-gradient(180deg, rgba(255, 255, 255, 0.14) 0%, rgba(255, 255, 255, 0.04) 100%);
  border: 1px solid rgba(255, 255, 255, 0.16);
  border-top: 1px solid rgba(220, 240, 255, 0.52);
  border-radius: 14px;
  box-shadow: 0 10px 28px rgba(0, 0, 0, 0.28), inset 0 1px 0 rgba(255, 255, 255, 0.18);
}
window.fecs-window.theme-glass .fecs-tabs button,
window.fecs-window.dark.theme-glass .fecs-tabs button {
  background-color: rgba(255, 255, 255, 0.10);
  border: 1px solid rgba(255, 255, 255, 0.22);
  border-top: 1px solid rgba(255, 255, 255, 0.42);
  border-radius: 10px;
  padding: 4px 12px;
  color: #ffffff;
  transition: all 160ms cubic-bezier(0.22, 1, 0.36, 1);
}
window.fecs-window.theme-glass .fecs-tabs button:hover,
window.fecs-window.dark.theme-glass .fecs-tabs button:hover {
  background-color: rgba(255, 255, 255, 0.22);
  border-color: rgba(255, 255, 255, 0.45);
}
window.fecs-window.theme-glass .fecs-tabs button.suggested-action,
window.fecs-window.dark.theme-glass .fecs-tabs button.suggested-action {
  background-color: transparent;
  background-image: linear-gradient(180deg, rgba(58, 150, 245, 0.55), rgba(34, 102, 195, 0.35));
  border: 1px solid rgba(175, 225, 255, 0.45);
  border-radius: 10px;
}
.fecs-preview-pane {
  padding: 8px;
  margin-left: 6px;
}
.fecs-preview-media {
  border-radius: 10px;
  border: 1px solid rgba(255, 255, 255, 0.24);
}
.fecs-preview-meta {
  font-size: 11px;
}
.fecs-status-dot {
  color: #4ade80;
  font-size: 10px;
  margin-left: 10px;
}
window.fecs-window.theme-glass .fecs-toolbar button,
window.fecs-window.dark.theme-glass .fecs-toolbar button,
window.fecs-window.theme-glass .fecs-toolbar menubutton > button,
window.fecs-window.dark.theme-glass .fecs-toolbar menubutton > button,
window.fecs-window.theme-glass .fecs-toolbar combobox button,
window.fecs-window.dark.theme-glass .fecs-toolbar combobox button {
  background-color: rgba(255, 255, 255, 0.12);
  border: 1px solid rgba(255, 255, 255, 0.25);
  border-top: 1px solid rgba(255, 255, 255, 0.42);
  border-radius: 10px;
  padding: 5px 11px;
  color: #ffffff;
  transition: all 160ms cubic-bezier(0.22, 1, 0.36, 1);
}
window.fecs-window.theme-glass .fecs-toolbar button:hover,
window.fecs-window.dark.theme-glass .fecs-toolbar button:hover,
window.fecs-window.theme-glass .fecs-toolbar menubutton > button:hover,
window.fecs-window.dark.theme-glass .fecs-toolbar menubutton > button:hover,
window.fecs-window.theme-glass .fecs-toolbar combobox button:hover,
window.fecs-window.dark.theme-glass .fecs-toolbar combobox button:hover {
  background-color: rgba(255, 255, 255, 0.22);
  border-color: rgba(255, 255, 255, 0.45);
  border-top-color: rgba(255, 255, 255, 0.55);
  box-shadow: 0 2px 8px rgba(0, 0, 0, 0.18);
}
window.fecs-window.theme-glass .fecs-toolbar button.fecs-preview-toggle:checked,
window.fecs-window.dark.theme-glass .fecs-toolbar button.fecs-preview-toggle:checked {
  background-color: transparent;
  background-image: linear-gradient(180deg, rgba(58, 150, 245, 0.72), rgba(34, 102, 195, 0.55));
  border-color: rgba(185, 230, 255, 0.65);
}
window.fecs-window.theme-glass .fecs-location button,
window.fecs-window.dark.theme-glass .fecs-location button {
  background-color: rgba(255, 255, 255, 0.12);
  border: 1px solid rgba(255, 255, 255, 0.25);
  border-top: 1px solid rgba(255, 255, 255, 0.42);
  border-radius: 10px;
  padding: 4px 8px;
  color: #ffffff;
  transition: all 160ms cubic-bezier(0.22, 1, 0.36, 1);
}
window.fecs-window.theme-glass .fecs-location button:hover,
window.fecs-window.dark.theme-glass .fecs-location button:hover {
  background-color: rgba(255, 255, 255, 0.22);
  border-color: rgba(255, 255, 255, 0.45);
}
window.fecs-window.theme-glass .fecs-search,
window.fecs-window.dark.theme-glass .fecs-search {
  border-radius: 999px;
  background-color: rgba(0, 0, 0, 0.20);
  border: 1px solid rgba(255, 255, 255, 0.20);
  border-top: 1px solid rgba(255, 255, 255, 0.42);
  color: #ffffff;
  padding: 2px 12px;
}
window.fecs-window.theme-glass popover > contents,
window.fecs-window.theme-glass popover.menu > contents,
window.fecs-window.theme-glass .fecs-context-menu {
  background-image: linear-gradient(180deg, rgba(20, 32, 56, 0.96) 0%, rgba(12, 22, 42, 0.98) 100%);
  border: 1px solid rgba(255, 255, 255, 0.22);
  border-top: 1px solid rgba(220, 240, 255, 0.45);
  border-radius: 12px;
  box-shadow: 0 12px 32px rgba(0, 0, 0, 0.55);
  padding: 6px;
}
popover button,
popover.menu button,
popover > contents button,
popover.menu modelbutton,
popover > contents modelbutton {
  background: transparent;
  background-image: none;
  border: none;
  box-shadow: none;
  border-radius: 6px;
  min-height: 28px;
  padding: 5px 12px;
  margin: 1px 0;
  color: #f8fafc;
}

popover button:hover,
popover.menu button:hover,
popover > contents button:hover,
popover.menu modelbutton:hover,
popover > contents modelbutton:hover {
  background-color: rgba(59, 130, 246, 0.28);
  background-image: none;
  border: none;
}
.fecs-list-header {
  padding: 6px 14px 6px 10px;
  margin: 0 4px 2px 4px;
  border-bottom: 1px solid rgba(255, 255, 255, 0.16);
}
.fecs-list-header label {
  color: rgba(220, 235, 255, 0.85);
  font-size: 12px;
  font-weight: 600;
}
window.fecs-window.theme-glass .fecs-file-list row,
window.fecs-window.dark.theme-glass .fecs-file-list row {
  padding: 5px 10px;
  border-radius: 8px;
  border: 1px solid transparent;
  transition: all 160ms cubic-bezier(0.22, 1, 0.36, 1);
}
window.fecs-window.theme-glass .fecs-file-list row:hover,
window.fecs-window.dark.theme-glass .fecs-file-list row:hover {
  background-color: rgba(255, 255, 255, 0.12);
  border-color: rgba(255, 255, 255, 0.22);
}
window.fecs-window.theme-glass .fecs-file-list row:selected,
window.fecs-window.dark.theme-glass .fecs-file-list row:selected {
  background-color: transparent;
  background-image: linear-gradient(90deg, rgba(52, 142, 255, 0.45), rgba(32, 98, 192, 0.25));
  border: 1px solid rgba(145, 212, 255, 0.55);
  border-radius: 8px;
}
.fecs-sidebar-brand {
  margin: 10px 8px 8px 8px;
  padding: 10px 12px;
  border-radius: 12px;
  background-color: rgba(255, 255, 255, 0.06);
  border: 1px solid rgba(135, 206, 255, 0.28);
  border-top-color: rgba(200, 236, 255, 0.45);
}
.fecs-sidebar-brand-title {
  font-size: 13px;
  font-weight: 700;
  color: #e6f2ff;
}
.fecs-sidebar-brand-subtitle {
  font-size: 11px;
  color: #b8d4f2;
}
window.fecs-window.theme-glass .fecs-sidebar row,
window.fecs-window.dark.theme-glass .fecs-sidebar row {
  background-color: transparent;
  background-image: none;
  border: 1px solid transparent;
  transition: all 160ms cubic-bezier(0.22, 1, 0.36, 1);
}
window.fecs-window.theme-glass .fecs-sidebar row:hover,
window.fecs-window.dark.theme-glass .fecs-sidebar row:hover {
  background-color: rgba(120, 190, 255, 0.22);
  border-color: rgba(170, 220, 255, 0.45);
}
.fecs-sidebar-icon,
window.fecs-window.theme-glass .fecs-sidebar image,
window.fecs-window.dark.theme-glass .fecs-sidebar image,
window.fecs-window.theme-glass .fecs-sidebar .fecs-sidebar-icon,
window.fecs-window.dark.theme-glass .fecs-sidebar .fecs-sidebar-icon,
window.fecs-window.theme-glass .fecs-drive-card image,
window.fecs-window.dark.theme-glass .fecs-drive-card image,
.fecs-drive-card image {
  border: none;
  box-shadow: none;
  padding: 0;
  -gtk-icon-style: regular;
}
window.fecs-window.theme-glass .fecs-item-icon.fecs-folder-icon,
window.fecs-window.dark.theme-glass .fecs-item-icon.fecs-folder-icon {
  color: #f0c45a;
}
window.fecs-window.theme-glass .fecs-drive-icon,
window.fecs-window.dark.theme-glass .fecs-drive-icon {
  color: #ffffff;
}

/* Menu Ver: boton de vista activa */
.fecs-view-active {
  background-color: rgba(255, 255, 255, 0.20);
  border: 1px solid rgba(255, 255, 255, 0.35);
  border-radius: 6px;
  color: #ffffff;
  font-weight: 600;
}
.fecs-view-active:hover {
  background-color: rgba(255, 255, 255, 0.30);
}

/* Tarjetas de las vistas Íconos y Galería (FlowBox) */
.fecs-card {
  border: 1px solid transparent;
  border-radius: 10px;
  padding: 6px;
  background: rgba(0, 0, 0, 0.04);
  transition: all 150ms cubic-bezier(0.22, 1, 0.36, 1);
}
.fecs-card:hover {
  border-color: rgba(255, 255, 255, 0.25);
  background: rgba(255, 255, 255, 0.10);
}
.fecs-card:selected {
  border: 1px solid #60cdff;
  background: linear-gradient(180deg, rgba(96, 205, 255, 0.25), rgba(48, 150, 200, 0.15));
  box-shadow: 0 0 0 1px #60cdff, 0 4px 12px rgba(0, 0, 0, 0.25);
}
.fecs-card:selected .fecs-card-name {
  color: #ffffff;
}
.fecs-card-name {
  color: #e2e8f0;
  text-shadow: 0 1px 2px rgba(0, 0, 0, 0.6);
  font-size: 12px;
  font-weight: 500;
}

/* Filas de lista: resalte cubre exactamente la fila */
.fecs-file-list row:selected {
  background-color: transparent;
  background-image: linear-gradient(90deg, rgba(52, 142, 255, 0.45), rgba(32, 98, 192, 0.25));
  border: 1px solid rgba(145, 212, 255, 0.55);
  border-radius: 8px;
}
.fecs-file-list row:hover {
  background-color: rgba(255, 255, 255, 0.10);
  border-color: rgba(255, 255, 255, 0.20);
  border-radius: 8px;
}
        ",
    );
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_USER,
    );
}

fn density_id(density: &str) -> &'static str {
    match density {
        "compact" => "compact",
        "spacious" => "spacious",
        _ => "comfortable",
    }
}

fn density_class(density: &str) -> &'static str {
    match density_id(density) {
        "compact" => "density-compact",
        "spacious" => "density-spacious",
        _ => "density-comfortable",
    }
}

fn apply_density_class(list: &gtk::ListBox, density: &str) {
    list.remove_css_class("density-compact");
    list.remove_css_class("density-comfortable");
    list.remove_css_class("density-spacious");
    list.add_css_class(density_class(density));
}

fn icon_pixel_size(browser: &Browser, gallery: bool) -> i32 {
    let base = i32::from(browser.icon_size.get());
    if gallery {
        (base * 19 / 8).clamp(48, 160)
    } else {
        (base * 13 / 16).clamp(12, 96)
    }
}

fn update_icon_sizes(browser: &Browser) {
    for list in [browser.list.clone(), browser.secondary_list.clone()] {
        let mut child = list.first_child();
        while let Some(row) = child {
            child = row.next_sibling();
            let Some(list_row) = row.downcast::<gtk::ListBoxRow>().ok() else {
                continue;
            };
            let Some(box_row) = list_row
                .child()
                .and_then(|widget| widget.downcast::<gtk::Box>().ok())
            else {
                continue;
            };
            let Some(image) = box_row
                .first_child()
                .and_then(|widget| widget.downcast::<gtk::Image>().ok())
            else {
                continue;
            };
            let gallery = box_row.orientation() == gtk::Orientation::Vertical;
            image.set_pixel_size(icon_pixel_size(browser, gallery));
        }
    }
}

fn apply_preferences(browser: &Browser, icon_size: u16, density: &str, theme: &str) {
    browser.icon_size.set(icon_size);
    *browser.density.borrow_mut() = density.to_string();
    apply_density_class(&browser.list, density);
    apply_density_class(&browser.secondary_list, density);
    update_icon_sizes(browser);
    if theme == "glass" {
        browser.window.add_css_class("theme-glass");
    } else {
        browser.window.remove_css_class("theme-glass");
    }
}

/// Marca como activo el botón del menú "Ver" que corresponde al modo actual.
fn update_active_view_button(
    browser: &Browser,
    view_buttons: &Rc<RefCell<Vec<gtk::Button>>>,
) {
    let active = browser.view_mode.borrow().clone();
    for btn in view_buttons.borrow().iter() {
        let label = btn.label().unwrap_or_default();
        if label.as_str() == active {
            btn.add_css_class("fecs-view-active");
        } else {
            btn.remove_css_class("fecs-view-active");
        }
    }
}

#[derive(Clone)]
struct Browser {
    window: adw::ApplicationWindow,
    path_entry: gtk::Entry,
    list: gtk::ListBox,
    icon_grid: gtk::FlowBox,
    scroller_for_view: gtk::ScrolledWindow,
    home_section: gtk::Box,
    device_cards: gtk::FlowBox,
    device_list: gtk::ListBox,
    device_paths: Rc<RefCell<Vec<Location>>>,
    device_drives: Rc<RefCell<Vec<Drive>>>,
    status: gtk::Label,
    current: Rc<RefCell<Location>>,
    secondary_path: Rc<RefCell<Location>>,
    secondary_back: Rc<RefCell<Vec<Location>>>,
    secondary_forward: Rc<RefCell<Vec<Location>>>,
    secondary_path_entry: gtk::Entry,
    secondary_search: gtk::SearchEntry,
    secondary_search_debounce: Rc<Cell<u64>>,
    secondary_list: gtk::ListBox,
    secondary_icon_grid: gtk::FlowBox,
    secondary_scroller_for_view: gtk::ScrolledWindow,
    secondary_status: gtk::Label,
    secondary_generation: Arc<AtomicU64>,
    secondary_view_mode: Rc<RefCell<String>>,
    secondary_sort_mode: Rc<RefCell<String>>,
    secondary_content: gtk::Box,
    split_container: gtk::Paned,
    split_visible: Rc<Cell<bool>>,
    preview_pane: gtk::Box,
    tabs: Rc<RefCell<Vec<TabState>>>,
    active_tab: Rc<Cell<usize>>,
    tab_bar: gtk::Box,
    clipboard: Rc<RefCell<Vec<Location>>>,
    clipboard_cut: Rc<RefCell<bool>>,
    view_mode: Rc<RefCell<String>>,
    sort_mode: Rc<RefCell<String>>,
    refresh_generation: Arc<AtomicU64>,
    search_debounce: Rc<Cell<u64>>,
    icon_size: Rc<Cell<u16>>,
    density: Rc<RefCell<String>>,
    context_popover: Rc<RefCell<Option<glib::WeakRef<gtk::Popover>>>>,
    _mount_monitor: gio::VolumeMonitor,
    rubberband: RubberbandState,
    secondary_rubberband: RubberbandState,
}

/// Evalúa la intersección del rectángulo de arrastre con las filas del ListBox
/// y selecciona/deselecciona en consecuencia.
fn _update_rubberband_selection(
    list: &gtk::ListBox,
    scroller: &gtk::ScrolledWindow,
    rb: &RubberbandState,
) {
    if !rb.active.get() {
        return;
    }
    let (sx, sy) = rb.start.get();
    let (cx, cy) = rb.current.get();
    let rect_x = sx.min(cx);
    let rect_y = sy.min(cy) + scroller.vadjustment().value() as f64;
    let rect_w = (cx - sx).abs();
    let rect_h = (cy - sy).abs();

    if rect_w < 2.0 && rect_h < 2.0 {
        return;
    }

    let modifiers = rb.modifiers.get();
    let ctrl = modifiers.contains(gtk::gdk::ModifierType::CONTROL_MASK);
    let shift = modifiers.contains(gtk::gdk::ModifierType::SHIFT_MASK);

    if !ctrl && !shift {
        list.unselect_all();
    }

    let mut child = list.first_child();
    while let Some(row_widget) = child {
        if let Some(row) = row_widget.downcast_ref::<gtk::ListBoxRow>() {
            if let Some(alloc) = row.compute_bounds(list) {
                let row_x = alloc.x() as f64;
                let row_y = alloc.y() as f64;
                let row_w = alloc.width() as f64;
                let row_h = alloc.height() as f64;

                let intersects = rect_x < row_x + row_w
                    && rect_x + rect_w > row_x
                    && rect_y < row_y + row_h
                    && rect_y + rect_h > row_y;

                if intersects {
                    if ctrl {
                        // Invertir estado
                        if row.is_selected() {
                            list.unselect_row(row);
                        } else {
                            list.select_row(Some(row));
                        }
                    } else {
                        // Shift o sin tecla: añadir (si shift) o seleccionar (si sin tecla, ya se hizo unselect_all arriba)
                        list.select_row(Some(row));
                    }
                }
            }
        }
        child = row_widget.next_sibling();
    }
}

/// Configura el rubberband (selección por arrastre) para un par ListBox/ScrolledWindow.
/// Crea el overlay con DrawingArea, el EventControllerKey para modificadores y el GestureDrag.
fn setup_rubberband(
    list: &gtk::ListBox,
    scroller: &gtk::ScrolledWindow,
    rb: &RubberbandState,
    parent: &gtk::Box,
) {
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(scroller));

    let rb_drawing = gtk::DrawingArea::new();
    let rb_for_draw = rb.clone();
    rb_drawing.set_draw_func(move |_, cr, _width, _height| {
        if rb_for_draw.active.get() {
            let (sx, sy) = rb_for_draw.start.get();
            let (cx, cy) = rb_for_draw.current.get();
            let x = sx.min(cx);
            let y = sy.min(cy);
            let w = (cx - sx).abs();
            let h = (cy - sy).abs();
            if w > 2.0 && h > 2.0 {
                cr.set_source_rgba(0.25, 0.5, 0.95, 0.22);
                cr.rectangle(x, y, w, h);
                cr.fill().ok();
                cr.set_source_rgba(0.25, 0.5, 0.95, 0.85);
                cr.set_line_width(1.0);
                cr.rectangle(x, y, w, h);
                cr.stroke().ok();
            }
        }
    });
    rb_drawing.set_visible(false);
    overlay.add_overlay(&rb_drawing);
    *rb.drawing.borrow_mut() = Some(rb_drawing.clone());

    // EventControllerKey para rastrear teclas modificadoras
    let key_ctrl = gtk::EventControllerKey::new();
    let rb_for_key = rb.clone();
    key_ctrl.connect_key_pressed(move |_, keyval, _, modifiers| {
        rb_for_key.modifiers.set(modifiers);
        let _ = keyval;
        Propagation::Proceed
    });
    let rb_for_keyup = rb.clone();
    key_ctrl.connect_key_released(move |_, keyval, _, modifiers| {
        rb_for_keyup.modifiers.set(modifiers);
        let _ = keyval;
    });
    overlay.add_controller(key_ctrl);

    // GestureDrag para selección por arrastre
    let drag = gtk::GestureDrag::new();
    drag.set_button(gtk::gdk::BUTTON_PRIMARY);
    let list_for_drag = list.clone();
    let scroller_for_drag = scroller.clone();
    let rb_for_drag = rb.clone();

    // Capturar el estado actual de teclas modificadoras al crear el gesto
    rb_for_drag.modifiers.set(gtk::gdk::ModifierType::empty());

    drag.connect_drag_begin(move |_, start_x, start_y| {
        let list_y = start_y + scroller_for_drag.vadjustment().value();
        if list_for_drag.row_at_y(list_y as i32).is_some() {
            rb_for_drag.active.set(false);
            return;
        }
        rb_for_drag.start.set((start_x, start_y));
        rb_for_drag.current.set((start_x, start_y));
        rb_for_drag.active.set(true);
        if let Some(dw) = rb_for_drag.drawing.borrow().as_ref() {
            dw.set_visible(true);
            dw.queue_draw();
        }
    });
    let list_for_update = list.clone();
    let scroller_for_update = scroller.clone();
    let rb_for_update = rb.clone();
    drag.connect_drag_update(move |_, offset_x, offset_y| {
        if !rb_for_update.active.get() {
            return;
        }
        let (sx, sy) = rb_for_update.start.get();
        let cx = sx + offset_x;
        let cy = sy + offset_y;
        rb_for_update.current.set((cx, cy));
        if let Some(dw) = rb_for_update.drawing.borrow().as_ref() {
            dw.queue_draw();
        }
        _update_rubberband_selection(&list_for_update, &scroller_for_update, &rb_for_update);

        // Auto-scroll al llegar al borde superior o inferior
        let vadj = scroller_for_update.vadjustment();
        let page_size = vadj.page_size();
        let upper = vadj.upper();
        let lower = vadj.lower();
        let val = vadj.value();
        let margin = 30.0;
        let step = page_size * 0.15;
        if cy < margin && val > lower {
            vadj.set_value((val - step).max(lower));
        } else if cy > upper - margin && val < upper - page_size {
            vadj.set_value((val + step).min(upper - page_size));
        }
    });
    let list_for_end = list.clone();
    let scroller_for_end = scroller.clone();
    let rb_for_end = rb.clone();
    drag.connect_drag_end(move |_, _offset_x, _offset_y| {
        if rb_for_end.active.get() {
            _update_rubberband_selection(&list_for_end, &scroller_for_end, &rb_for_end);
            rb_for_end.active.set(false);
            rb_for_end.modifiers.set(gtk::gdk::ModifierType::empty());
            if let Some(dw) = rb_for_end.drawing.borrow().as_ref() {
                dw.set_visible(false);
                dw.queue_draw();
            }
        }
    });
    overlay.add_controller(drag);

    // Clic izquierdo en zona vacía: limpia la selección
    let empty_click = gtk::GestureClick::new();
    empty_click.set_button(gtk::gdk::BUTTON_PRIMARY);
    let list_for_empty = list.clone();
    let scroller_for_empty = scroller.clone();
    empty_click.connect_pressed(move |_, _, x, y| {
        let list_y = y + scroller_for_empty.vadjustment().value();
        if list_for_empty.row_at_y(list_y as i32).is_none() {
            list_for_empty.unselect_all();
        }
    });
    overlay.add_controller(empty_click);

    parent.append(&overlay);
}

/// Limpia el estado del rubberband (oculta rectángulo, desactiva arrastre).
fn clear_rubberband(rb: &RubberbandState) {
    rb.active.set(false);
    rb.modifiers.set(gtk::gdk::ModifierType::empty());
    if let Some(dw) = rb.drawing.borrow().as_ref() {
        dw.set_visible(false);
        dw.queue_draw();
    }
}

fn build_ui(app: &adw::Application) {
    let settings = Settings::load();
    install_fluent_style();
    let theme = adw::StyleManager::default();
    let glass_theme = settings.theme == "glass";
    match settings.theme.as_str() {
        "dark" | "glass" => theme.set_color_scheme(adw::ColorScheme::ForceDark),
        "light" => theme.set_color_scheme(adw::ColorScheme::ForceLight),
        _ => theme.set_color_scheme(adw::ColorScheme::Default),
    }

    let default_location = if settings.restore_tabs {
        settings.last_location.clone().unwrap_or_else(|| {
            Location::from_path(dirs::home_dir().unwrap_or_else(|| PathBuf::from("/")))
        })
    } else {
        Location::from_path(dirs::home_dir().unwrap_or_else(|| PathBuf::from("/")))
    };
    let mut initial_tab_paths: Vec<Location> = if settings.restore_tabs {
        settings.open_tabs.clone()
    } else {
        Vec::new()
    };
    if initial_tab_paths.is_empty() {
        initial_tab_paths.push(default_location);
    }
    let active_tab_index = settings.active_tab_index.min(initial_tab_paths.len() - 1);
    let start = initial_tab_paths[active_tab_index].clone();
    let secondary_start = if settings.restore_tabs {
        settings.secondary_location.unwrap_or_else(|| start.clone())
    } else {
        start.clone()
    };
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Fecs Explorer")
        .default_width(1100)
        .default_height(680)
        .build();
    window.add_css_class("fecs-window");
    let theme_manager = adw::StyleManager::default();
    apply_theme_class(&window, theme_manager.is_dark(), glass_theme);
    let theme_window = window.clone();
    theme_manager.connect_dark_notify(move |manager| {
        apply_theme_class(&theme_window, manager.is_dark(), glass_theme);
    });
    let split_button = gtk::Button::with_label("Panel doble");

    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.add_css_class("fecs-root");
    window.set_content(Some(&root));

    // ── Auto-actualización: verificar en segundo plano ──
    let (tx, rx) = mpsc::channel::<Option<update::UpdateInfo>>();
    let window_for_update = window.clone();
    update::check_for_update_async(tx.clone());

    let rx_clone = rx;
    glib::timeout_add_local(Duration::from_millis(100), move || {
        if let Ok(Some(info)) = rx_clone.try_recv() {
            update::show_update_dialog(&window_for_update, info, move || {});
        }
        true.into()
    });

    let header = adw::HeaderBar::new();
    header.add_css_class("fecs-header");
    let tab_bar = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    tab_bar.add_css_class("fecs-tabs");
    tab_bar.set_margin_start(4);
    tab_bar.set_margin_end(4);
    header.set_title_widget(Some(&tab_bar));
    header.pack_end(&split_button);
    root.append(&header);

    let nav = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    nav.add_css_class("fecs-toolbar");
    nav.set_margin_start(8);
    nav.set_margin_end(8);
    nav.set_margin_top(6);
    nav.set_margin_bottom(6);

    let back_button = gtk::Button::from_icon_name("go-previous-symbolic");
    let forward_button = gtk::Button::from_icon_name("go-next-symbolic");
    let up_button = gtk::Button::from_icon_name("go-up-symbolic");
    let home_button = gtk::Button::from_icon_name("go-home-symbolic");
    let refresh_button = gtk::Button::from_icon_name("view-refresh-symbolic");
    let new_folder_button = pill_button("folder-new-symbolic", "Nuevo");
    new_folder_button.set_margin_start(6);
    let cut_button = pill_button("edit-cut-symbolic", "Cortar");
    let copy_button = pill_button("edit-copy-symbolic", "Copiar");
    let paste_button = pill_button("edit-paste-symbolic", "Pegar");
    let delete_button = pill_button("edit-delete-symbolic", "Eliminar");

    let (sort_button, sort_popover, sort_box) =
        pill_menu_button("view-sort-ascending-symbolic", "Ordenar");
    let (view_button, view_popover, view_box) = pill_menu_button("view-list-symbolic", "Ver");
    let (options_button, options_popover, options_box) =
        pill_menu_button("preferences-system-symbolic", "Opciones");

    let rename_button = popover_action_button("Renombrar");
    let organize_button = popover_action_button("Organizar archivos");
    let rules_button = popover_action_button("Reglas");
    let undo_button = popover_action_button("Deshacer organización");
    let properties_button = popover_action_button("Propiedades");
    let terminal_button = popover_action_button("Abrir terminal");
    let trash_button = popover_action_button("Papelera");
    let settings_button = popover_action_button("Configuración");
    let check_updates_button = popover_action_button("Buscar actualizaciones");
    for btn in [
        &rename_button,
        &organize_button,
        &rules_button,
        &undo_button,
        &properties_button,
        &terminal_button,
        &trash_button,
        &settings_button,
        &check_updates_button,
    ] {
        options_box.append(btn);
        let pop = options_popover.clone();
        btn.connect_clicked(move |_| pop.popdown());
    }

    let window_for_check = window.clone();
    check_updates_button.connect_clicked(move |_| {
        let (tx, rx) = mpsc::channel::<Option<update::UpdateInfo>>();
        let win = window_for_check.clone();
        update::check_for_update_async(tx);

        let rx_clone = rx;
        glib::timeout_add_local(Duration::from_millis(100), move || {
            if let Ok(Some(info)) = rx_clone.try_recv() {
                update::show_update_dialog(&win, info, move || {});
            } else if rx_clone.try_recv().is_err() {
                // Canal cerrado o sin resultado aún; seguir esperando
            }
            true.into()
        });
    });

    let preview_toggle = gtk::ToggleButton::new();
    preview_toggle.add_css_class("fecs-preview-toggle");
    preview_toggle.set_child(Some(&pill_content("view-reveal-symbolic", "Vista previa")));

    for (button, tooltip) in [
        (&back_button, "Atrás"),
        (&forward_button, "Adelante"),
        (&up_button, "Subir"),
        (&home_button, "Inicio"),
        (&refresh_button, "Actualizar"),
        (&new_folder_button, "Nueva carpeta"),
        (&cut_button, "Cortar"),
        (&copy_button, "Copiar"),
        (&paste_button, "Pegar"),
        (&delete_button, "Eliminar"),
    ] {
        button.set_tooltip_text(Some(tooltip));
    }
    sort_button.set_tooltip_text(Some("Ordenar archivos"));
    view_button.set_tooltip_text(Some("Cambiar vista"));
    options_button.set_tooltip_text(Some("Más opciones"));
    preview_toggle.set_tooltip_text(Some("Mostrar u ocultar vista previa"));

    let path_entry = gtk::Entry::builder()
        .hexpand(true)
        .text(&start.display())
        .build();
    path_entry.add_css_class("fecs-path");
    let search = gtk::SearchEntry::builder()
        .placeholder_text("Buscar en esta carpeta...")
        .build();
    search.set_size_request(240, -1);
    search.add_css_class("fecs-search");

    let location_bar = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    location_bar.add_css_class("fecs-location");
    location_bar.set_margin_start(10);
    location_bar.set_margin_end(10);
    location_bar.set_margin_top(6);
    location_bar.set_margin_bottom(2);
    location_bar.append(&back_button);
    location_bar.append(&forward_button);
    location_bar.append(&up_button);
    location_bar.append(&home_button);
    location_bar.append(&path_entry);
    location_bar.append(&search);
    root.append(&location_bar);

    for button in [
        &new_folder_button,
        &cut_button,
        &copy_button,
        &paste_button,
        &delete_button,
    ] {
        nav.append(button);
    }
    nav.append(&sort_button);
    nav.append(&view_button);
    nav.append(&options_button);
    nav.append(&refresh_button);

    let toolbar_spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    toolbar_spacer.set_hexpand(true);
    nav.append(&toolbar_spacer);
    nav.append(&preview_toggle);
    root.append(&nav);

    let split = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    split.set_vexpand(true);
    root.append(&split);

    let sidebar_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
    sidebar_box.add_css_class("fecs-sidebar");
    sidebar_box.set_size_request(185, -1);

    let sidebar = gtk::ListBox::new();
    sidebar.set_selection_mode(gtk::SelectionMode::Single);
    sidebar.add_css_class("navigation-sidebar");

    let sidebar_items = [
        ("Inicio", "user-home", dirs::home_dir()),
        ("Escritorio", "user-desktop", dirs::desktop_dir()),
        ("Descargas", "folder-download", dirs::download_dir()),
        ("Documentos", "folder-documents", dirs::document_dir()),
        ("Imágenes", "folder-pictures", dirs::picture_dir()),
        ("Vídeos", "folder-videos", dirs::video_dir()),
        ("Música", "folder-music", dirs::audio_dir()),
    ];
    let sidebar_paths: Rc<RefCell<Vec<Location>>> = Rc::new(RefCell::new(Vec::new()));
    for (name, icon, path) in sidebar_items {
        if let Some(path) = path {
            let row = sidebar_row(name, icon);
            sidebar_paths.borrow_mut().push(Location::from_path(path));
            sidebar.append(&row);
        }
    }

    let device_list = gtk::ListBox::new();
    device_list.set_selection_mode(gtk::SelectionMode::Single);
    device_list.add_css_class("navigation-sidebar");
    let device_paths: Rc<RefCell<Vec<Location>>> = Rc::new(RefCell::new(Vec::new()));
    let device_drives: Rc<RefCell<Vec<Drive>>> = Rc::new(RefCell::new(Vec::new()));
    let mount_monitor = gio::VolumeMonitor::get();
    let monitor_for_events = mount_monitor.clone();
    rebuild_drive_list(&device_list, &device_paths, &device_drives);

    let device_divider = gtk::Separator::new(gtk::Orientation::Horizontal);
    device_divider.add_css_class("fecs-sidebar-divider");
    let device_title = gtk::Label::new(Some("Discos y dispositivos"));
    device_title.set_xalign(0.0);
    device_title.add_css_class("fecs-sidebar-title");
    let sidebar_scroll_content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    sidebar_scroll_content.append(&sidebar);
    sidebar_scroll_content.append(&device_divider);
    sidebar_scroll_content.append(&device_title);
    sidebar_scroll_content.append(&device_list);

    let sidebar_scroller = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .vexpand(true)
        .child(&sidebar_scroll_content)
        .build();

    let brand_card = gtk::Box::new(gtk::Orientation::Vertical, 2);
    brand_card.add_css_class("fecs-sidebar-brand");
    let brand_title = gtk::Label::new(Some("Fecs Explorer"));
    brand_title.set_xalign(0.0);
    brand_title.add_css_class("fecs-sidebar-brand-title");
    let brand_subtitle = gtk::Label::new(Some("Explora. Organiza. Disfruta."));
    brand_subtitle.set_xalign(0.0);
    brand_subtitle.add_css_class("fecs-sidebar-brand-subtitle");
    brand_card.append(&brand_title);
    brand_card.append(&brand_subtitle);

    sidebar_box.append(&sidebar_scroller);
    sidebar_box.append(&brand_card);
    split.set_vexpand(true);
    split.append(&sidebar_box);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.add_css_class("fecs-pane");
    content.add_css_class("fecs-file-pane");
    content.set_hexpand(true);
    content.set_vexpand(true);

    let home_section = gtk::Box::new(gtk::Orientation::Vertical, 0);
    home_section.add_css_class("fecs-home-section");
    let home_title = gtk::Label::new(Some("Dispositivos y unidades"));
    home_title.set_xalign(0.0);
    home_title.add_css_class("fecs-home-title");
    home_section.append(&home_title);
    let device_cards = gtk::FlowBox::new();
    device_cards.set_orientation(gtk::Orientation::Horizontal);
    device_cards.set_row_spacing(10);
    device_cards.set_column_spacing(10);
    device_cards.set_homogeneous(false);
    home_section.append(&device_cards);
    content.append(&home_section);

    if settings.view_mode.as_str() == "details" {
        content.append(&create_file_list_header());
    }

    let rubberband = RubberbandState::new();

    let scroller = gtk::ScrolledWindow::builder().vexpand(true).build();
    let list = gtk::ListBox::new();
    list.add_css_class("fecs-file-list");
    apply_density_class(&list, &settings.density);
    list.set_selection_mode(gtk::SelectionMode::Multiple);
    scroller.set_child(Some(&list));

    let icon_grid = gtk::FlowBox::new();
    icon_grid.set_selection_mode(gtk::SelectionMode::Multiple);
    icon_grid.set_homogeneous(true);
    icon_grid.set_row_spacing(8);
    icon_grid.set_column_spacing(8);
    icon_grid.set_margin_start(6);
    icon_grid.set_margin_end(6);
    icon_grid.set_margin_top(6);
    icon_grid.set_margin_bottom(6);
    icon_grid.set_hexpand(true);
    icon_grid.set_vexpand(true);
    icon_grid.set_visible(false);

    setup_rubberband(&list, &scroller, &rubberband, &content);

    // Ctrl+A: seleccionar todo en el ListBox
    let sa_list = gtk::EventControllerKey::new();
    let sa_list_target = list.clone();
    sa_list.connect_key_pressed(move |_, keyval, _, modifiers| {
        if keyval == gtk::gdk::Key::a && modifiers.contains(gtk::gdk::ModifierType::CONTROL_MASK) {
            sa_list_target.select_all();
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    list.add_controller(sa_list);

    // Ctrl+A: seleccionar todo en el FlowBox (vistas Íconos/Galería)
    let sa_grid = gtk::EventControllerKey::new();
    let sa_grid_target = icon_grid.clone();
    sa_grid.connect_key_pressed(move |_, keyval, _, modifiers| {
        if keyval == gtk::gdk::Key::a && modifiers.contains(gtk::gdk::ModifierType::CONTROL_MASK) {
            let mut child = sa_grid_target.first_child();
            while let Some(widget) = child {
                if let Some(fc) = widget.downcast_ref::<gtk::FlowBoxChild>() {
                    sa_grid_target.select_child(fc);
                }
                child = widget.next_sibling();
            }
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    icon_grid.add_controller(sa_grid);

    let status_dot = gtk::Label::new(Some("●"));
    status_dot.add_css_class("fecs-status-dot");
    let status = gtk::Label::builder()
        .halign(gtk::Align::Start)
        .margin_start(8)
        .margin_top(5)
        .margin_bottom(5)
        .hexpand(true)
        .build();
    let status_bar = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    status_bar.add_css_class("fecs-status-bar");
    status_bar.set_hexpand(true);
    status_bar.append(&status_dot);
    status_bar.append(&status);
    let brand = gtk::Label::new(Some(&update::version_label_text()));
    brand.set_halign(gtk::Align::End);
    brand.set_margin_end(12);
    brand.set_margin_top(5);
    brand.set_margin_bottom(5);
    brand.add_css_class("dim-label");
    status_bar.append(&brand);
    content.append(&status_bar);

    let secondary_content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    secondary_content.add_css_class("fecs-pane");
    let secondary_nav = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    secondary_nav.set_margin_start(8);
    secondary_nav.set_margin_end(8);
    secondary_nav.set_margin_top(6);
    secondary_nav.set_margin_bottom(6);
    let secondary_up = gtk::Button::from_icon_name("go-up-symbolic");
    let secondary_back = gtk::Button::from_icon_name("go-previous-symbolic");
    let secondary_forward = gtk::Button::from_icon_name("go-next-symbolic");
    let secondary_path_entry = gtk::Entry::builder()
        .hexpand(true)
        .text(&secondary_start.display())
        .build();
    secondary_path_entry.add_css_class("fecs-path");
    let secondary_refresh = gtk::Button::from_icon_name("view-refresh-symbolic");
    let secondary_view_combo = gtk::ComboBoxText::new();
    for mode in ["Lista", "Iconos", "Detalles", "Galería"] {
        secondary_view_combo.append_text(mode);
    }
    secondary_view_combo.set_active(Some(0));
    let secondary_sort_combo = gtk::ComboBoxText::new();
    for mode in ["Nombre", "Tamaño", "Fecha", "Tipo"] {
        secondary_sort_combo.append_text(mode);
    }
    secondary_sort_combo.set_active(Some(0));
    secondary_nav.append(&secondary_back);
    secondary_nav.append(&secondary_forward);
    secondary_nav.append(&secondary_up);
    secondary_nav.append(&secondary_path_entry);
    secondary_nav.append(&secondary_refresh);
    secondary_nav.append(&secondary_view_combo);
    secondary_nav.append(&secondary_sort_combo);
    secondary_content.append(&secondary_nav);
    let secondary_search = gtk::SearchEntry::builder()
        .placeholder_text("Buscar en esta carpeta")
        .margin_start(8)
        .margin_end(8)
        .margin_top(6)
        .margin_bottom(6)
        .width_chars(12)
        .hexpand(true)
        .build();
    secondary_search.add_css_class("fecs-search");
    secondary_content.append(&secondary_search);
    if settings.view_mode.as_str() == "details" {
        secondary_content.append(&create_file_list_header());
    }
    let secondary_rubberband = RubberbandState::new();

    let secondary_scroller = gtk::ScrolledWindow::builder().vexpand(true).build();
    let secondary_list = gtk::ListBox::new();
    secondary_list.add_css_class("fecs-file-list");
    apply_density_class(&secondary_list, &settings.density);
    secondary_list.set_selection_mode(gtk::SelectionMode::Multiple);
    secondary_scroller.set_child(Some(&secondary_list));

    let secondary_icon_grid = gtk::FlowBox::new();
    secondary_icon_grid.set_selection_mode(gtk::SelectionMode::Multiple);
    secondary_icon_grid.set_homogeneous(true);
    secondary_icon_grid.set_row_spacing(8);
    secondary_icon_grid.set_column_spacing(8);
    secondary_icon_grid.set_margin_start(6);
    secondary_icon_grid.set_margin_end(6);
    secondary_icon_grid.set_margin_top(6);
    secondary_icon_grid.set_margin_bottom(6);
    secondary_icon_grid.set_hexpand(true);
    secondary_icon_grid.set_vexpand(true);
    secondary_icon_grid.set_visible(false);

    setup_rubberband(&secondary_list, &secondary_scroller, &secondary_rubberband, &secondary_content);

    // Ctrl+A: seleccionar todo en el ListBox secundario
    let sa2_list = gtk::EventControllerKey::new();
    let sa2_list_target = secondary_list.clone();
    sa2_list.connect_key_pressed(move |_, keyval, _, modifiers| {
        if keyval == gtk::gdk::Key::a && modifiers.contains(gtk::gdk::ModifierType::CONTROL_MASK) {
            sa2_list_target.select_all();
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    secondary_list.add_controller(sa2_list);

    // Ctrl+A: seleccionar todo en el FlowBox secundario
    let sa2_grid = gtk::EventControllerKey::new();
    let sa2_grid_target = secondary_icon_grid.clone();
    sa2_grid.connect_key_pressed(move |_, keyval, _, modifiers| {
        if keyval == gtk::gdk::Key::a && modifiers.contains(gtk::gdk::ModifierType::CONTROL_MASK) {
            let mut child = sa2_grid_target.first_child();
            while let Some(widget) = child {
                if let Some(fc) = widget.downcast_ref::<gtk::FlowBoxChild>() {
                    sa2_grid_target.select_child(fc);
                }
                child = widget.next_sibling();
            }
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    secondary_icon_grid.add_controller(sa2_grid);

    let secondary_status = gtk::Label::builder()
        .halign(gtk::Align::Start)
        .margin_start(10)
        .margin_top(5)
        .margin_bottom(5)
        .build();
    secondary_content.append(&secondary_status);

    let split_container = gtk::Paned::builder()
        .orientation(gtk::Orientation::Horizontal)
        .wide_handle(true)
        .vexpand(true)
        .build();
    split_container.set_start_child(Some(&content));
    split_container.set_resize_start_child(true);
    split_container.set_resize_end_child(true);
    split_container.set_shrink_start_child(true);
    split_container.set_shrink_end_child(true);
    split_container.set_hexpand(true);
    split.append(&split_container);

    let preview_pane = gtk::Box::new(gtk::Orientation::Vertical, 6);
    preview_pane.add_css_class("fecs-preview-pane");
    preview_pane.set_size_request(230, -1);
    preview_pane.set_hexpand(false);
    preview_pane.set_halign(gtk::Align::End);
    preview_pane.set_visible(false);
    split.append(&preview_pane);

    let browser = Browser {
        window: window.clone(),
        path_entry: path_entry.clone(),
        list,
        icon_grid,
        scroller_for_view: scroller.clone(),
        home_section,
        device_cards,
        device_list: device_list.clone(),
        device_paths: device_paths.clone(),
        device_drives: device_drives.clone(),
        status,
        current: Rc::new(RefCell::new(start.clone())),
        secondary_path: Rc::new(RefCell::new(secondary_start)),
        secondary_back: Rc::new(RefCell::new(Vec::new())),
        secondary_forward: Rc::new(RefCell::new(Vec::new())),
        secondary_path_entry: secondary_path_entry.clone(),
        secondary_search: secondary_search.clone(),
        secondary_search_debounce: Rc::new(Cell::new(0)),
        secondary_list,
        secondary_icon_grid,
        secondary_scroller_for_view: secondary_scroller.clone(),
        secondary_status,
        secondary_generation: Arc::new(AtomicU64::new(0)),
        secondary_view_mode: Rc::new(RefCell::new(settings.view_mode.clone())),
        secondary_sort_mode: Rc::new(RefCell::new("name".into())),
        secondary_content,
        split_container,
        split_visible: Rc::new(Cell::new(false)),
        preview_pane,
        tabs: Rc::new(RefCell::new(
            initial_tab_paths
                .iter()
                .cloned()
                .map(|path| TabState {
                    path,
                    back: Vec::new(),
                    forward: Vec::new(),
                })
                .collect(),
        )),
        active_tab: Rc::new(Cell::new(active_tab_index)),
        tab_bar,
        clipboard: Rc::new(RefCell::new(Vec::new())),
        clipboard_cut: Rc::new(RefCell::new(false)),
        view_mode: Rc::new(RefCell::new(settings.view_mode.clone())),
        sort_mode: Rc::new(RefCell::new("name".into())),
        refresh_generation: Arc::new(AtomicU64::new(0)),
        search_debounce: Rc::new(Cell::new(0)),
        icon_size: Rc::new(Cell::new(settings.icon_size)),
        density: Rc::new(RefCell::new(settings.density.clone())),
        context_popover: Rc::new(RefCell::new(None)),
        _mount_monitor: mount_monitor,
        rubberband,
        secondary_rubberband,
    };
    if app.lookup_action("open-location").is_none() {
        let open_location =
            gio::SimpleAction::new("open-location", Some(&String::static_variant_type()));
        let b = browser.clone();
        open_location.connect_activate(move |_, parameter| {
            let Some(uri) = parameter.and_then(|value| value.get::<String>()) else {
                return;
            };
            navigate_to(&b, &Location::from_user_input(&uri));
        });
        app.add_action(&open_location);
    }
    let b = browser.clone();
    split_button.connect_clicked(move |button| {
        if b.split_visible.get() {
            b.split_container.set_end_child(None::<&gtk::Widget>);
            b.split_visible.set(false);
            button.set_label("Panel doble");
        } else {
            b.split_container.set_end_child(Some(&b.secondary_content));
            b.split_visible.set(true);
            button.set_label("Cerrar panel");
            // Reparto 50/50: usar la mitad del ancho de la ventana
            let half = b.window.width() / 2;
            b.split_container.set_position(if half > 0 { half } else { 500 });
            refresh_secondary(&b);
        }
    });

    let b = browser.clone();
    secondary_path_entry.connect_activate(move |entry| {
        navigate_secondary(&b, &Location::from_user_input(entry.text().as_str()));
    });
    let b = browser.clone();
    secondary_refresh.connect_clicked(move |_| refresh_secondary(&b));
    let b = browser.clone();
    secondary_up.connect_clicked(move |_| {
        let parent = { b.secondary_path.borrow().parent() };
        if let Some(parent) = parent {
            navigate_secondary(&b, &parent);
        }
    });
    let b = browser.clone();
    secondary_back.connect_clicked(move |_| navigate_secondary_back(&b));
    let b = browser.clone();
    secondary_forward.connect_clicked(move |_| navigate_secondary_forward(&b));
    let b = browser.clone();
    secondary_view_combo.connect_changed(move |combo| {
        let new_mode = match combo.active() {
            Some(1) => "icons",
            Some(2) => "details",
            Some(3) => "gallery",
            _ => "list",
        }
        .to_string();
        *b.secondary_view_mode.borrow_mut() = new_mode.clone();
        refresh_secondary(&b);
        // Persistir la vista elegida (secundario)
        if let Ok(mut settings) = std::fs::read_to_string(
            dirs::config_dir()
                .unwrap_or_default()
                .join("fecs-explorer")
                .join("settings.json"),
        )
        .and_then(|text| {
            serde_json::from_str::<crate::settings::Settings>(&text)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))
        })
        {
            settings.view_mode = new_mode;
            let _ = settings.save();
        }
    });
    let b = browser.clone();
    secondary_sort_combo.connect_changed(move |combo| {
        *b.secondary_sort_mode.borrow_mut() = match combo.active() {
            Some(1) => "size",
            Some(2) => "date",
            Some(3) => "type",
            _ => "name",
        }
        .into();
        refresh_secondary(&b);
    });
    let b = browser.clone();
    secondary_search.connect_search_changed(move |entry| {
        let token = b.secondary_search_debounce.get().wrapping_add(1);
        b.secondary_search_debounce.set(token);
        let query = entry.text().to_string();
        let browser = b.clone();
        glib::timeout_add_local(Duration::from_millis(250), move || {
            if browser.secondary_search_debounce.get() == token {
                start_secondary_search(&browser, &query);
            }
            glib::ControlFlow::Break
        });
    });

    rebuild_tab_bar(&browser);
    refresh(&browser);

    let b = browser.clone();
    back_button.connect_clicked(move |_| navigate_back(&b));
    let b = browser.clone();
    forward_button.connect_clicked(move |_| navigate_forward(&b));
    let b = browser.clone();
    up_button.connect_clicked(move |_| navigate_up(&b));
    let b = browser.clone();
    home_button.connect_clicked(move |_| {
        if let Some(home) = dirs::home_dir() {
            navigate_to(&b, &Location::from_path(home));
        }
    });
    let b = browser.clone();
    refresh_button.connect_clicked(move |_| refresh(&b));

    let b = browser.clone();
    new_folder_button.connect_clicked(move |_| {
        open_name_dialog(
            &b,
            "Nueva carpeta",
            "Nombre de la carpeta",
            None,
            |browser, name| {
                let target = browser.current.borrow().child(&name);
                run_io_task(browser, "Creando carpeta…", move || {
                    operations::create_folder(&target)
                });
            },
        );
    });

    let b = browser.clone();
    copy_button.connect_clicked(move |_| copy_selected(&b, false));
    let b = browser.clone();
    cut_button.connect_clicked(move |_| copy_selected(&b, true));
    let b = browser.clone();
    paste_button.connect_clicked(move |_| paste_selected(&b));
    let b = browser.clone();
    rename_button.connect_clicked(move |_| rename_selected(&b));
    let b = browser.clone();
    delete_button.connect_clicked(move |_| delete_selected(&b));

    let b = browser.clone();
    organize_button.connect_clicked(move |_| {
        if let Some(path) = b.current.borrow().local_path() {
            let _ = crate::organizer::ui::show(&b.window, path);
        } else {
            show_error(
                &b.window,
                "Fecs Smart Organizer solo admite carpetas locales.",
            );
        }
    });
    let b = browser.clone();
    rules_button.connect_clicked(move |_| {
        if let Some(path) = b.current.borrow().local_path() {
            crate::organizer::rules_ui::show(&b.window, path);
        } else {
            show_error(
                &b.window,
                "Las reglas solo se pueden aplicar a carpetas locales.",
            );
        }
    });

    let b = browser.clone();
    path_entry.connect_activate(move |entry| {
        let path = Location::from_user_input(entry.text().as_str());
        navigate_to(&b, &path);
    });

    let b = browser.clone();
    let paths = sidebar_paths.clone();
    sidebar.connect_row_activated(move |_, row| {
        let index = row.index();
        if index >= 0 {
            if let Some(path) = paths.borrow().get(index as usize) {
                navigate_to(&b, path);
            }
        }
    });

    let b = browser.clone();
    let drives_for_click = device_drives.clone();
    device_list.connect_row_activated(move |_, row| {
        let index = row.index();
        if index < 0 {
            return;
        }
        let Some(drive) = drives_for_click.borrow().get(index as usize).cloned() else {
            return;
        };
        activate_drive(&b, &drive);
    });

    let b_added = browser.clone();
    let added_list = device_list.clone();
    let added_paths = device_paths.clone();
    let added_drives = device_drives.clone();
    monitor_for_events.connect_mount_added(move |_, _| {
        rebuild_drive_list(&added_list, &added_paths, &added_drives);
        refresh_home_devices(&b_added);
    });

    let b_removed = browser.clone();
    let removed_list = device_list.clone();
    let removed_paths = device_paths.clone();
    let removed_drives = device_drives.clone();
    monitor_for_events.connect_mount_removed(move |_, _| {
        rebuild_drive_list(&removed_list, &removed_paths, &removed_drives);
        refresh_home_devices(&b_removed);
    });

    let b_volume_added = browser.clone();
    let volume_added_list = device_list.clone();
    let volume_added_paths = device_paths.clone();
    let volume_added_drives = device_drives.clone();
    monitor_for_events.connect_volume_added(move |_, _| {
        rebuild_drive_list(&volume_added_list, &volume_added_paths, &volume_added_drives);
        refresh_home_devices(&b_volume_added);
    });

    let b_volume_removed = browser.clone();
    let volume_removed_list = device_list.clone();
    let volume_removed_paths = device_paths.clone();
    let volume_removed_drives = device_drives.clone();
    monitor_for_events.connect_volume_removed(move |_, _| {
        rebuild_drive_list(
            &volume_removed_list,
            &volume_removed_paths,
            &volume_removed_drives,
        );
        refresh_home_devices(&b_volume_removed);
    });

    let b = browser.clone();
    search.connect_search_changed(move |entry| {
        let token = b.search_debounce.get().wrapping_add(1);
        b.search_debounce.set(token);
        let b = b.clone();
        let query = entry.text().to_string();
        glib::timeout_add_local(Duration::from_millis(250), move || {
            if b.search_debounce.get() == token {
                start_search(&b, &query);
                glib::ControlFlow::Break
            } else {
                glib::ControlFlow::Break
            }
        });
    });

    let view_buttons: Rc<RefCell<Vec<gtk::Button>>> = Rc::new(RefCell::new(Vec::new()));
    for (label, mode) in [
        ("Lista", "list"),
        ("Iconos", "icons"),
        ("Detalles", "details"),
        ("Galería", "gallery"),
    ] {
        let btn = popover_action_button(label);
        let b = browser.clone();
        let pop = view_popover.clone();
        let mode_str = mode.to_string();
        let vb = view_buttons.clone();
        btn.connect_clicked(move |_| {
            *b.view_mode.borrow_mut() = mode_str.clone();
            pop.popdown();
            refresh(&b);
            // Persistir la vista elegida
            if let Ok(mut settings) = std::fs::read_to_string(
                dirs::config_dir()
                    .unwrap_or_default()
                    .join("fecs-explorer")
                    .join("settings.json"),
            )
            .and_then(|text| {
                serde_json::from_str::<crate::settings::Settings>(&text)
                    .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))
            })
            {
                settings.view_mode = mode_str.clone();
                let _ = settings.save();
            }
            update_active_view_button(&b, &vb);
        });
        view_box.append(&btn);
        view_buttons.borrow_mut().push(btn);
    }
    update_active_view_button(&browser, &view_buttons);

    for (label, mode) in [
        ("Nombre", "name"),
        ("Tamaño", "size"),
        ("Fecha", "date"),
        ("Tipo", "type"),
    ] {
        let btn = popover_action_button(label);
        let b = browser.clone();
        let pop = sort_popover.clone();
        let mode_str = mode.to_string();
        btn.connect_clicked(move |_| {
            *b.sort_mode.borrow_mut() = mode_str.clone();
            pop.popdown();
            refresh(&b);
        });
        sort_box.append(&btn);
    }

    let b = browser.clone();
    preview_toggle.connect_toggled(move |toggle| {
        let active = toggle.is_active();
        b.preview_pane.set_visible(active);
        if active {
            update_preview_pane(&b);
        }
    });

    let b = browser.clone();
    b.list.clone().connect_selected_rows_changed(move |_| {
        if b.preview_pane.is_visible() {
            update_preview_pane(&b);
        }
    });

    let b = browser.clone();
    properties_button.connect_clicked(move |_| show_selected_properties(&b));
    let b = browser.clone();
    terminal_button.connect_clicked(move |_| open_terminal(&b));
    let b = browser.clone();
    trash_button.connect_clicked(move |_| {
        let paths = selected_paths(&b);
        if paths.is_empty() {
            b.status.set_text("Selecciona uno o más elementos");
            return;
        }
        run_io_task(&b, "Moviendo elementos a la papelera…", move || {
            for path in paths {
                crate::filesystem::trash::move_to_trash(&path)?;
            }
            Ok(())
        });
    });
    let b = browser.clone();
    settings_button.connect_clicked(move |_| show_settings(&b));
    let b = browser.clone();
    undo_button.connect_clicked(move |_| undo_last_organization(&b));

    let b = browser.clone();
    let background_scroller = scroller.clone();
    let background_click = gtk::GestureClick::new();
    background_click.set_button(gtk::gdk::BUTTON_SECONDARY);
    background_click.connect_pressed(move |_, _, x, y| {
        let list_y = y + background_scroller.vadjustment().value();
        if b.list.row_at_y(list_y as i32).is_none() {
            show_background_menu(&b, x as i32, list_y as i32);
        }
    });
    scroller.add_controller(background_click);

    refresh_home_devices(&browser);

    window.present();
}

fn drive_icon_name(drive: &Drive) -> &'static str {
    // Usar iconos válidos del tema (con -symbolic para garantizar que existan)
    let text = format!(
        "{} {} {}",
        drive.name,
        drive.location.display(),
        drive.source.as_deref().unwrap_or_default()
    )
    .to_lowercase();
    if text.contains("usb") || text.contains("/media/") || text.contains("/run/media/") {
        "drive-removable-media-usb-symbolic"
    } else if text.contains("dvd") || text.contains("optical") || text.contains("cd-") {
        "drive-optical-symbolic"
    } else {
        "drive-harddisk-symbolic"
    }
}

fn drive_badge_class(drive: &Drive) -> &'static str {
    let name = drive.name.to_lowercase();
    let loc = drive.location.display().to_string().to_lowercase();
    if name == "sistema" || loc == "/" || loc.contains("/sistema") {
        "fecs-drive-badge-sistema"
    } else if name.contains("home") || name.contains("inicio") || loc.contains("/home") {
        "fecs-drive-badge-home"
    } else if name.contains("games") || name.contains("juegos") || loc.contains("/games") || loc.contains("/mnt/games") {
        "fecs-drive-badge-games"
    } else {
        "fecs-drive-badge-generic"
    }
}

fn rebuild_drive_list(
    list: &gtk::ListBox,
    paths: &Rc<RefCell<Vec<Location>>>,
    drives: &Rc<RefCell<Vec<Drive>>>,
) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
    paths.borrow_mut().clear();
    drives.borrow_mut().clear();

    for drive in crate::filesystem::devices::drives() {
        if paths.borrow().contains(&drive.location) {
            continue;
        }
        let row = gtk::ListBoxRow::builder().build();
        let content = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        content.set_margin_start(10);
        content.set_margin_end(10);
        content.set_margin_top(7);
        content.set_margin_bottom(7);
        let icon: gtk::Widget = if drive.name.to_lowercase() == "sistema" {
            let (id, id_like, _) = detect_distro_info();
            drive_system_overlay(&id, &id_like, 26).upcast()
        } else {
            drive_svg_image(&drive_svg(&drive), 26).upcast()
        };
        icon.set_valign(gtk::Align::Center);
        icon.add_css_class("fecs-sidebar-icon");
        content.append(&icon);
        let label = gtk::Label::new(Some(&drive.name));
        label.set_xalign(0.0);
        content.append(&label);
        row.set_child(Some(&content));
        if !drive.mounted {
            row.add_css_class("fecs-drive-unmounted");
            row.set_tooltip_text(Some("Pulsa para montar el dispositivo"));
        }
        list.append(&row);
        paths.borrow_mut().push(drive.location.clone());
        drives.borrow_mut().push(drive);
    }
}

fn activate_drive(browser: &Browser, drive: &Drive) {
    if drive.mounted {
        navigate_to(browser, &drive.location);
        return;
    }
    let Some(volume) = drive.volume.clone() else {
        browser.status.set_text("El dispositivo no se puede montar");
        return;
    };
    browser
        .status
        .set_text(format!("Montando {}…", drive.name).as_str());
    let b = browser.clone();
    let name = drive.name.clone();
    let volume_for_callback = volume.clone();
    volume.mount(
        gio::MountMountFlags::NONE,
        None::<&gio::MountOperation>,
        gio::Cancellable::NONE,
        move |result| match result {
            Ok(()) => {
                if let Some(mount) = volume_for_callback.get_mount() {
                    navigate_to(&b, &Location::from_file(mount.root()));
                } else {
                    b.status.set_text(format!("{} montado", name).as_str());
                }
                rebuild_drive_list(&b.device_list, &b.device_paths, &b.device_drives);
                refresh_home_devices(&b);
            }
            Err(error) => {
                b.status
                    .set_text(format!("No se pudo montar {name}: {error}").as_str());
            }
        },
    );
}

fn sidebar_row(name: &str, icon: &str) -> gtk::ListBoxRow {
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    content.set_margin_start(10);
    content.set_margin_end(10);
    content.set_margin_top(7);
    content.set_margin_bottom(7);
    let image = gtk::Image::from_icon_name(icon);
    image.add_css_class("fecs-sidebar-icon");
    image.set_pixel_size(20);
    content.append(&image);
    let label = gtk::Label::new(Some(name));
    label.set_xalign(0.0);
    content.append(&label);
    gtk::ListBoxRow::builder().child(&content).build()
}

fn format_gb(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / 1_000_000_000.0)
}

fn filesystem_usage(path: &Location) -> Option<(u64, u64, u64)> {
    let info = path
        .to_file()
        .query_filesystem_info(
            "filesystem::size,filesystem::free,filesystem::used",
            gio::Cancellable::NONE,
        )
        .ok()?;
    let total = info.attribute_uint64("filesystem::size");
    let free = info.attribute_uint64("filesystem::free");
    let used = info.attribute_uint64("filesystem::used");
    (total > 0).then_some((total, free, used))
}

fn is_home_location(browser: &Browser) -> bool {
    let current = browser.current.borrow();
    match (current.local_path(), dirs::home_dir()) {
        (Some(path), Some(home)) => path == home.as_path(),
        _ => false,
    }
}

fn device_card(browser: &Browser, drive: &Drive) -> gtk::Button {
    let card = gtk::Button::new();
    card.add_css_class("fecs-drive-card");
    if !drive.mounted {
        card.add_css_class("fecs-drive-unmounted");
    }

    let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let icon: gtk::Widget = if drive.name.to_lowercase() == "sistema" {
        let (id, id_like, _) = detect_distro_info();
        drive_system_overlay(&id, &id_like, 52).upcast()
    } else {
        drive_svg_image(&drive_svg(drive), 52).upcast()
    };
    icon.set_valign(gtk::Align::Center);
    icon.add_css_class("fecs-drive-icon");
    header.append(&icon);
    let label = gtk::Label::new(Some(&drive.name));
    label.set_hexpand(true);
    label.set_xalign(0.0);
    header.append(&label);
    content.append(&header);

    let usage = filesystem_usage(&drive.location);
    let bar = gtk::ProgressBar::new();
    let fraction = usage
        .map(|(total, _, used)| used as f64 / total as f64)
        .unwrap_or(0.0)
        .clamp(0.0, 1.0);
    bar.set_fraction(fraction);
    bar.add_css_class(if fraction > 0.9 {
        "fecs-drive-critical"
    } else {
        "fecs-drive-usage"
    });
    content.append(&bar);

    let detail = match usage {
        Some((total, free, _)) => format!(
            "{} disponibles de {}",
            format_gb(free),
            format_gb(total)
        ),
        None if !drive.mounted => "Sin montar · pulsa para montar".to_string(),
        None => "Uso no disponible".to_string(),
    };
    let detail_label = gtk::Label::new(Some(&detail));
    detail_label.set_xalign(0.0);
    detail_label.add_css_class("dim-label");
    content.append(&detail_label);

    card.set_child(Some(&content));
    let b = browser.clone();
    let target = drive.clone();
    card.connect_clicked(move |_| activate_drive(&b, &target));
    card
}

fn refresh_home_devices(browser: &Browser) {
    while let Some(child) = browser.device_cards.first_child() {
        browser.device_cards.remove(&child);
    }
    let home = is_home_location(browser);
    browser.home_section.set_visible(home);
    if !home {
        return;
    }
    for drive in crate::filesystem::devices::drives() {
        let card = device_card(browser, &drive);
        browser.device_cards.append(&card);
    }
}

fn navigate_secondary(browser: &Browser, path: &Location) {
    clear_rubberband(&browser.secondary_rubberband);
    clear_rubberband(&browser.rubberband);
    let old = browser.secondary_path.borrow().clone();
    if old != *path {
        browser.secondary_back.borrow_mut().push(old);
        browser.secondary_forward.borrow_mut().clear();
    }
    *browser.secondary_path.borrow_mut() = path.clone();
    browser.secondary_path_entry.set_text(&path.display());
    browser.secondary_search.set_text("");
    persist_secondary_location(browser);
    refresh_secondary(browser);
}

fn navigate_secondary_back(browser: &Browser) {
    let current = browser.secondary_path.borrow().clone();
    let path = browser.secondary_back.borrow_mut().pop();
    if let Some(path) = path {
        browser.secondary_forward.borrow_mut().push(current);
        *browser.secondary_path.borrow_mut() = path.clone();
        browser.secondary_path_entry.set_text(&path.display());
        browser.secondary_search.set_text("");
        persist_secondary_location(browser);
        refresh_secondary(browser);
    }
}

fn navigate_secondary_forward(browser: &Browser) {
    let current = browser.secondary_path.borrow().clone();
    let path = browser.secondary_forward.borrow_mut().pop();
    if let Some(path) = path {
        browser.secondary_back.borrow_mut().push(current);
        *browser.secondary_path.borrow_mut() = path.clone();
        browser.secondary_path_entry.set_text(&path.display());
        browser.secondary_search.set_text("");
        persist_secondary_location(browser);
        refresh_secondary(browser);
    }
}

fn persist_secondary_location(browser: &Browser) {
    let mut settings = Settings::load();
    settings.secondary_location = Some(browser.secondary_path.borrow().clone());
    if let Err(error) = settings.save() {
        browser
            .secondary_status
            .set_text(&format!("No se guardó la ubicación: {error}"));
    }
}

fn refresh_secondary(browser: &Browser) {
    clear_rubberband(&browser.secondary_rubberband);
    while let Some(child) = browser.secondary_list.first_child() {
        browser.secondary_list.remove(&child);
    }
    while let Some(child) = browser.secondary_icon_grid.first_child() {
        browser.secondary_icon_grid.remove(&child);
    }
    let mode = browser.secondary_view_mode.borrow().clone();
    let is_grid = mode == "icons" || mode == "gallery";
    browser
        .secondary_scroller_for_view
        .set_child(if is_grid {
            Some(browser.secondary_icon_grid.upcast_ref::<gtk::Widget>())
        } else {
            Some(browser.secondary_list.upcast_ref::<gtk::Widget>())
        });
    let generation = browser.secondary_generation.fetch_add(1, Ordering::Relaxed) + 1;
    let path = browser.secondary_path.borrow().clone();
    let (sender, receiver) = std::sync::mpsc::channel();
    browser.secondary_status.set_text("Cargando…");
    std::thread::spawn(move || {
        let _ = sender.send(operations::read_directory(&path));
    });

    let browser = browser.clone();
    glib::timeout_add_local(Duration::from_millis(25), move || {
        match receiver.try_recv() {
            Ok(Ok(entries)) => {
                if browser.secondary_generation.load(Ordering::Relaxed) == generation {
                    populate_secondary(&browser, entries, generation);
                }
                glib::ControlFlow::Break
            }
            Ok(Err(error)) => {
                if browser.secondary_generation.load(Ordering::Relaxed) == generation {
                    browser
                        .secondary_status
                        .set_text("No se puede leer esta ubicación");
                    show_error(&browser.window, &error.to_string());
                }
                glib::ControlFlow::Break
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => glib::ControlFlow::Break,
        }
    });
}

fn start_secondary_search(browser: &Browser, query: &str) {
    let query = query.trim().to_string();
    if query.is_empty() {
        refresh_secondary(browser);
        return;
    }
    let generation = browser.secondary_generation.fetch_add(1, Ordering::Relaxed) + 1;
    while let Some(child) = browser.secondary_list.first_child() {
        browser.secondary_list.remove(&child);
    }
    browser
        .secondary_status
        .set_text("Buscando en subcarpetas…");
    let root = browser.secondary_path.borrow().clone();
    let current_generation = browser.secondary_generation.clone();
    let worker_generation = current_generation.clone();
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let result = crate::search::search_recursive_cancellable(
            &root,
            &query,
            &worker_generation,
            generation,
        )
        .and_then(entries_for_paths);
        let _ = sender.send(result);
    });
    let browser = browser.clone();
    glib::timeout_add_local(Duration::from_millis(40), move || {
        match receiver.try_recv() {
            Ok(Ok(entries)) => {
                if current_generation.load(Ordering::Relaxed) == generation {
                    if entries.is_empty() {
                        browser
                            .secondary_status
                            .set_text("No se encontraron elementos");
                    }
                    populate_secondary(&browser, entries, generation);
                }
                glib::ControlFlow::Break
            }
            Ok(Err(error)) => {
                if error.kind() != std::io::ErrorKind::Interrupted
                    && current_generation.load(Ordering::Relaxed) == generation
                {
                    browser
                        .secondary_status
                        .set_text("No se pudo completar la búsqueda");
                    show_error(&browser.window, &error.to_string());
                }
                glib::ControlFlow::Break
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => glib::ControlFlow::Break,
        }
    });
}

fn entries_for_paths(paths: Vec<Location>) -> std::io::Result<Vec<FileEntry>> {
    paths.iter().map(operations::entry_for_path).collect()
}

fn populate_secondary(browser: &Browser, mut entries: Vec<FileEntry>, generation: u64) {
    match browser.secondary_sort_mode.borrow().as_str() {
        "size" => entries.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| b.size_bytes.cmp(&a.size_bytes))
                .then_with(|| a.name.cmp(&b.name))
        }),
        "date" => entries.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| b.modified.cmp(&a.modified))
                .then_with(|| a.name.cmp(&b.name))
        }),
        "type" => entries.sort_by(|a, b| {
            let a_type = a.path.extension().unwrap_or_default().to_lowercase();
            let b_type = b.path.extension().unwrap_or_default().to_lowercase();
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| a_type.cmp(&b_type))
                .then_with(|| a.name.cmp(&b.name))
        }),
        _ => entries.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        }),
    }
    let count = entries.len();
    let mut entries = entries.into_iter();
    let browser = browser.clone();
    glib::timeout_add_local(Duration::from_millis(1), move || {
        if browser.secondary_generation.load(Ordering::Relaxed) != generation {
            return glib::ControlFlow::Break;
        }
        let is_grid = browser.secondary_view_mode.borrow().as_str() == "icons"
            || browser.secondary_view_mode.borrow().as_str() == "gallery";
        for _ in 0..64 {
            let Some(entry) = entries.next() else {
                break;
            };
            if is_grid {
                browser
                    .secondary_icon_grid
                    .append(&file_card(&browser, &entry, browser.secondary_view_mode.borrow().as_str()));
            } else {
                browser
                    .secondary_list
                    .append(&secondary_file_row(&browser, &entry));
            }
        }
        if entries.len() == 0 {
            browser
                .secondary_status
                .set_text(&format!("{count} elementos"));
            glib::ControlFlow::Break
        } else {
            glib::ControlFlow::Continue
        }
    });
}

fn secondary_file_row(browser: &Browser, entry: &FileEntry) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.set_widget_name(if entry.is_dir { "directory" } else { "file" });
    let gallery = matches!(
        browser.secondary_view_mode.borrow().as_str(),
        "icons" | "gallery"
    );
    let content = gtk::Box::new(
        if gallery {
            gtk::Orientation::Vertical
        } else {
            gtk::Orientation::Horizontal
        },
        8,
    );
    content.set_margin_start(8);
    content.set_margin_end(8);
    content.set_margin_top(4);
    content.set_margin_bottom(4);
    let icon_widget = if entry.is_dir {
        let image = gtk::Image::from_icon_name("folder");
        image.add_css_class("fecs-item-icon");
        if entry.is_dir {
            image.add_css_class("fecs-folder-icon");
            // Tamaño ligeramente mayor para carpetas en la lista
            image.set_pixel_size(icon_pixel_size(browser, gallery).max(22));
        } else {
            image.set_pixel_size(icon_pixel_size(browser, gallery));
        }
        image
    } else if let Some(icon_value) = &entry.desktop_icon {
        // Archivo .desktop: intentar resolver el icono desde el fichero .desktop
        match resolve_desktop_icon(icon_value, icon_pixel_size(browser, gallery)) {
            Some(image) => {
                image.add_css_class("fecs-item-icon");
                image
            }
            None => {
                let image = gtk::Image::from_icon_name(file_icon_name(&entry.name));
                image.add_css_class("fecs-item-icon");
                image.set_pixel_size(icon_pixel_size(browser, gallery));
                image
            }
        }
    } else {
        let image = gtk::Image::from_icon_name(file_icon_name(&entry.name));
        image.add_css_class("fecs-item-icon");
        image.set_pixel_size(icon_pixel_size(browser, gallery));
        image
    };
    content.append(&icon_widget);
    let display_name = entry.desktop_name.as_deref().unwrap_or(&entry.name);
    let name = gtk::Label::new(Some(display_name));
    name.set_hexpand(true);
    name.set_xalign(0.0);
    content.append(&name);
    if browser.secondary_view_mode.borrow().as_str() == "details" {
        let size_text = if entry.is_dir { "—" } else { &entry.size_label };
        content.append(&gtk::Label::new(Some(size_text)));
    }
    row.set_tooltip_text(Some(&entry.path.display()));
    row.set_child(Some(&content));

    let source_path = entry.path.clone();
    let drag_source = gtk::DragSource::new();
    drag_source.set_actions(gtk::gdk::DragAction::COPY | gtk::gdk::DragAction::MOVE);
    let b = browser.clone();
    drag_source.connect_prepare(move |_, _, _| {
        let paths = secondary_selected_paths(&b);
        let paths = if paths.contains(&source_path) {
            paths
        } else {
            vec![source_path.clone()]
        };
        let value = encode_drag_payload(&paths).to_value();
        Some(gtk::gdk::ContentProvider::for_value(&value))
    });
    row.add_controller(drag_source);

    let target_path = entry.path.clone();
    if entry.is_dir {
        add_file_drop_targets(&row, browser, &target_path);
    }

    let left_click = gtk::GestureClick::new();
    left_click.set_button(gtk::gdk::BUTTON_PRIMARY);
    let b = browser.clone();
    let selected_row = row.clone();
    let open_path = target_path.clone();
    let open_is_dir = entry.is_dir;
    left_click.connect_pressed(move |gesture, presses, _, _| {
        select_clicked_row(gesture, &b.secondary_list, &selected_row, &b.secondary_rubberband.anchor_row);
        if presses >= 2 {
            close_context_menu(&b);
            if open_is_dir {
                navigate_secondary(&b, &open_path);
            } else if let Err(error) = operations::open_with_default(&open_path) {
                show_error(&b.window, &error.to_string());
            }
        }
    });
    row.add_controller(left_click);

    let right_click = gtk::GestureClick::new();
    right_click.set_button(gtk::gdk::BUTTON_SECONDARY);
    let b = browser.clone();
    let menu_row = row.clone();
    right_click.connect_pressed(move |gesture, _, _, _| {
        // Clic derecho: si la fila está seleccionada, conserva la selección; si no, selecciona solo esa
        if menu_row.is_selected() {
            // No modificar la selección
        } else {
            b.secondary_list.unselect_all();
            b.secondary_list.select_row(Some(&menu_row));
            *b.secondary_rubberband.anchor_row.borrow_mut() = Some(menu_row.clone());
        }
        show_secondary_row_menu(&b, &menu_row);
    });
    row.add_controller(right_click);
    row
}

fn show_secondary_row_menu(browser: &Browser, row: &gtk::ListBoxRow) {
    let Some(path) = row
        .tooltip_text()
        .map(|text| Location::from_user_input(text.as_str()))
    else {
        return;
    };
    close_context_menu(browser);
    let popover = gtk::Popover::new();
    popover.set_has_arrow(false);
    popover.set_parent(row);
    popover.connect_closed(|popover| {
        if popover.parent().is_some() {
            popover.unparent();
        }
    });
    let menu = gtk::Box::new(gtk::Orientation::Vertical, 2);
    menu.add_css_class("fecs-context-menu");
    menu.set_margin_start(6);
    menu.set_margin_end(6);
    menu.set_margin_top(6);
    menu.set_margin_bottom(6);

    let open = gtk::Button::with_label("Abrir en este panel");
    let b = browser.clone();
    let path_for_open = path.clone();
    let is_directory = row.widget_name().as_str() == "directory";
    open.connect_clicked(move |_| {
        close_context_menu(&b);
        if is_directory {
            navigate_secondary(&b, &path_for_open);
        } else {
            if let Err(error) = operations::open_with_default(&path_for_open) {
                show_error(&b.window, &error.to_string());
            }
        }
    });
    menu.append(&open);

    let selected = secondary_selected_paths(browser);
    let selected = if selected.contains(&path) {
        selected
    } else {
        vec![path.clone()]
    };

    let copy = gtk::Button::with_label("Copiar al panel principal");
    let b = browser.clone();
    let paths_for_copy = selected.clone();
    copy.connect_clicked(move |_| {
        close_context_menu(&b);
        *b.clipboard.borrow_mut() = paths_for_copy.clone();
        *b.clipboard_cut.borrow_mut() = false;
        paste_selected(&b);
    });
    menu.append(&copy);

    let move_item = gtk::Button::with_label("Mover al panel principal");
    let b = browser.clone();
    let paths_for_move = selected;
    move_item.connect_clicked(move |_| {
        close_context_menu(&b);
        *b.clipboard.borrow_mut() = paths_for_move.clone();
        *b.clipboard_cut.borrow_mut() = true;
        paste_selected(&b);
    });
    menu.append(&move_item);

    popover.set_child(Some(&menu));
    *browser.context_popover.borrow_mut() = Some(popover.downgrade());
    popover.popup();
}

fn navigate_to(browser: &Browser, path: &Location) {
    clear_rubberband(&browser.rubberband);
    if browser.split_visible.get() {
        clear_rubberband(&browser.secondary_rubberband);
    }
    let old = browser.current.borrow().clone();
    if old != *path {
        let index = browser.active_tab.get();
        if let Some(tab) = browser.tabs.borrow_mut().get_mut(index) {
            tab.back.push(old);
            tab.forward.clear();
            tab.path = path.clone();
        }
    }
    *browser.current.borrow_mut() = path.clone();
    browser.path_entry.set_text(&path.display());
    close_context_menu(browser);
    rebuild_tab_bar(browser);
    persist_tabs(browser);
    refresh(browser);
}

fn navigate_back(browser: &Browser) {
    let index = browser.active_tab.get();
    let current = browser.current.borrow().clone();
    let path = browser.tabs.borrow_mut().get_mut(index).and_then(|tab| {
        let path = tab.back.pop()?;
        tab.forward.push(current);
        tab.path = path.clone();
        Some(path)
    });
    if let Some(path) = path {
        *browser.current.borrow_mut() = path;
        browser
            .path_entry
            .set_text(&browser.current.borrow().display());
        rebuild_tab_bar(browser);
        persist_tabs(browser);
        refresh(browser);
    }
}

fn navigate_forward(browser: &Browser) {
    let index = browser.active_tab.get();
    let current = browser.current.borrow().clone();
    let path = browser.tabs.borrow_mut().get_mut(index).and_then(|tab| {
        let path = tab.forward.pop()?;
        tab.back.push(current);
        tab.path = path.clone();
        Some(path)
    });
    if let Some(path) = path {
        *browser.current.borrow_mut() = path;
        browser
            .path_entry
            .set_text(&browser.current.borrow().display());
        rebuild_tab_bar(browser);
        persist_tabs(browser);
        refresh(browser);
    }
}

fn pill_content(icon_name: &str, label: &str) -> gtk::Box {
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let icon = gtk::Image::from_icon_name(icon_name);
    icon.set_pixel_size(16);
    let text = gtk::Label::new(Some(label));
    content.append(&icon);
    content.append(&text);
    content
}

fn pill_button(icon_name: &str, label: &str) -> gtk::Button {
    let button = gtk::Button::new();
    button.set_child(Some(&pill_content(icon_name, label)));
    button
}

fn pill_menu_button(icon_name: &str, label: &str) -> (gtk::MenuButton, gtk::Popover, gtk::Box) {
    let popover = gtk::Popover::new();
    let content = gtk::Box::new(gtk::Orientation::Vertical, 4);
    content.set_margin_start(6);
    content.set_margin_end(6);
    content.set_margin_top(6);
    content.set_margin_bottom(6);
    popover.set_child(Some(&content));

    let button = gtk::MenuButton::new();
    button.set_child(Some(&pill_content(icon_name, label)));
    button.set_popover(Some(&popover));
    (button, popover, content)
}

fn popover_action_button(label: &str) -> gtk::Button {
    let button = gtk::Button::with_label(label);
    button.add_css_class("flat");
    if let Some(child) = button.child().and_then(|c| c.downcast::<gtk::Label>().ok()) {
        child.set_xalign(0.0);
    }
    button
}

fn update_preview_pane(browser: &Browser) {
    while let Some(child) = browser.preview_pane.first_child() {
        browser.preview_pane.remove(&child);
    }

    let heading = gtk::Label::new(Some("Vista previa"));
    heading.set_xalign(0.0);
    heading.add_css_class("heading");
    browser.preview_pane.append(&heading);

    let Some(path) = selected_paths(browser).into_iter().next() else {
        let empty = gtk::Label::new(Some("Selecciona un archivo o carpeta para ver su vista previa."));
        empty.set_wrap(true);
        empty.set_xalign(0.0);
        empty.add_css_class("dim-label");
        browser.preview_pane.append(&empty);
        return;
    };

    let name = path
        .basename()
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| path.display());
    let is_dir = path
        .local_path()
        .map(|p| p.is_dir())
        .unwrap_or(false);

    let preview_widget: gtk::Widget = if let Some(local) = path
        .local_path()
        .filter(|p| !is_dir && crate::preview::is_supported_image(p))
    {
        let picture = gtk::Picture::for_file(&gio::File::for_path(local));
        picture.set_can_shrink(true);
        picture.set_content_fit(gtk::ContentFit::Contain);
        picture.set_size_request(212, 142);
        picture.set_hexpand(false);
        picture.set_vexpand(false);
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_width(false)
            .propagate_natural_height(false)
            .child(&picture)
            .build();
        scroller.set_size_request(212, 142);
        scroller.set_hexpand(false);
        scroller.set_vexpand(false);
        let frame = gtk::Box::new(gtk::Orientation::Vertical, 0);
        frame.set_size_request(212, 142);
        frame.set_hexpand(false);
        frame.set_vexpand(false);
        frame.add_css_class("fecs-preview-media");
        frame.append(&scroller);
        frame.upcast()
    } else if let Some(local) = path
        .local_path()
        .filter(|p| !is_dir && crate::preview::is_supported_preview(p))
    {
        if let Some(pixbuf) = crate::preview::thumbnail(local, 512) {
            let texture = gtk::gdk::Texture::for_pixbuf(&pixbuf);
            let picture = gtk::Picture::for_paintable(&texture);
            picture.set_can_shrink(true);
            picture.set_content_fit(gtk::ContentFit::Contain);
            picture.set_size_request(212, 142);
            picture.set_hexpand(false);
            picture.set_vexpand(false);
            let scroller = gtk::ScrolledWindow::builder()
                .hscrollbar_policy(gtk::PolicyType::Never)
                .vscrollbar_policy(gtk::PolicyType::Never)
                .propagate_natural_width(false)
                .propagate_natural_height(false)
                .child(&picture)
                .build();
            scroller.set_size_request(212, 142);
            scroller.set_hexpand(false);
            scroller.set_vexpand(false);
            let frame = gtk::Box::new(gtk::Orientation::Vertical, 0);
            frame.set_size_request(212, 142);
            frame.set_hexpand(false);
            frame.set_vexpand(false);
            frame.add_css_class("fecs-preview-media");
            frame.append(&scroller);
            frame.upcast()
        } else {
            let img = gtk::Image::from_icon_name(file_icon_name(&name));
            img.set_pixel_size(48);
            img.set_halign(gtk::Align::Center);
            img.upcast()
        }
    } else {
        let icon = if is_dir {
            "folder"
        } else {
            file_icon_name(&name)
        };
        let img = gtk::Image::from_icon_name(icon);
        img.set_pixel_size(48);
        img.set_halign(gtk::Align::Center);
        if is_dir {
            img.add_css_class("fecs-folder-icon");
        }
        img.upcast()
    };
    preview_widget.set_margin_top(4);
    preview_widget.set_margin_bottom(4);
    browser.preview_pane.append(&preview_widget);

    let meta_box = gtk::Box::new(gtk::Orientation::Vertical, 4);
    meta_box.set_margin_start(4);
    meta_box.set_margin_end(4);
    meta_box.set_margin_top(4);
    meta_box.set_margin_bottom(6);

    let title = gtk::Label::new(Some(&name));
    title.set_wrap(true);
    title.set_max_width_chars(22);
    title.set_xalign(0.0);
    title.add_css_class("heading");
    title.add_css_class("fecs-preview-meta");
    meta_box.append(&title);

    let type_text = if is_dir {
        "Carpeta".to_string()
    } else {
        std::path::Path::new(&name)
            .extension()
            .and_then(|ext| ext.to_str())
            .filter(|ext| !ext.is_empty())
            .map(|ext| ext.to_uppercase())
            .unwrap_or_else(|| "Archivo".to_string())
    };
    let type_label = gtk::Label::new(Some(&format!("Tipo: {type_text}")));
    type_label.set_xalign(0.0);
    type_label.add_css_class("dim-label");
    type_label.add_css_class("fecs-preview-meta");
    meta_box.append(&type_label);

    if let Some(local) = path.local_path() {
        if let Ok(meta) = std::fs::metadata(local) {
            if !is_dir {
                let size_label = gtk::Label::new(Some(&format!(
                    "Tamaño: {}",
                    glib::format_size(meta.len())
                )));
                size_label.set_xalign(0.0);
                size_label.add_css_class("dim-label");
                size_label.add_css_class("fecs-preview-meta");
                meta_box.append(&size_label);
            }
            if let Ok(modified) = meta.modified() {
                let dt: chrono::DateTime<chrono::Local> = modified.into();
                let mod_label = gtk::Label::new(Some(&format!(
                    "Modificado: {}",
                    dt.format("%Y-%m-%d %H:%M")
                )));
                mod_label.set_xalign(0.0);
                mod_label.add_css_class("dim-label");
                mod_label.add_css_class("fecs-preview-meta");
                meta_box.append(&mod_label);
            }
        }
    }
    browser.preview_pane.append(&meta_box);
}

fn friendly_tab_title(location: &Location, drives: &[Drive]) -> String {
    if let (Some(path), Some(home)) = (location.local_path(), dirs::home_dir()) {
        if path == home.as_path() {
            return "Inicio".to_string();
        }
    }
    if let Some(drive) = drives.iter().find(|drive| &drive.location == location) {
        return drive.name.clone();
    }
    if location.local_path() == Some(std::path::Path::new("/")) {
        return "Sistema".to_string();
    }
    location
        .basename()
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| location.display())
}

fn rebuild_tab_bar(browser: &Browser) {
    while let Some(child) = browser.tab_bar.first_child() {
        browser.tab_bar.remove(&child);
    }

    let tabs = browser.tabs.borrow().clone();
    let drives = browser.device_drives.borrow().clone();
    let active = browser.active_tab.get();
    for (index, tab) in tabs.iter().enumerate() {
        let title = friendly_tab_title(&tab.path, &drives);
        let button = gtk::Button::with_label(&title);
        button.set_tooltip_text(Some(&tab.path.display()));
        if index == active {
            button.add_css_class("suggested-action");
        }
        let b = browser.clone();
        button.connect_clicked(move |_| activate_tab(&b, index));

        let drag_source = gtk::DragSource::new();
        drag_source.set_actions(gtk::gdk::DragAction::MOVE);
        drag_source.connect_prepare(move |_, _, _| {
            let value = format!("tab:{index}").to_value();
            Some(gtk::gdk::ContentProvider::for_value(&value))
        });
        button.add_controller(drag_source);

        let drop_target = gtk::DropTarget::new(String::static_type(), gtk::gdk::DragAction::MOVE);
        let b = browser.clone();
        drop_target.connect_drop(move |_, value, _, _| {
            let Ok(payload) = value.get::<String>() else {
                return false;
            };
            let Some(source_index) = payload.strip_prefix("tab:") else {
                return false;
            };
            let Ok(source_index) = source_index.parse::<usize>() else {
                return false;
            };
            reorder_tabs(&b, source_index, index);
            true
        });
        button.add_controller(drop_target);

        browser.tab_bar.append(&button);
    }

    let add = gtk::Button::with_label("+");
    add.set_tooltip_text(Some("Nueva pestaña"));
    let b = browser.clone();
    add.connect_clicked(move |_| new_tab(&b));
    browser.tab_bar.append(&add);

    let close = gtk::Button::with_label("×");
    close.set_tooltip_text(Some("Cerrar pestaña"));
    close.set_sensitive(tabs.len() > 1);
    let b = browser.clone();
    close.connect_clicked(move |_| close_active_tab(&b));
    browser.tab_bar.append(&close);
}

fn activate_tab(browser: &Browser, index: usize) {
    let path = {
        let tabs = browser.tabs.borrow();
        let Some(tab) = tabs.get(index) else {
            return;
        };
        tab.path.clone()
    };
    browser.active_tab.set(index);
    *browser.current.borrow_mut() = path.clone();
    browser.path_entry.set_text(&path.display());
    close_context_menu(browser);
    rebuild_tab_bar(browser);
    persist_tabs(browser);
    refresh(browser);
}

fn reorder_tabs(browser: &Browser, from: usize, to: usize) {
    let active = browser.active_tab.get();
    let mut tabs = browser.tabs.borrow_mut();
    let Some(active) = reorder_items(&mut tabs, active, from, to) else {
        return;
    };
    if from == to {
        return;
    }

    let path = tabs[active].path.clone();
    drop(tabs);

    browser.active_tab.set(active);
    *browser.current.borrow_mut() = path.clone();
    browser.path_entry.set_text(&path.display());
    rebuild_tab_bar(browser);
    persist_tabs(browser);
    refresh(browser);
}

fn reorder_items<T>(items: &mut Vec<T>, active: usize, from: usize, to: usize) -> Option<usize> {
    if from >= items.len() || to >= items.len() || active >= items.len() {
        return None;
    }
    if from == to {
        return Some(active);
    }

    let moved = items.remove(from);
    items.insert(to, moved);
    Some(if active == from {
        to
    } else if from < active && to >= active {
        active - 1
    } else if from > active && to <= active {
        active + 1
    } else {
        active
    })
}

fn new_tab(browser: &Browser) {
    let path = browser.current.borrow().clone();
    let mut tabs = browser.tabs.borrow_mut();
    tabs.push(TabState {
        path: path.clone(),
        back: Vec::new(),
        forward: Vec::new(),
    });
    let index = tabs.len() - 1;
    drop(tabs);
    browser.active_tab.set(index);
    *browser.current.borrow_mut() = path.clone();
    browser.path_entry.set_text(&path.display());
    rebuild_tab_bar(browser);
    persist_tabs(browser);
    refresh(browser);
}

fn close_active_tab(browser: &Browser) {
    let mut tabs = browser.tabs.borrow_mut();
    if tabs.len() <= 1 {
        return;
    }
    let index = browser.active_tab.get().min(tabs.len() - 1);
    tabs.remove(index);
    let next_index = index.min(tabs.len() - 1);
    let path = tabs[next_index].path.clone();
    drop(tabs);
    browser.active_tab.set(next_index);
    *browser.current.borrow_mut() = path.clone();
    browser.path_entry.set_text(&path.display());
    close_context_menu(browser);
    rebuild_tab_bar(browser);
    persist_tabs(browser);
    refresh(browser);
}

fn persist_tabs(browser: &Browser) {
    let mut settings = Settings::load();
    settings.open_tabs = browser
        .tabs
        .borrow()
        .iter()
        .map(|tab| tab.path.clone())
        .collect();
    settings.active_tab_index = browser.active_tab.get();
    settings.last_location = Some(browser.current.borrow().clone());
    if let Err(error) = settings.save() {
        browser
            .status
            .set_text(&format!("No se guardaron las pestañas: {error}"));
    }
}

fn navigate_up(browser: &Browser) {
    if let Some(parent) = browser.current.borrow().parent() {
        navigate_to(browser, &parent);
    }
}

fn refresh(browser: &Browser) {
    clear_rubberband(&browser.rubberband);
    while let Some(child) = browser.list.first_child() {
        browser.list.remove(&child);
    }
    while let Some(child) = browser.icon_grid.first_child() {
        browser.icon_grid.remove(&child);
    }
    let mode = browser.view_mode.borrow().clone();
    let is_grid = mode == "icons" || mode == "gallery";
    browser.scroller_for_view.set_child(if is_grid {
        Some(browser.icon_grid.upcast_ref::<gtk::Widget>())
    } else {
        Some(browser.list.upcast_ref::<gtk::Widget>())
    });
    let generation = browser.refresh_generation.fetch_add(1, Ordering::Relaxed) + 1;
    browser.status.set_text("Cargando…");
    refresh_home_devices(browser);

    let path = browser.current.borrow().clone();
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(operations::read_directory(&path));
    });

    let browser = browser.clone();
    glib::timeout_add_local(Duration::from_millis(25), move || {
        match receiver.try_recv() {
            Ok(result) => {
                if browser.refresh_generation.load(Ordering::Relaxed) == generation {
                    match result {
                        Ok(entries) => populate_directory(&browser, entries, generation),
                        Err(error) => {
                            browser.status.set_text("No se puede leer esta ubicación");
                            show_error(&browser.window, &error.to_string());
                        }
                    }
                }
                glib::ControlFlow::Break
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => glib::ControlFlow::Break,
        }
    });
}

fn populate_directory(browser: &Browser, mut entries: Vec<FileEntry>, generation: u64) {
    match browser.sort_mode.borrow().as_str() {
        "size" => entries.sort_by(|a, b| {
            b.size_bytes
                .cmp(&a.size_bytes)
                .then_with(|| a.name.cmp(&b.name))
        }),
        "date" => entries.sort_by(|a, b| {
            b.modified
                .cmp(&a.modified)
                .then_with(|| a.name.cmp(&b.name))
        }),
        "type" => entries.sort_by(|a, b| {
            let a_type = a.path.extension().unwrap_or_default().to_lowercase();
            let b_type = b.path.extension().unwrap_or_default().to_lowercase();
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| a_type.cmp(&b_type))
                .then_with(|| a.name.cmp(&b.name))
        }),
        _ => entries.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        }),
    }

    let count = entries.len();
    let thumbnail_paths: Vec<_> = entries
        .iter()
        .filter_map(|entry| {
            let path = entry.path.local_path()?;
            (!entry.is_dir && crate::preview::is_supported_preview(path))
                .then(|| path.to_path_buf())
        })
        .collect();
    let thumbnail_paths = Rc::new(RefCell::new(Some(thumbnail_paths)));
    let mut entries = entries.into_iter();
    let browser_for_render = browser.clone();
    let thumbnails_for_render = thumbnail_paths.clone();
    glib::timeout_add_local(Duration::from_millis(1), move || {
        if browser_for_render
            .refresh_generation
            .load(Ordering::Relaxed)
            != generation
        {
            return glib::ControlFlow::Break;
        }
        let is_grid = browser_for_render.view_mode.borrow().as_str() == "icons"
            || browser_for_render.view_mode.borrow().as_str() == "gallery";
        for _ in 0..64 {
            let Some(entry) = entries.next() else {
                break;
            };
            if is_grid {
                browser_for_render
                    .icon_grid
                    .append(&file_card(&browser_for_render, &entry, browser_for_render.view_mode.borrow().as_str()));
            } else {
                browser_for_render
                    .list
                    .append(&file_row(&browser_for_render, &entry));
            }
        }
        if entries.len() == 0 {
            browser_for_render
                .status
                .set_text(&format!("{count} elementos"));
            if let Some(paths) = thumbnails_for_render.borrow_mut().take() {
                queue_thumbnails(&browser_for_render, paths, generation);
            }
            glib::ControlFlow::Break
        } else {
            glib::ControlFlow::Continue
        }
    });
}

fn queue_thumbnails(browser: &Browser, paths: Vec<PathBuf>, generation: u64) {
    if paths.is_empty() {
        return;
    }
    let (sender, receiver) = std::sync::mpsc::channel();
    let current_generation = browser.refresh_generation.clone();
    std::thread::spawn(move || {
        let mut completed = Vec::new();
        for path in paths {
            if current_generation.load(Ordering::Relaxed) != generation {
                break;
            }
            if crate::preview::thumbnail(&path, 96).is_some() {
                completed.push(path);
            }
        }
        let _ = sender.send(completed);
    });

    let browser = browser.clone();
    glib::timeout_add_local(Duration::from_millis(40), move || {
        match receiver.try_recv() {
            Ok(paths) => {
                if browser.refresh_generation.load(Ordering::Relaxed) == generation {
                    for path in paths {
                        let Some(pixbuf) = crate::preview::thumbnail(&path, 96) else {
                            continue;
                        };
                        let filename = path.file_name().unwrap_or_default().to_string_lossy();
                        let mut row = browser.list.first_child();
                        while let Some(current) = row {
                            let row_path = current
                                .tooltip_text()
                                .map(|tooltip| Location::from_user_input(tooltip.as_str()));
                            if row_path.as_ref().and_then(Location::local_path)
                                == Some(path.as_path())
                                && row_name(&current).as_deref() == Some(filename.as_ref())
                            {
                                if let Some(image) = current
                                    .downcast_ref::<gtk::ListBoxRow>()
                                    .and_then(|row| row.child())
                                    .and_then(|child| child.downcast::<gtk::Box>().ok())
                                    .and_then(|box_| box_.first_child())
                                    .and_then(|child| child.downcast::<gtk::Image>().ok())
                                {
                                    image.set_from_pixbuf(Some(&pixbuf));
                                }
                                break;
                            }
                            row = current.next_sibling();
                        }
                    }
                }
                glib::ControlFlow::Break
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => glib::ControlFlow::Break,
        }
    });
}

fn start_search(browser: &Browser, query: &str) {
    let query = query.trim().to_string();
    if query.is_empty() {
        refresh(browser);
        return;
    }
    if query.chars().count() < 2 {
        filter_rows(browser, &query);
        browser
            .status
            .set_text("Escribe al menos dos caracteres para buscar en subcarpetas");
        return;
    }

    let generation = browser.refresh_generation.fetch_add(1, Ordering::Relaxed) + 1;
    while let Some(child) = browser.list.first_child() {
        browser.list.remove(&child);
    }
    browser.status.set_text("Buscando en subcarpetas…");
    let root = browser.current.borrow().clone();
    let current_generation = browser.refresh_generation.clone();
    let worker_generation = current_generation.clone();
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let result = crate::search::search_recursive_cancellable(
            &root,
            &query,
            &worker_generation,
            generation,
        )
        .and_then(entries_for_paths);
        let _ = sender.send(result);
    });

    let b = browser.clone();
    glib::timeout_add_local(Duration::from_millis(40), move || {
        match receiver.try_recv() {
            Ok(Ok(entries)) => {
                if current_generation.load(Ordering::Relaxed) == generation {
                    if entries.is_empty() {
                        b.status.set_text("No se encontraron elementos");
                    }
                    populate_directory(&b, entries, generation);
                }
                glib::ControlFlow::Break
            }
            Ok(Err(error)) => {
                if error.kind() != std::io::ErrorKind::Interrupted
                    && current_generation.load(Ordering::Relaxed) == generation
                {
                    b.status.set_text("No se pudo completar la búsqueda");
                    show_error(&b.window, &error.to_string());
                }
                glib::ControlFlow::Break
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => glib::ControlFlow::Break,
        }
    });
}

fn create_file_list_header() -> gtk::Box {
    let header = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    header.add_css_class("fecs-list-header");

    let name = gtk::Label::new(Some("Nombre"));
    name.set_hexpand(true);
    name.set_width_chars(18);
    name.set_size_request(160, -1);
    name.set_xalign(0.0);
    name.set_ellipsize(gtk::pango::EllipsizeMode::End);

    let kind = gtk::Label::new(Some("Tipo"));
    kind.set_width_chars(10);
    kind.set_xalign(0.0);

    let size = gtk::Label::new(Some("Tamaño"));
    size.set_width_chars(9);
    size.set_xalign(1.0);

    let modified = gtk::Label::new(Some("Fecha de modificación"));
    modified.set_width_chars(18);
    modified.set_size_request(165, -1);
    modified.set_margin_end(10);
    modified.set_xalign(1.0);

    header.append(&name);
    header.append(&kind);
    header.append(&size);
    header.append(&modified);
    header
}

fn file_type_label(entry: &FileEntry) -> String {
    if entry.is_dir {
        "Carpeta".to_string()
    } else {
        std::path::Path::new(&entry.name)
            .extension()
            .and_then(|ext| ext.to_str())
            .filter(|ext| !ext.is_empty())
            .map(|ext| ext.to_uppercase())
            .unwrap_or_else(|| "Archivo".to_string())
    }
}

fn file_modified_label(entry: &FileEntry) -> String {
    match entry.modified {
        Some(modified) => {
            let datetime: chrono::DateTime<chrono::Local> = modified.into();
            datetime.format("%Y-%m-%d %H:%M").to_string()
        }
        None => String::new(),
    }
}

fn file_row(browser: &Browser, entry: &FileEntry) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.set_widget_name(if entry.is_dir { "directory" } else { "file" });
    let mode = browser.view_mode.borrow().clone();
    let gallery = mode == "gallery" || mode == "icons";
    let h = gtk::Box::new(
        if gallery {
            gtk::Orientation::Vertical
        } else {
            gtk::Orientation::Horizontal
        },
        6,
    );
    h.set_margin_start(6);
    h.set_margin_end(14);
    h.set_margin_top(4);
    h.set_margin_bottom(4);

    let icon_widget = if entry.is_dir {
        let image = gtk::Image::from_icon_name("folder");
        image.add_css_class("fecs-item-icon");
        image.add_css_class("fecs-folder-icon");
        image.set_pixel_size(icon_pixel_size(browser, gallery).max(22));
        image
    } else if let Some(icon_value) = &entry.desktop_icon {
        // Archivo .desktop: intentar resolver el icono desde el fichero .desktop
        match resolve_desktop_icon(icon_value, icon_pixel_size(browser, gallery)) {
            Some(image) => {
                image.add_css_class("fecs-item-icon");
                image
            }
            None => {
                let image = gtk::Image::from_icon_name(file_icon_name(&entry.name));
                image.add_css_class("fecs-item-icon");
                image.set_pixel_size(icon_pixel_size(browser, gallery));
                image
            }
        }
    } else {
        let image = gtk::Image::from_icon_name(file_icon_name(&entry.name));
        image.add_css_class("fecs-item-icon");
        image.set_pixel_size(icon_pixel_size(browser, gallery));
        image
    };
    h.append(&icon_widget);
    let display_name = entry.desktop_name.as_deref().unwrap_or(&entry.name);
    let name = gtk::Label::new(Some(display_name));
    name.set_hexpand(true);
    name.set_xalign(0.0);
    if !gallery {
        name.set_width_chars(18);
        name.set_size_request(160, -1);
        name.set_ellipsize(gtk::pango::EllipsizeMode::End);
    }
    h.append(&name);
    if mode == "details" {
        let kind = gtk::Label::new(Some(&file_type_label(entry)));
        kind.add_css_class("dim-label");
        kind.set_width_chars(10);
        kind.set_xalign(0.0);
        h.append(&kind);

        let size_text = if entry.is_dir { "—" } else { &entry.size_label };
        let size = gtk::Label::new(Some(size_text));
        size.add_css_class("dim-label");
        size.set_width_chars(9);
        size.set_xalign(1.0);
        h.append(&size);

        let modified = gtk::Label::new(Some(&file_modified_label(entry)));
        modified.add_css_class("dim-label");
        modified.set_width_chars(18);
        modified.set_size_request(165, -1);
        modified.set_margin_end(10);
        modified.set_xalign(1.0);
        h.append(&modified);
    }
    row.set_tooltip_text(Some(&entry.path.display()));
    row.set_child(Some(&h));

    let target = entry.path.clone();
    let drag_source = gtk::DragSource::new();
    drag_source.set_actions(gtk::gdk::DragAction::COPY | gtk::gdk::DragAction::MOVE);
    let drag_path = target.clone();
    let drag_browser = browser.clone();
    drag_source.connect_prepare(move |_, _, _| {
        let paths = selected_paths(&drag_browser);
        let paths = if paths.contains(&drag_path) {
            paths
        } else {
            vec![drag_path.clone()]
        };
        let value = encode_drag_payload(&paths).to_value();
        Some(gtk::gdk::ContentProvider::for_value(&value))
    });
    row.add_controller(drag_source);

    if entry.is_dir {
        add_file_drop_targets(&row, browser, &target);
    }

    let left_click = gtk::GestureClick::new();
    left_click.set_button(gtk::gdk::BUTTON_PRIMARY);
    let b = browser.clone();
    let row_left = row.clone();
    left_click.connect_pressed(move |gesture, presses, _, _| {
        select_clicked_row(gesture, &b.list, &row_left, &b.rubberband.anchor_row);
        if presses >= 2 {
            close_context_menu(&b);
            open_row(&b, &row_left);
        }
    });
    row.add_controller(left_click);

    let right_click = gtk::GestureClick::new();
    right_click.set_button(gtk::gdk::BUTTON_SECONDARY);
    let b = browser.clone();
    let row_right = row.clone();
    right_click.connect_pressed(move |gesture, _, _, _| {
        // Clic derecho: si la fila está seleccionada, conserva la selección; si no, selecciona solo esa
        if row_right.is_selected() {
            // No modificar la selección
        } else {
            b.list.unselect_all();
            b.list.select_row(Some(&row_right));
            *b.rubberband.anchor_row.borrow_mut() = Some(row_right.clone());
        }
        show_background_menu(&b, 10, 10);
    });
    row.add_controller(right_click);
    row
}

/// Crea una tarjeta para el FlowBox (vistas Íconos y Galería).
fn file_card(browser: &Browser, entry: &FileEntry, mode: &str) -> gtk::Box {
    let is_gallery = mode == "gallery";
    let card_size = if is_gallery { 200 } else { 140 };
    let card_height = if is_gallery { 190 } else { 145 };

    let card = gtk::Box::new(gtk::Orientation::Vertical, 8);
    card.add_css_class("fecs-card");
    card.set_size_request(card_size, card_height);
    card.set_hexpand(false);
    card.set_vexpand(false);
    card.set_halign(gtk::Align::Center);
    card.set_valign(gtk::Align::Center);

    let display_name = entry.desktop_name.as_deref().unwrap_or(&entry.name);

    // Imagen / icono centrado
    let icon_widget: gtk::Image = if entry.is_dir {
        let image = gtk::Image::from_icon_name("folder");
        image.add_css_class("fecs-item-icon");
        image.add_css_class("fecs-folder-icon");
        if is_gallery {
            image.set_pixel_size(96);
        } else {
            image.set_pixel_size(80);
        }
        image
    } else if let Some(local) = entry.path.local_path() {
        if is_gallery && crate::preview::is_supported_preview(&local) {
            // Galería: miniatura real para imágenes y PDF
            if let Some(pixbuf) = crate::preview::thumbnail(&local, 128) {
                let texture = gtk::gdk::Texture::for_pixbuf(&pixbuf);
                let image = gtk::Image::from_paintable(Some(&texture));
                image.set_pixel_size(128);
                image.set_halign(gtk::Align::Center);
                image.set_valign(gtk::Align::Center);
                image
            } else {
                fallback_icon_image(entry, is_gallery)
            }
        } else {
            fallback_icon_image(entry, is_gallery)
        }
    } else {
        fallback_icon_image(entry, is_gallery)
    };
    card.append(&icon_widget);

    // Nombre centrado, máximo 2 líneas con …
    let name = gtk::Label::new(Some(display_name));
    name.set_halign(gtk::Align::Center);
    name.set_valign(gtk::Align::Center);
    name.set_hexpand(true);
    name.set_ellipsize(gtk::pango::EllipsizeMode::End);
    name.set_max_width_chars(16);
    name.set_lines(2);
    name.add_css_class("fecs-card-name");
    card.append(&name);

    card.set_tooltip_text(Some(&entry.path.display()));

    // Arrastre
    let target = entry.path.clone();
    let drag_source = gtk::DragSource::new();
    drag_source.set_actions(gtk::gdk::DragAction::COPY | gtk::gdk::DragAction::MOVE);
    let drag_path = target.clone();
    let drag_browser = browser.clone();
    drag_source.connect_prepare(move |_, _, _| {
        let paths = selected_paths(&drag_browser);
        let paths = if paths.contains(&drag_path) {
            paths
        } else {
            vec![drag_path.clone()]
        };
        let value = encode_drag_payload(&paths).to_value();
        Some(gtk::gdk::ContentProvider::for_value(&value))
    });
    card.add_controller(drag_source);

    if entry.is_dir {
        add_file_drop_targets_widget(&card.upcast_ref::<gtk::Widget>(), browser, &target);
    }

    // Doble clic para abrir
    let left_click = gtk::GestureClick::new();
    left_click.set_button(gtk::gdk::BUTTON_PRIMARY);
    let b = browser.clone();
    let card_left = card.clone();
    left_click.connect_pressed(move |gesture, presses, _, _| {
        if presses >= 2 {
            close_context_menu(&b);
            if let Some(path) = card_left.tooltip_text() {
                let path = Location::from_user_input(path.as_str());
                if path.local_path().map(|p| p.is_dir()).unwrap_or(false) {
                    navigate_to(&b, &path);
                } else if let Err(error) = operations::open_with_default(&path) {
                    show_error(&b.window, &error.to_string());
                }
            }
        }
    });
    card.add_controller(left_click);

    // Clic derecho para menú contextual
    let right_click = gtk::GestureClick::new();
    right_click.set_button(gtk::gdk::BUTTON_SECONDARY);
    let b = browser.clone();
    let card_right = card.clone();
    right_click.connect_pressed(move |_, _, _, _| {
        if let Some(path) = card_right.tooltip_text() {
            let path = Location::from_user_input(path.as_str());
            b.list.unselect_all();
            show_background_menu(&b, 10, 10);
            let _ = path;
        }
    });
    card.add_controller(right_click);

    card
}

fn fallback_icon_image(entry: &FileEntry, is_gallery: bool) -> gtk::Image {
    let size = if is_gallery { 96 } else { 80 };
    let image = if let Some(icon_value) = &entry.desktop_icon {
        match resolve_desktop_icon(icon_value, size) {
            Some(img) => {
                img.add_css_class("fecs-item-icon");
                img
            }
            None => {
                let img = gtk::Image::from_icon_name(file_icon_name(&entry.name));
                img.add_css_class("fecs-item-icon");
                img.set_pixel_size(size);
                img
            }
        }
    } else {
        let img = gtk::Image::from_icon_name(file_icon_name(&entry.name));
        img.add_css_class("fecs-item-icon");
        img.set_pixel_size(size);
        img
    };
    image.set_halign(gtk::Align::Center);
    image.set_valign(gtk::Align::Center);
    image
}

fn add_file_drop_targets_widget(widget: &gtk::Widget, browser: &Browser, target: &Location) {
    let drop_target = gtk::DropTarget::new(
        glib::Type::OBJECT,
        gtk::gdk::DragAction::COPY | gtk::gdk::DragAction::MOVE,
    );
    let browser = browser.clone();
    let target = target.clone();
    drop_target.connect_drop(move |_, value, _, _| {
        let _ = value;
        let _ = &browser;
        let _ = &target;
        true
    });
    widget.add_controller(drop_target);
}

fn file_icon_name(name: &str) -> &'static str {
    let ext = std::path::Path::new(name)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match ext.as_str() {
        // Imágenes - mantener miniatura real, fallback a icono a color
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "tif" | "tiff" | "avif" => {
            "image-x-generic"
        }
        // Video - icono a color
        "mp4" | "mkv" | "mov" | "avi" | "webm" | "wmv" | "m4v" | "mpeg" | "mpg" | "ogv" | "flv" => {
            "video-x-generic"
        }
        // Audio - icono a color
        "mp3" | "wav" | "flac" | "ogg" | "m4a" | "opus" => "audio-x-generic",
        // PDF - mantener miniatura si se genera, fallback a icono a color
        "pdf" => "application-pdf",
        // Archivos comprimidos - acento morado/dorado
        "zip" | "7z" | "rar" | "tar" | "gz" | "xz" | "bz2" | "zst" => "package-x-generic",
        // Documentos de Office - acento azul
        "docx" | "doc" | "odt" | "rtf" => "x-office-document",
        // Hojas de cálculo - acento verde
        "xlsx" | "xls" | "ods" | "csv" => "x-office-spreadsheet",
        // Presentaciones - acento naranja/rojo
        "pptx" | "ppt" | "odp" => "x-office-presentation",
        // Código y scripts - icono a color
        "rs" | "c" | "h" | "cpp" | "cc" | "cxx" | "hpp" | "js" | "ts" | "jsx" | "tsx"
        | "py" | "toml" | "json" | "html" | "htm" | "css" | "scss" | "sass" | "less"
        | "xml" | "yaml" | "yml" | "sh" | "bash" | "zsh" | "fish" | "lua" | "go"
        | "java" | "kt" | "kts" | "rb" | "php" | "pl" | "pm" | "swift" | "dart"
        | "cs" | "fs" | "vb" | "sql" | "r" | "m" | "jl" | "ex" | "exs" | "erl"
        | "hrl" | "clj" | "cljs" | "edn" | "hs" | "elm" | "purs" | "zig" | "nim"
        | "v" | "sv" | "vhd" | "vhdl" => "text-x-script",
        // Markdown y texto plano
        "md" | "markdown" | "txt" | "log" | "ini" | "cfg" | "conf" => "text-x-generic",
        _ => "text-x-generic",
    }
}

fn add_file_drop_targets(row: &gtk::ListBoxRow, browser: &Browser, destination: &Location) {
    let actions = gtk::gdk::DragAction::COPY | gtk::gdk::DragAction::MOVE;
    let destination = destination.clone();
    let drop_target = gtk::DropTarget::new(String::static_type(), actions);
    let b = browser.clone();
    let target = destination.clone();
    drop_target.connect_drop(move |drop, value, _, _| {
        let Ok(payload) = value.get::<String>() else {
            return false;
        };
        let Some(sources) = decode_drag_payload(&payload) else {
            return false;
        };
        let copy = drop
            .current_event_state()
            .contains(gtk::gdk::ModifierType::CONTROL_MASK);
        transfer_dropped_files(&b, sources, &target, copy);
        true
    });
    row.add_controller(drop_target);

    let drop_target = gtk::DropTarget::new(gtk::gdk::FileList::static_type(), actions);
    let b = browser.clone();
    drop_target.connect_drop(move |drop, value, _, _| {
        let Ok(file_list) = value.get::<gtk::gdk::FileList>() else {
            return false;
        };
        let sources = file_list
            .files()
            .into_iter()
            .map(Location::from_file)
            .collect::<Vec<_>>();
        if sources.is_empty() {
            return true;
        }
        let copy = drop
            .current_event_state()
            .contains(gtk::gdk::ModifierType::CONTROL_MASK);
        transfer_dropped_files(&b, sources, &destination, copy);
        true
    });
    row.add_controller(drop_target);
}

fn encode_drag_payload(paths: &[Location]) -> String {
    let uris = paths
        .iter()
        .map(|path| path.to_file().uri().to_string())
        .collect::<Vec<_>>()
        .join("\n");
    format!("files\n{uris}")
}

fn decode_drag_payload(payload: &str) -> Option<Vec<Location>> {
    let uris = payload.strip_prefix("files\n")?;
    let paths = uris
        .lines()
        .filter(|uri| !uri.is_empty())
        .map(|uri| Location::from_file(gio::File::for_uri(uri)))
        .collect::<Vec<_>>();
    (!paths.is_empty()).then_some(paths)
}

fn transfer_dropped_files(
    browser: &Browser,
    sources: Vec<Location>,
    destination: &Location,
    copy: bool,
) {
    let destination = destination.clone();
    let (sender, receiver) = std::sync::mpsc::channel();
    browser.status.set_text(if copy {
        "Copiando elementos…"
    } else {
        "Moviendo elementos…"
    });
    std::thread::spawn(move || {
        let mut completed = 0;
        let mut errors = Vec::new();
        for source in sources {
            let Some(name) = source.basename() else {
                errors.push(format!(
                    "No se pudo determinar el nombre: {}",
                    source.display()
                ));
                continue;
            };
            let is_dir = match source.is_directory() {
                Ok(is_dir) => is_dir,
                Err(error) => {
                    errors.push(format!("{}: {error}", source.display()));
                    continue;
                }
            };
            if copy {
                match source.is_symlink() {
                    Ok(true) => {
                        errors.push(format!(
                            "No se copiaron enlaces simbólicos: {}",
                            source.display()
                        ));
                        continue;
                    }
                    Ok(false) => {}
                    Err(error) => {
                        errors.push(format!("{}: {error}", source.display()));
                        continue;
                    }
                }
            }
            if source == destination || (is_dir && source.contains(&destination)) {
                errors.push(format!(
                    "No se puede transferir {} dentro de sí mismo",
                    source.display()
                ));
                continue;
            }
            let target = destination.child(&name);
            let result = if copy {
                operations::copy_path(&source, &target)
            } else {
                operations::move_path(&source, &target)
            };
            match result {
                Ok(()) => completed += 1,
                Err(error) => errors.push(format!("{}: {error}", source.display())),
            }
        }
        let _ = sender.send((completed, errors, copy));
    });

    let browser = browser.clone();
    glib::timeout_add_local(Duration::from_millis(40), move || {
        match receiver.try_recv() {
            Ok((completed, errors, copy)) => {
                refresh(&browser);
                if browser.split_visible.get() {
                    refresh_secondary(&browser);
                }
                browser.status.set_text(&format!(
                    "{}: {completed} completados, {} errores",
                    if copy { "Copiados" } else { "Movidos" },
                    errors.len()
                ));
                if !errors.is_empty() {
                    show_error(&browser.window, &errors.join("\n"));
                }
                glib::ControlFlow::Break
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => glib::ControlFlow::Break,
        }
    });
}

fn filter_rows(browser: &Browser, query: &str) {
    let query = query.to_lowercase();
    let mut child = browser.list.first_child();
    while let Some(row) = child {
        child = row.next_sibling();
        let matches = row_name(&row)
            .map(|name| query.is_empty() || name.to_lowercase().contains(&query))
            .unwrap_or(query.is_empty());
        row.set_visible(matches);
    }
}

fn row_name(row: &gtk::Widget) -> Option<String> {
    let row = row.downcast_ref::<gtk::ListBoxRow>()?;
    let box_ = row.child()?.downcast::<gtk::Box>().ok()?;
    let mut child = box_.first_child();
    while let Some(widget) = child {
        if let Ok(label) = widget.clone().downcast::<gtk::Label>() {
            return Some(label.text().to_string());
        }
        child = widget.next_sibling();
    }
    None
}

fn selected_paths(browser: &Browser) -> Vec<Location> {
    browser
        .list
        .selected_rows()
        .iter()
        .filter_map(|row| {
            row.tooltip_text()
                .map(|text| Location::from_user_input(text.as_str()))
                .or_else(|| {
                    row_name(row.upcast_ref()).map(|name| browser.current.borrow().child(&name))
                })
        })
        .collect()
}

fn secondary_selected_paths(browser: &Browser) -> Vec<Location> {
    browser
        .secondary_list
        .selected_rows()
        .iter()
        .filter_map(|row| {
            row.tooltip_text()
                .map(|text| Location::from_user_input(text.as_str()))
        })
        .collect()
}

fn open_name_dialog(
    browser: &Browser,
    title: &str,
    label: &str,
    initial: Option<&str>,
    callback: impl Fn(&Browser, String) + 'static,
) {
    let dialog = gtk::Dialog::builder()
        .title(title)
        .transient_for(&browser.window)
        .modal(true)
        .build();
    let entry = gtk::Entry::builder().placeholder_text(label).build();
    if let Some(initial) = initial {
        entry.set_text(initial);
    }
    let entry_for_response = entry.clone();
    dialog.content_area().append(&entry);
    dialog.add_button("_Cancelar", gtk::ResponseType::Cancel);
    dialog.add_button("_Aceptar", gtk::ResponseType::Ok);
    let b = browser.clone();
    dialog.connect_response(move |dialog, response| {
        if response == gtk::ResponseType::Ok {
            let name = entry_for_response.text().trim().to_string();
            if !name.is_empty()
                && name != "."
                && name != ".."
                && !name.contains('/')
                && !name.contains('\0')
            {
                callback(&b, name);
            } else {
                show_error(&b.window, "Introduce un nombre válido sin separadores.");
            }
        }
        dialog.close();
    });
    entry.grab_focus();
    dialog.present();
}

fn select_clicked_row(
    gesture: &gtk::GestureClick,
    list: &gtk::ListBox,
    row: &gtk::ListBoxRow,
    anchor: &Rc<RefCell<Option<gtk::ListBoxRow>>>,
) {
    let modifiers = gesture
        .last_event(None)
        .map(|event| event.modifier_state())
        .unwrap_or(gtk::gdk::ModifierType::empty());
    let ctrl = modifiers.contains(gtk::gdk::ModifierType::CONTROL_MASK);
    let shift = modifiers.contains(gtk::gdk::ModifierType::SHIFT_MASK);

    if ctrl {
        if row.is_selected() {
            list.unselect_row(row);
        } else {
            list.select_row(Some(row));
        }
        *anchor.borrow_mut() = Some(row.clone());
        return;
    }
    if shift {
        if let Some(anchor_row) = anchor.borrow().as_ref() {
            // Seleccionar rango entre anchor y la fila actual
            let mut child = list.first_child();
            let mut in_range = false;
            while let Some(row_widget) = child {
                if let Some(r) = row_widget.downcast_ref::<gtk::ListBoxRow>() {
                    if r == anchor_row || r == row {
                        in_range = !in_range;
                    }
                    if in_range {
                        list.select_row(Some(r));
                    }
                }
                child = row_widget.next_sibling();
            }
        } else {
            list.select_row(Some(row));
        }
        *anchor.borrow_mut() = Some(row.clone());
        return;
    }
    list.unselect_all();
    list.select_row(Some(row));
    *anchor.borrow_mut() = Some(row.clone());
}

fn open_row(browser: &Browser, row: &gtk::ListBoxRow) {
    let Some(path) = row
        .tooltip_text()
        .map(|text| Location::from_user_input(text.as_str()))
    else {
        return;
    };
    if row.widget_name().as_str() == "directory" {
        navigate_to(browser, &path);
    } else if let Err(error) = operations::open_with_default(&path) {
        show_error(&browser.window, &error.to_string());
    }
}

fn open_selected(browser: &Browser) {
    let selected_rows = browser.list.selected_rows();
    let Some(row) = selected_rows.first() else {
        return;
    };
    open_row(browser, row);
}

fn show_background_menu(browser: &Browser, x: i32, y: i32) {
    close_context_menu(browser);
    let popover = gtk::Popover::new();
    popover.set_has_arrow(false);
    popover.set_autohide(true);
    popover.set_position(gtk::PositionType::Bottom);
    popover.set_parent(&browser.list);
    popover.set_pointing_to(Some(&gtk::gdk::Rectangle::new(x, y, 1, 1)));
    popover.connect_closed(|popover| {
        if popover.parent().is_some() {
            popover.unparent();
        }
    });

    let menu = gtk::Box::new(gtk::Orientation::Vertical, 2);
    menu.add_css_class("fecs-context-menu");
    menu.set_margin_start(6);
    menu.set_margin_end(6);
    menu.set_margin_top(6);
    menu.set_margin_bottom(6);

    let selection_exists = !selected_paths(browser).is_empty();
    let open = gtk::Button::with_label("Abrir");
    open.set_sensitive(selected_paths(browser).len() == 1);
    let b = browser.clone();
    open.connect_clicked(move |_| {
        close_context_menu(&b);
        open_selected(&b);
    });
    menu.append(&open);

    let copy = gtk::Button::with_label("Copiar");
    copy.set_sensitive(selection_exists);
    let b = browser.clone();
    copy.connect_clicked(move |_| {
        close_context_menu(&b);
        copy_selected(&b, false);
    });
    menu.append(&copy);

    let cut = gtk::Button::with_label("Cortar");
    cut.set_sensitive(selection_exists);
    let b = browser.clone();
    cut.connect_clicked(move |_| {
        close_context_menu(&b);
        copy_selected(&b, true);
    });
    menu.append(&cut);

    let paste = gtk::Button::with_label("Pegar");
    paste.set_sensitive(!browser.clipboard.borrow().is_empty());
    let b = browser.clone();
    paste.connect_clicked(move |_| {
        close_context_menu(&b);
        paste_selected(&b);
    });
    menu.append(&paste);

    let new_folder = gtk::Button::with_label("Nueva carpeta");
    let b = browser.clone();
    new_folder.connect_clicked(move |_| {
        close_context_menu(&b);
        open_name_dialog(
            &b,
            "Nueva carpeta",
            "Nombre de la carpeta",
            None,
            |browser, name| {
                let target = browser.current.borrow().child(&name);
                run_io_task(browser, "Creando carpeta…", move || {
                    operations::create_folder(&target)
                });
            },
        );
    });
    menu.append(&new_folder);

    let rename = gtk::Button::with_label("Renombrar");
    rename.set_sensitive(selected_paths(browser).len() == 1);
    let b = browser.clone();
    rename.connect_clicked(move |_| {
        close_context_menu(&b);
        rename_selected(&b);
    });
    menu.append(&rename);

    let delete = gtk::Button::with_label("Eliminar permanentemente");
    delete.set_sensitive(selection_exists);
    let b = browser.clone();
    delete.connect_clicked(move |_| {
        close_context_menu(&b);
        delete_selected(&b);
    });
    menu.append(&delete);

    let properties = gtk::Button::with_label("Propiedades");
    let b = browser.clone();
    properties.connect_clicked(move |_| {
        close_context_menu(&b);
        show_selected_properties(&b);
    });
    menu.append(&properties);

    let terminal = gtk::Button::with_label("Abrir terminal aquí");
    let b = browser.clone();
    terminal.connect_clicked(move |_| {
        close_context_menu(&b);
        open_terminal(&b);
    });
    menu.append(&terminal);

    let organize = gtk::Button::with_label("Organizar archivos");
    organize.set_sensitive(browser.current.borrow().local_path().is_some());
    let b = browser.clone();
    organize.connect_clicked(move |_| {
        close_context_menu(&b);
        if let Some(path) = b.current.borrow().local_path() {
            let _ = crate::organizer::ui::show(&b.window, path);
        }
    });
    menu.append(&organize);

    let select_all = gtk::Button::with_label("Seleccionar todo");
    let b = browser.clone();
    select_all.connect_clicked(move |_| {
        close_context_menu(&b);
        b.list.select_all();
    });
    menu.append(&select_all);

    let refresh_button = gtk::Button::with_label("Actualizar");
    let b = browser.clone();
    refresh_button.connect_clicked(move |_| {
        close_context_menu(&b);
        refresh(&b);
    });
    menu.append(&refresh_button);

    popover.set_child(Some(&menu));
    *browser.context_popover.borrow_mut() = Some(popover.downgrade());
    popover.popup();
}

fn close_context_menu(browser: &Browser) {
    if let Some(popover) = browser
        .context_popover
        .borrow_mut()
        .take()
        .and_then(|popover| popover.upgrade())
    {
        popover.popdown();
        if popover.parent().is_some() {
            popover.unparent();
        }
    }
}

fn copy_selected(browser: &Browser, cut: bool) {
    let paths = selected_paths(browser);
    if paths.is_empty() {
        browser.status.set_text("Selecciona uno o más elementos");
        return;
    }
    *browser.clipboard.borrow_mut() = paths;
    *browser.clipboard_cut.borrow_mut() = cut;
    browser.status.set_text(if cut {
        "Elementos preparados para cortar"
    } else {
        "Elementos preparados para copiar"
    });
}

fn run_io_task(
    browser: &Browser,
    status_text: &str,
    operation: impl FnOnce() -> std::io::Result<()> + Send + 'static,
) {
    browser.status.set_text(status_text);
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(operation());
    });

    let browser = browser.clone();
    glib::timeout_add_local(Duration::from_millis(40), move || {
        match receiver.try_recv() {
            Ok(Ok(())) => {
                browser.status.set_text("Operación completada");
                refresh(&browser);
                if browser.split_visible.get() {
                    refresh_secondary(&browser);
                }
                glib::ControlFlow::Break
            }
            Ok(Err(error)) => {
                browser.status.set_text("No se pudo completar la operación");
                show_error(&browser.window, &error.to_string());
                refresh(&browser);
                if browser.split_visible.get() {
                    refresh_secondary(&browser);
                }
                glib::ControlFlow::Break
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                browser
                    .status
                    .set_text("La operación terminó inesperadamente");
                show_error(&browser.window, "Se perdió la respuesta de la operación.");
                glib::ControlFlow::Break
            }
        }
    });
}

fn paste_selected(browser: &Browser) {
    let sources = browser.clipboard.borrow().clone();
    if sources.is_empty() {
        browser.status.set_text("El portapapeles está vacío");
        return;
    }
    let destination = browser.current.borrow().clone();
    let cut = *browser.clipboard_cut.borrow();
    let (sender, receiver) = std::sync::mpsc::channel();
    browser.status.set_text("Copiando elementos…");
    std::thread::spawn(move || {
        let mut completed = 0;
        let mut failed = Vec::new();
        for source in sources {
            let Some(name) = source.basename() else {
                failed.push((
                    source.clone(),
                    "No se pudo determinar el nombre".to_string(),
                ));
                continue;
            };
            let is_symlink = match source.is_symlink() {
                Ok(value) => value,
                Err(error) => {
                    failed.push((source.clone(), error.to_string()));
                    continue;
                }
            };
            if is_symlink {
                failed.push((
                    source.clone(),
                    "No se pegaron enlaces simbólicos".to_string(),
                ));
                continue;
            }
            let target = destination.child(&name);
            let result = if cut {
                operations::move_path(&source, &target)
            } else {
                operations::copy_path(&source, &target)
            };
            match result {
                Ok(()) => completed += 1,
                Err(error) => failed.push((source, error.to_string())),
            }
        }
        let _ = sender.send((completed, failed));
    });

    let b = browser.clone();
    glib::timeout_add_local(Duration::from_millis(40), move || {
        match receiver.try_recv() {
            Ok((completed, failed)) => {
                if cut {
                    let remaining: Vec<_> = failed.iter().map(|(path, _)| path.clone()).collect();
                    *b.clipboard.borrow_mut() = remaining;
                    if b.clipboard.borrow().is_empty() {
                        *b.clipboard_cut.borrow_mut() = false;
                    }
                }
                refresh(&b);
                if failed.is_empty() {
                    b.status.set_text(&format!("{completed} elementos pegados"));
                } else {
                    b.status
                        .set_text(&format!("{completed} pegados; {} errores", failed.len()));
                    let errors = failed
                        .iter()
                        .map(|(path, error)| format!("{}: {error}", path.display()))
                        .collect::<Vec<_>>()
                        .join("\n");
                    show_error(&b.window, &errors);
                }
                glib::ControlFlow::Break
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => glib::ControlFlow::Break,
        }
    });
}

fn rename_selected(browser: &Browser) {
    let paths = selected_paths(browser);
    if paths.len() != 1 {
        browser
            .status
            .set_text("Selecciona exactamente un elemento para renombrar");
        return;
    }
    let source = paths[0].clone();
    let initial = source.basename().unwrap_or_default();
    open_name_dialog(
        browser,
        "Renombrar",
        "Nuevo nombre",
        Some(&initial),
        move |browser, name| {
            let destination = browser.current.borrow().child(&name);
            let source = source.clone();
            run_io_task(browser, "Renombrando elemento…", move || {
                operations::rename_path(&source, &destination)
            });
        },
    );
}

fn delete_selected(browser: &Browser) {
    let paths = selected_paths(browser);
    if paths.is_empty() {
        browser.status.set_text("Selecciona uno o más elementos");
        return;
    }
    let count = paths.len();
    let dialog = gtk::AlertDialog::builder()
        .message("Eliminar permanentemente")
        .detail(&format!(
            "Se eliminarán permanentemente {count} elemento(s). Esta acción no se puede deshacer."
        ))
        .buttons(["Cancelar", "Eliminar"].to_vec())
        .cancel_button(0)
        .default_button(0)
        .build();
    let b = browser.clone();
    let parent = b.window.clone();
    dialog.choose(Some(&parent), gio::Cancellable::NONE, move |result| {
        if matches!(result, Ok(1)) {
            b.status.set_text("Eliminando elementos…");
            let (sender, receiver) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let mut deleted = 0;
                let mut errors = Vec::new();
                for path in paths {
                    match operations::delete_path(&path) {
                        Ok(()) => deleted += 1,
                        Err(error) => errors.push(format!("{}: {}", path.display(), error)),
                    }
                }
                let _ = sender.send((deleted, errors));
            });
            let b = b.clone();
            glib::timeout_add_local(Duration::from_millis(40), move || {
                match receiver.try_recv() {
                    Ok((deleted, errors)) => {
                        refresh(&b);
                        if errors.is_empty() {
                            b.status
                                .set_text(&format!("{deleted} elementos eliminados"));
                        } else {
                            b.status.set_text(&format!(
                                "{deleted} eliminados; {} errores",
                                errors.len()
                            ));
                            show_error(&b.window, &errors.join("\n"));
                        }
                        glib::ControlFlow::Break
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => glib::ControlFlow::Break,
                }
            });
        }
    });
}

fn show_selected_properties(browser: &Browser) {
    let paths = selected_paths(browser);
    let path = paths
        .first()
        .cloned()
        .unwrap_or_else(|| browser.current.borrow().clone());
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(operations::entry_for_path(&path).map(|entry| (path, entry)));
    });

    let browser = browser.clone();
    glib::timeout_add_local(Duration::from_millis(40), move || {
        match receiver.try_recv() {
            Ok(Ok((path, entry))) => {
                let mut details = format!("Ubicación:\n{}\n\n", path.display());
                details.push_str(&format!(
                    "Tipo: {}\nTamaño: {}\n",
                    if entry.is_dir { "Carpeta" } else { "Archivo" },
                    entry.size_label
                ));
                if let Some(modified) = entry.modified {
                    let datetime: chrono::DateTime<chrono::Local> = modified.into();
                    details.push_str(&format!(
                        "Modificado: {}\n",
                        datetime.format("%Y-%m-%d %H:%M:%S")
                    ));
                }
                let dialog = gtk::AlertDialog::builder()
                    .message("Propiedades")
                    .detail(&details)
                    .build();
                dialog.show(Some(&browser.window));
                glib::ControlFlow::Break
            }
            Ok(Err(error)) => {
                show_error(&browser.window, &error.to_string());
                glib::ControlFlow::Break
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                show_error(
                    &browser.window,
                    "No se pudo completar la consulta de propiedades.",
                );
                glib::ControlFlow::Break
            }
        }
    });
}

fn open_terminal(browser: &Browser) {
    let location = browser.current.borrow().clone();
    open_terminal_location(browser, &location);
}

fn open_terminal_location(browser: &Browser, location: &Location) {
    let Some(path) = location.local_path() else {
        show_error(
            &browser.window,
            "No se puede iniciar un terminal directamente en una ubicación GVfs.",
        );
        return;
    };
    let path_str = path.to_string_lossy().to_string();

    let mut candidates: Vec<(String, Vec<String>)> = Vec::new();

    // Paso 1: variable de entorno $TERMINAL (prioridad máxima)
    if let Ok(term) = std::env::var("TERMINAL") {
        if !term.is_empty() {
            let args: Vec<String> = match term.as_str() {
                "kitty" => vec!["--directory".to_string(), path_str.clone()],
                "alacritty" => {
                    vec!["--working-directory".to_string(), path_str.clone()]
                }
                "ghostty" => vec![format!("--working-directory={}", path_str)],
                "wezterm" => {
                    vec!["start".to_string(), "--cwd".to_string(), path_str.clone()]
                }
                "konsole" => vec!["--workdir".to_string(), path_str.clone()],
                "gnome-terminal" => {
                    vec![format!("--working-directory={}", path_str)]
                }
                "ptyxis" => vec![format!("--working-directory={}", path_str)],
                _ => vec![],
            };
            candidates.push((term, args));
        }
    }

    // Paso 2: KDE — leer TerminalApplication= en ~/.config/kdeglobals
    if let Ok(desktop) = std::env::var("XDG_CURRENT_DESKTOP") {
        if desktop.contains("kde") {
            let mut kde_found = false;
            if let Ok(home) = std::env::var("HOME") {
                let kde_path = format!("{}/.config/kdeglobals", home);
                if let Ok(content) = std::fs::read_to_string(&kde_path) {
                    for line in content.lines() {
                        let line = line.trim();
                        if let Some(app) = line.strip_prefix("TerminalApplication=") {
                            let app = app.trim();
                            if !app.is_empty() {
                                candidates.push((app.to_string(), vec![]));
                                kde_found = true;
                                break;
                            }
                        }
                    }
                }
            }
            if !kde_found {
                candidates.push((
                    "konsole".to_string(),
                    vec!["--workdir".to_string(), path_str.clone()],
                ));
            }
        }
    }

    // Paso 3: terminal por defecto según $XDG_CURRENT_DESKTOP
    if let Ok(desktop) = std::env::var("XDG_CURRENT_DESKTOP") {
        if desktop.contains("kde") {
            // Ya manejado en el paso 2
        } else if desktop.contains("GNOME") {
            candidates.push((
                "gnome-terminal".to_string(),
                vec![format!("--working-directory={}", path_str)],
            ));
        } else if desktop.contains("xfce") {
            candidates.push((
                "xfce4-terminal".to_string(),
                vec![format!("--working-directory={}", path_str)],
            ));
        } else if desktop.contains("LXQt") {
            candidates.push((
                "qterminal".to_string(),
                vec!["-w".to_string(), path_str.clone()],
            ));
        }
    }

    // Paso 4: respaldos finales en orden estricto
    let fallbacks: Vec<(String, Vec<String>)> = vec![
        (
            "kitty".to_string(),
            vec!["--directory".to_string(), path_str.clone()],
        ),
        (
            "alacritty".to_string(),
            vec!["--working-directory".to_string(), path_str.clone()],
        ),
        (
            "ghostty".to_string(),
            vec![format!("--working-directory={}", path_str)],
        ),
        (
            "wezterm".to_string(),
            vec!["start".to_string(), "--cwd".to_string(), path_str.clone()],
        ),
        ("konsole".to_string(), vec![]),
        ("gnome-terminal".to_string(), vec![]),
        ("xfce4-terminal".to_string(), vec![]),
        ("x-terminal-emulator".to_string(), vec![]),
        ("xterm".to_string(), vec![]),
    ];
    candidates.extend(fallbacks);

    // Intentar cada candidato en orden hasta que uno tenga éxito
    let mut opened = false;
    for (cmd, args) in &candidates {
        let mut child = std::process::Command::new(cmd);
        for arg in args {
            child.arg(arg);
        }
        child.current_dir(&path);
        if child.spawn().is_ok() {
            opened = true;
            break;
        }
    }

    if !opened {
        show_error(
            &browser.window,
            "No se pudo abrir el terminal: ningún terminal disponible en el sistema.",
        );
    }
}

fn apply_theme_class(window: &adw::ApplicationWindow, dark: bool, glass: bool) {
    if dark {
        window.add_css_class("dark");
    } else {
        window.remove_css_class("dark");
    }
    if glass {
        window.add_css_class("theme-glass");
    } else {
        window.remove_css_class("theme-glass");
    }
}

fn show_settings(browser: &Browser) {
    let current = Settings::load();
    let dialog = gtk::Dialog::builder()
        .title("Configuración")
        .transient_for(&browser.window)
        .modal(true)
        .build();
    let content = dialog.content_area();
    content.set_spacing(10);
    content.set_margin_start(12);
    content.set_margin_end(12);
    content.set_margin_top(12);
    content.set_margin_bottom(12);

    let theme_combo = gtk::ComboBoxText::new();
    theme_combo.append_text("Automático");
    theme_combo.append_text("Claro");
    theme_combo.append_text("Oscuro");
    theme_combo.append_text("Vidrio");
    theme_combo.set_active(Some(match current.theme.as_str() {
        "light" => 1,
        "dark" => 2,
        "glass" => 3,
        _ => 0,
    }));
    content.append(&gtk::Label::new(Some("Tema de interfaz")));
    content.append(&theme_combo);
    let theme_hint = gtk::Label::new(Some(
        "Automático usa la apariencia actual del sistema; el cambio se aplica al guardar.",
    ));
    theme_hint.set_wrap(true);
    theme_hint.set_xalign(0.0);
    theme_hint.add_css_class("dim-label");
    content.append(&theme_hint);

    let icon_spin = gtk::SpinButton::with_range(16.0, 96.0, 2.0);
    icon_spin.set_value(f64::from(current.icon_size));
    content.append(&gtk::Label::new(Some("Tamaño de iconos")));
    content.append(&icon_spin);

    let density_model = gtk::StringList::new(&["Compacta", "Cómoda", "Espaciosa"]);
    let density_combo = gtk::DropDown::new(Some(density_model), None::<gtk::Expression>);
    density_combo.set_selected(match density_id(&current.density) {
        "compact" => 0,
        "spacious" => 2,
        _ => 1,
    });
    content.append(&gtk::Label::new(Some("Densidad de la lista")));
    content.append(&density_combo);

    let restore = gtk::CheckButton::with_label("Restaurar ubicación al iniciar");
    restore.set_active(current.restore_tabs);
    content.append(&restore);

    dialog.add_button("_Cancelar", gtk::ResponseType::Cancel);
    dialog.add_button("_Guardar", gtk::ResponseType::Ok);
    let b = browser.clone();
    dialog.connect_response(move |dialog, response| {
        if response == gtk::ResponseType::Ok {
            let mut settings = Settings::load();
            settings.theme = match theme_combo.active() {
                Some(0) => "auto",
                Some(1) => "light",
                Some(2) => "dark",
                Some(3) => "glass",
                _ => "auto",
            }
            .into();
            settings.icon_size = icon_spin.value_as_int().clamp(16, 96) as u16;
            settings.density = match density_combo.selected() {
                0 => "compact",
                2 => "spacious",
                _ => "comfortable",
            }
            .into();
            settings.restore_tabs = restore.is_active();
            if let Err(error) = settings.save() {
                show_error(&b.window, &error.to_string());
            } else {
                let scheme = match settings.theme.as_str() {
                    "dark" => adw::ColorScheme::ForceDark,
                    "light" => adw::ColorScheme::ForceLight,
                    _ => adw::ColorScheme::Default,
                };
                adw::StyleManager::default().set_color_scheme(scheme);
                apply_theme_class(&b.window, adw::StyleManager::default().is_dark(), settings.theme == "glass");
                apply_preferences(&b, settings.icon_size, &settings.density, &settings.theme);
            }
        }
        dialog.close();
    });
    dialog.present();
}

fn undo_last_organization(browser: &Browser) {
    let path = dirs::config_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("fecs-explorer")
        .join("fecs-last-organization.json");
    if !path.is_file() {
        browser
            .status
            .set_text("No hay una organización disponible para deshacer");
        return;
    }
    let (sender, receiver) = std::sync::mpsc::channel();
    browser.status.set_text("Deshaciendo organización…");
    std::thread::spawn(move || {
        let _ = sender.send(crate::organizer::undo::undo(&path));
    });

    let browser = browser.clone();
    glib::timeout_add_local(Duration::from_millis(40), move || {
        match receiver.try_recv() {
            Ok(Ok(result)) => {
                refresh(&browser);
                if browser.split_visible.get() {
                    refresh_secondary(&browser);
                }
                browser.status.set_text(&format!(
                    "Deshacer: {} restaurados, {} omitidos",
                    result.restored, result.skipped
                ));
                if !result.errors.is_empty() {
                    show_error(&browser.window, &result.errors.join("\n"));
                }
                glib::ControlFlow::Break
            }
            Ok(Err(error)) => {
                browser
                    .status
                    .set_text("No se pudo deshacer la organización");
                show_error(&browser.window, &error.to_string());
                glib::ControlFlow::Break
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => glib::ControlFlow::Break,
        }
    });
}

fn show_error(parent: &adw::ApplicationWindow, message: &str) {
    let dialog = gtk::AlertDialog::builder()
        .message("Fecs Explorer")
        .detail(message)
        .build();
    dialog.show(Some(parent));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reordering_tabs_preserves_the_active_tab_and_state() {
        let mut tabs = vec![
            ("home", vec!["back-home"]),
            ("documents", vec!["back-documents"]),
            ("pictures", vec!["back-pictures"]),
        ];

        let active = reorder_items(&mut tabs, 1, 0, 2).unwrap();

        assert_eq!(tabs[0], ("documents", vec!["back-documents"]));
        assert_eq!(tabs[1], ("pictures", vec!["back-pictures"]));
        assert_eq!(tabs[2], ("home", vec!["back-home"]));
        assert_eq!(active, 0);
    }

    #[test]
    fn reordering_the_active_tab_keeps_it_active_at_its_new_index() {
        let mut tabs = vec!["home", "documents", "pictures"];

        let active = reorder_items(&mut tabs, 2, 2, 0).unwrap();

        assert_eq!(tabs, ["pictures", "home", "documents"]);
        assert_eq!(active, 0);
    }

    #[test]
    fn drag_payload_round_trips_multiple_paths_with_spaces() {
        let paths = vec![
            Location::from_path("/tmp/first file.txt"),
            Location::from_path("/tmp/folder/photo.png"),
        ];

        let decoded = decode_drag_payload(&encode_drag_payload(&paths)).unwrap();

        assert_eq!(decoded, paths);
    }

    #[test]
    fn drag_payload_preserves_remote_uris_and_rejects_unrecognized_data() {
        assert!(decode_drag_payload("text/plain\nhello").is_none());
        assert_eq!(
            decode_drag_payload("files\nsmb://server/share/file")
                .unwrap()
                .first(),
            Some(&Location::Uri("smb://server/share/file".to_string()))
        );
    }
}
