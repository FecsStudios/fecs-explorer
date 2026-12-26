use super::preview::{PlanStatus, build};
use super::rules::{Rule, RuleSet};
use gtk4 as gtk;
use gtk4::prelude::*;
use libadwaita as adw;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub fn show(parent: &adw::ApplicationWindow, source: &Path) -> gtk::Dialog {
    let dialog = gtk::Dialog::with_buttons(
        Some("Fecs Smart Organizer"),
        Some(parent),
        gtk::DialogFlags::MODAL,
        &[
            ("_Cerrar", gtk::ResponseType::Close),
            ("Organizar", gtk::ResponseType::Ok),
        ],
    );
    dialog.set_default_size(760, 500);

    let content = dialog.content_area();
    content.set_spacing(8);
    content.set_margin_start(12);
    content.set_margin_end(12);
    content.set_margin_top(12);
    content.set_margin_bottom(12);

    let title = gtk::Label::new(Some(&format!("Vista previa de {}", source.display())));
    title.set_xalign(0.0);
    title.add_css_class("heading");
    content.append(&title);

    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    let scroller = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .child(&list)
        .build();
    content.append(&scroller);

    let rules_path = dirs::config_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("fecs-explorer")
        .join("organizer-rules.json");
    let rules = if rules_path.is_file() {
        match RuleSet::load(&rules_path) {
            Ok(rules) => rules,
            Err(error) => {
                let alert = gtk::AlertDialog::builder()
                    .message("No se pudieron cargar las reglas")
                    .detail(&error.to_string())
                    .build();
                alert.show(Some(parent));
                return dialog;
            }
        }
    } else {
        default_rules(source)
    };
    let plan = match build(source, &rules) {
        Ok(plan) => plan,
        Err(error) => {
            let alert = gtk::AlertDialog::builder()
                .message("No se pudo analizar esta carpeta")
                .detail(&error.to_string())
                .build();
            alert.show(Some(parent));
            return dialog;
        }
    };
    let ready = plan
        .iter()
        .filter(|item| matches!(item.status, PlanStatus::Ready))
        .count();
    let conflicts = plan
        .iter()
        .filter(|item| matches!(item.status, PlanStatus::Conflict))
        .count();
    let unmatched = plan
        .iter()
        .filter(|item| matches!(item.status, PlanStatus::NoMatch))
        .count();

    for item in &plan {
        let row = gtk::ListBoxRow::new();
        let h = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        h.set_margin_top(5);
        h.set_margin_bottom(5);
        let name = item
            .source
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        h.append(&gtk::Label::new(Some(&name)));
        let state = match item.status {
            PlanStatus::Ready => "Listo",
            PlanStatus::Conflict => "Conflicto",
            PlanStatus::NoMatch => "Sin coincidencia",
        };
        h.append(&gtk::Label::new(Some(state)));
        if let Some(destination) = &item.destination {
            h.append(&gtk::Label::new(Some(&destination.display().to_string())));
        }
        if let Some(rule) = &item.rule_name {
            h.append(&gtk::Label::new(Some(rule)));
        }
        row.set_child(Some(&h));
        list.append(&row);
    }

    let summary = gtk::Label::new(Some(&format!(
        "Listos: {ready}  |  Conflictos: {conflicts}  |  Sin coincidencia: {unmatched}"
    )));
    summary.set_xalign(0.0);
    content.append(&summary);

    let plan_for_execute = plan;
    let parent_for_dialog = parent.clone();
    dialog.connect_response(move |dialog, response| {
        if response == gtk::ResponseType::Ok {
            let (sender, receiver) = std::sync::mpsc::channel();
            let plan = plan_for_execute.clone();
            std::thread::spawn(move || {
                let _ = sender.send(super::executor::execute(&plan));
            });
            let parent = parent_for_dialog.clone();
            glib::timeout_add_local(Duration::from_millis(40), move || {
                match receiver.try_recv() {
                    Ok(Ok(result)) => {
                        let message = format!(
                            "Movidos: {} | Omitidos: {} | Errores: {}",
                            result.moved,
                            result.skipped,
                            result.errors.len()
                        );
                        let alert = gtk::AlertDialog::builder()
                            .message("Organización completada")
                            .detail(&message)
                            .build();
                        alert.show(Some(&parent));
                        if !result.records.is_empty() {
                            let config = dirs::config_dir()
                                .unwrap_or_else(|| std::path::PathBuf::from("."))
                                .join("fecs-explorer");
                            if let Err(error) = super::history::save_batch(&config, &result.records)
                            {
                                let alert = gtk::AlertDialog::builder()
                                    .message("No se guardó el historial de organización")
                                    .detail(&error.to_string())
                                    .build();
                                alert.show(Some(&parent));
                            }
                        }
                        glib::ControlFlow::Break
                    }
                    Ok(Err(error)) => {
                        let alert = gtk::AlertDialog::builder()
                            .message("No se pudo completar la organización")
                            .detail(&error.to_string())
                            .build();
                        alert.show(Some(&parent));
                        glib::ControlFlow::Break
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => glib::ControlFlow::Break,
                }
            });
        }
        dialog.close();
    });
    dialog.present();
    dialog
}

fn category_destination(source: &Path, category: &str) -> PathBuf {
    let source_name = source
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    if source_name.eq_ignore_ascii_case(category) {
        // La carpeta ya es la categoría: usar el padre evita crear `Vídeos/Vídeos`.
        source.parent().unwrap_or(source).join(category)
    } else {
        source.join(category)
    }
}

pub fn default_rules(source: &Path) -> RuleSet {
    RuleSet {
        rules: vec![
            Rule {
                name: "Imágenes".into(),
                keywords: vec![],
                extensions: vec![
                    "png".into(),
                    "jpg".into(),
                    "jpeg".into(),
                    "gif".into(),
                    "bmp".into(),
                    "tif".into(),
                    "tiff".into(),
                    "webp".into(),
                    "avif".into(),
                    "svg".into(),
                    "ico".into(),
                ],
                destination: category_destination(source, "Imágenes"),
                exclusions: vec![],
                enabled: true,
                priority: 500,
            },
            Rule {
                name: "Documentos".into(),
                keywords: vec![],
                extensions: vec![
                    "pdf".into(),
                    "doc".into(),
                    "docx".into(),
                    "odt".into(),
                    "rtf".into(),
                    "txt".into(),
                    "md".into(),
                    "csv".into(),
                ],
                destination: category_destination(source, "Documentos"),
                exclusions: vec![],
                enabled: true,
                priority: 500,
            },
            Rule {
                name: "Hojas de cálculo".into(),
                keywords: vec![],
                extensions: vec!["xls".into(), "xlsx".into(), "ods".into(), "tsv".into()],
                destination: category_destination(source, "Hojas de cálculo"),
                exclusions: vec![],
                enabled: true,
                priority: 600,
            },
            Rule {
                name: "Presentaciones".into(),
                keywords: vec![],
                extensions: vec!["ppt".into(), "pptx".into(), "odp".into()],
                destination: category_destination(source, "Presentaciones"),
                exclusions: vec![],
                enabled: true,
                priority: 600,
            },
            Rule {
                name: "Vídeos".into(),
                keywords: vec![],
                extensions: vec![
                    "mp4".into(),
                    "mkv".into(),
                    "mov".into(),
                    "avi".into(),
                    "webm".into(),
                    "wmv".into(),
                    "flv".into(),
                    "m4v".into(),
                ],
                destination: category_destination(source, "Vídeos"),
                exclusions: vec![],
                enabled: true,
                priority: 500,
            },
            Rule {
                name: "Audio".into(),
                keywords: vec![],
                extensions: vec![
                    "mp3".into(),
                    "wav".into(),
                    "flac".into(),
                    "ogg".into(),
                    "aac".into(),
                    "m4a".into(),
                    "opus".into(),
                ],
                destination: category_destination(source, "Audio"),
                exclusions: vec![],
                enabled: true,
                priority: 500,
            },
            Rule {
                name: "Archivos comprimidos".into(),
                keywords: vec![],
                extensions: vec![
                    "zip".into(),
                    "rar".into(),
                    "7z".into(),
                    "tar".into(),
                    "gz".into(),
                    "bz2".into(),
                    "xz".into(),
                ],
                destination: category_destination(source, "Archivos comprimidos"),
                exclusions: vec![],
                enabled: true,
                priority: 500,
            },
            Rule {
                name: "Código".into(),
                keywords: vec![],
                extensions: vec![
                    "rs".into(),
                    "py".into(),
                    "js".into(),
                    "ts".into(),
                    "tsx".into(),
                    "jsx".into(),
                    "html".into(),
                    "css".into(),
                    "json".into(),
                    "toml".into(),
                    "yaml".into(),
                    "yml".into(),
                    "c".into(),
                    "cpp".into(),
                    "h".into(),
                    "java".into(),
                    "go".into(),
                ],
                destination: category_destination(source, "Código"),
                exclusions: vec![],
                enabled: true,
                priority: 500,
            },
            Rule {
                name: "Diseño de interfaz".into(),
                keywords: vec!["interfaz".into(), "diseño".into(), "ui".into()],
                extensions: vec!["png".into(), "jpg".into(), "svg".into(), "fig".into()],
                destination: category_destination(source, "Diseño de interfaz"),
                exclusions: vec![],
                enabled: true,
                priority: 100,
            },
            Rule {
                name: "Modelos 3D".into(),
                keywords: vec!["personaje".into(), "modelo3d".into(), "escenario".into()],
                extensions: vec!["blend".into(), "obj".into(), "fbx".into()],
                destination: category_destination(source, "Modelos 3D"),
                exclusions: vec![],
                enabled: true,
                priority: 100,
            },
            Rule {
                name: "Texturas".into(),
                keywords: vec!["textura".into(), "material".into()],
                extensions: vec!["png".into(), "jpg".into(), "exr".into()],
                destination: category_destination(source, "Texturas"),
                exclusions: vec![],
                enabled: true,
                priority: 100,
            },
        ],
    }
}
