use super::rules::{Rule, RuleSet};
use gtk4 as gtk;
use gtk4::prelude::*;
use libadwaita as adw;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

struct RuleForm {
    name: gtk::Entry,
    keywords: gtk::Entry,
    extensions: gtk::Entry,
    destination: gtk::Entry,
    exclusions: gtk::Entry,
    enabled: gtk::CheckButton,
    priority: gtk::SpinButton,
    delete: gtk::CheckButton,
}

pub fn show(parent: &adw::ApplicationWindow, source: &Path) {
    let path = rules_path();
    let rules = if path.is_file() {
        match RuleSet::load(&path) {
            Ok(rules) => rules,
            Err(error) => {
                let alert = gtk::AlertDialog::builder()
                    .message("No se pudieron cargar las reglas")
                    .detail(&error.to_string())
                    .build();
                alert.show(Some(parent));
                return;
            }
        }
    } else {
        super::ui::default_rules(source)
    };

    let dialog = gtk::Dialog::builder()
        .title("Reglas de Fecs Smart Organizer")
        .transient_for(parent)
        .modal(true)
        .default_width(850)
        .default_height(650)
        .build();
    let content = dialog.content_area();
    content.set_spacing(8);
    content.set_margin_start(12);
    content.set_margin_end(12);
    content.set_margin_top(12);
    content.set_margin_bottom(12);

    let description = gtk::Label::new(Some(
        "Una regla coincide cuando la extensión y las palabras clave configuradas coinciden. Deja un campo vacío para no limitarlo.",
    ));
    description.set_wrap(true);
    description.set_xalign(0.0);
    content.append(&description);

    let scroller = gtk::ScrolledWindow::builder().vexpand(true).build();
    let rows = gtk::Box::new(gtk::Orientation::Vertical, 8);
    scroller.set_child(Some(&rows));
    content.append(&scroller);

    let forms = Rc::new(RefCell::new(Vec::new()));
    for rule in rules.rules {
        add_rule_form(&rows, &forms, rule);
    }

    let add = gtk::Button::with_label("Añadir regla");
    let forms_for_add = forms.clone();
    let rows_for_add = rows.clone();
    let default_destination = source.to_path_buf();
    add.connect_clicked(move |_| {
        add_rule_form(
            &rows_for_add,
            &forms_for_add,
            Rule {
                name: "Nueva regla".into(),
                keywords: Vec::new(),
                extensions: Vec::new(),
                destination: default_destination.clone(),
                exclusions: Vec::new(),
                enabled: true,
                priority: 100,
            },
        );
    });
    content.append(&add);

    dialog.add_button("_Cerrar", gtk::ResponseType::Cancel);
    dialog.add_button("_Guardar reglas", gtk::ResponseType::Ok);
    let forms_for_save = forms.clone();
    let parent = parent.clone();
    dialog.connect_response(move |dialog, response| {
        if response == gtk::ResponseType::Ok {
            let rules = RuleSet {
                rules: forms_for_save
                    .borrow()
                    .iter()
                    .filter(|form| !form.delete.is_active())
                    .map(RuleForm::to_rule)
                    .collect(),
            };
            if let Err(error) = rules.save(&path) {
                let alert = gtk::AlertDialog::builder()
                    .message("No se pudieron guardar las reglas")
                    .detail(&error.to_string())
                    .build();
                alert.show(Some(&parent));
            } else {
                dialog.close();
            }
        } else {
            dialog.close();
        }
    });
    dialog.present();
}

impl RuleForm {
    fn to_rule(&self) -> Rule {
        Rule {
            name: self.name.text().trim().to_string(),
            keywords: split_values(&self.keywords.text()),
            extensions: split_values(&self.extensions.text())
                .into_iter()
                .map(|extension| extension.trim_start_matches('.').to_lowercase())
                .collect(),
            destination: PathBuf::from(self.destination.text().trim()),
            exclusions: split_values(&self.exclusions.text()),
            enabled: self.enabled.is_active(),
            priority: self.priority.value_as_int(),
        }
    }
}

fn add_rule_form(rows: &gtk::Box, forms: &Rc<RefCell<Vec<RuleForm>>>, rule: Rule) {
    let frame = gtk::Frame::new(Some(&rule.name));
    let grid = gtk::Grid::builder()
        .column_spacing(8)
        .row_spacing(6)
        .margin_start(8)
        .margin_end(8)
        .margin_top(8)
        .margin_bottom(8)
        .build();
    frame.set_child(Some(&grid));

    let name = text_field(&rule.name);
    let keywords = text_field(&rule.keywords.join(", "));
    let extensions = text_field(&rule.extensions.join(", "));
    let destination = text_field(&rule.destination.to_string_lossy());
    let exclusions = text_field(&rule.exclusions.join(", "));
    let enabled = gtk::CheckButton::with_label("Activa");
    enabled.set_active(rule.enabled);
    let priority = gtk::SpinButton::with_range(-1000.0, 1000.0, 1.0);
    priority.set_value(rule.priority as f64);
    let delete = gtk::CheckButton::with_label("Eliminar al guardar");

    let fields = [
        ("Nombre", &name),
        ("Palabras clave (separadas por coma)", &keywords),
        ("Extensiones (separadas por coma)", &extensions),
        ("Carpeta destino", &destination),
        ("Exclusiones (separadas por coma)", &exclusions),
    ];
    for (index, (label, entry)) in fields.iter().enumerate() {
        grid.attach(&gtk::Label::new(Some(label)), 0, index as i32, 1, 1);
        grid.attach(*entry, 1, index as i32, 2, 1);
    }
    grid.attach(&gtk::Label::new(Some("Prioridad")), 0, 5, 1, 1);
    grid.attach(&priority, 1, 5, 1, 1);
    grid.attach(&enabled, 2, 5, 1, 1);
    grid.attach(&delete, 1, 6, 2, 1);
    rows.append(&frame);

    forms.borrow_mut().push(RuleForm {
        name,
        keywords,
        extensions,
        destination,
        exclusions,
        enabled,
        priority,
        delete,
    });
}

fn text_field(value: &str) -> gtk::Entry {
    gtk::Entry::builder().hexpand(true).text(value).build()
}

fn split_values(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

fn rules_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("fecs-explorer")
        .join("organizer-rules.json")
}
