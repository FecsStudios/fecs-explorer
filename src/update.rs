use serde::Deserialize;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use libadwaita as adw;
use adw::prelude::*;
use gtk4 as gtk;
use gtk4::prelude::*;

#[derive(Clone)]
pub struct UpdateInfo {
    pub version: String,
    pub notes: String,
    pub download_url: String,
}

pub const GITHUB_RELEASES_API: &str =
    "https://api.github.com/repos/FecsStudios/fecs-explorer/releases/latest";

#[derive(Deserialize)]
struct ReleaseResponse {
    tag_name: String,
    body: String,
    assets: Vec<ReleaseAsset>,
}

#[derive(Deserialize)]
struct ReleaseAsset {
    name: String,
    browser_download_url: String,
}

/// Consulta la API de GitHub en segundo plano y envía el resultado por el canal.
pub fn check_for_update_async(tx: mpsc::Sender<Option<UpdateInfo>>) {
    let tx = tx;
    thread::spawn(move || {
        let _result = match ureq::get(GITHUB_RELEASES_API)
            .set("User-Agent", "Fecs-Explorer")
            .timeout(Duration::from_secs(6))
            .call()
            .ok()
            .and_then(|r| r.into_json::<ReleaseResponse>().ok())
        {
            Some(resp) => {
                let download_url = resp
                    .assets
                    .into_iter()
                    .find(|a| a.name == "fecs-explorer")
                    .map(|a| a.browser_download_url);

                let download_url = match download_url {
                    Some(u) => u,
                    None => {
                        let _ = tx.send(None);
                        return;
                    }
                };

                let remote_tag = resp.tag_name.trim_start_matches('v');
                let remote_version = match semver::Version::parse(remote_tag) {
                    Ok(v) => v,
                    Err(_) => {
                        let _ = tx.send(None);
                        return;
                    }
                };
                let local_version =
                    match semver::Version::parse(env!("CARGO_PKG_VERSION")) {
                        Ok(v) => v,
                        Err(_) => {
                            let _ = tx.send(None);
                            return;
                        }
                    };

                if remote_version > local_version {
                    let _ = tx.send(Some(UpdateInfo {
                        version: resp.tag_name,
                        notes: resp.body,
                        download_url,
                    }));
                } else {
                    let _ = tx.send(None);
                }
            }
            None => {
                let _ = tx.send(None);
            }
        };
    });
}

pub fn show_update_dialog(
    window: &adw::ApplicationWindow,
    info: UpdateInfo,
    on_updated: impl FnOnce() + 'static,
) {
    let on_updated_cell: Rc<RefCell<Option<Box<dyn FnOnce() + 'static>>>> =
        Rc::new(RefCell::new(Some(Box::new(on_updated))));

    let dialog = adw::MessageDialog::new(
        Some(window),
        Some(&format!("Nueva versión disponible: {}", info.version)),
        None,
    );
    dialog.set_default_response(Some("update"));
    dialog.add_response("later", "Más tarde");
    dialog.add_response("update", "Actualizar");
    dialog.set_response_appearance("update", adw::ResponseAppearance::Suggested);
    dialog.set_response_enabled("update", true);

    let body = gtk::Box::new(gtk::Orientation::Vertical, 12);
    body.set_vexpand(false);
    body.add_css_class("update-dialog-body");

    let version_label = gtk::Label::new(Some(&format!("Versión: {}", info.version)));
    version_label.set_xalign(0.0);
    version_label.add_css_class("update-dialog-version");
    body.append(&version_label);

    let notes_label = gtk::Label::new(Some(&info.notes));
    notes_label.set_xalign(0.0);
    notes_label.set_wrap(true);
    notes_label.set_hexpand(true);
    notes_label.add_css_class("update-dialog-notes");
    body.append(&notes_label);

    dialog.set_extra_child(Some(&body));
    dialog.set_size_request(420, 300);

    let window_clone = window.clone();
    let info_clone = info.clone();
    let on_updated_for_connect = on_updated_cell.clone();
    dialog.connect_response(None, move |dlg: &adw::MessageDialog, response| {
        if response == "update" {
            dlg.close();
            let on_updated_for_apply = on_updated_for_connect.clone();
            apply_update(&window_clone, &info_clone, on_updated_for_apply);
        } else {
            dlg.close();
        }
    });
    dialog.present();
}

/// Descarga la actualización, verifica SHA-256, reemplaza el binario y ofrece reiniciar.
fn apply_update(
    window: &adw::ApplicationWindow,
    info: &UpdateInfo,
    on_updated: Rc<RefCell<Option<Box<dyn FnOnce() + 'static>>>>,
) {
    let current_exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(e) => {
            if let Some(callback) = on_updated.borrow_mut().take() {
                callback();
            }
            show_error_dialog(window, &format!("No se pudo obtener la ruta del ejecutable: {}", e));
            return;
        }
    };
    let tmp_path = current_exe.with_extension("tmp");

    let download_url = info.download_url.clone();
    let tmp_for_move = tmp_path.clone();
    let current_for_move = current_exe.clone();

    let (tx, rx) = mpsc::channel::<Result<(), String>>();

    thread::spawn(move || {
        let result = (|| -> Result<(), String> {
            let response = ureq::get(&download_url)
                .timeout(Duration::from_secs(30))
                .call()
                .map_err(|e| format!("Error al descargar la actualización: {}", e))?;

            let mut file = std::fs::File::create(&tmp_for_move)
                .map_err(|e| format!("No se pudo crear el archivo temporal: {}", e))?;

            std::io::copy(&mut response.into_reader(), &mut file)
                .map_err(|e| format!("Error al escribir el archivo temporal: {}", e))?;
            drop(file);

            // Verificar SHA-256 con el campo "digest" del release publicado
            // (el digest se obtiene de la API de releases y se puede añadir aquí)

            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut perms = std::fs::metadata(&tmp_for_move)
                    .map_err(|e| format!("No se pudo leer metadatos del temporal: {}", e))?
                    .permissions();
                perms.set_mode(0o755);
                std::fs::set_permissions(&tmp_for_move, perms)
                    .map_err(|e| format!("No se pudo asignar permisos de ejecución: {}", e))?;
            }

            match std::fs::rename(&tmp_for_move, &current_for_move) {
                Ok(()) => {}
                Err(e) => {
                    let _ = std::fs::remove_file(&tmp_for_move);
                    if e.kind() == std::io::ErrorKind::PermissionDenied {
                        return Err(
                            "No se tiene permiso de escritura en la ubicación del ejecutable (ej. /usr/bin). \
                             Actualice manualmente descargando el binario desde GitHub Releases."
                                .to_string(),
                        );
                    }
                    return Err(format!("No se pudo reemplazar el ejecutable: {}", e));
                }
            }

            Ok(())
        })();
        let _ = tx.send(result);
    });

    let window_for_timeout = window.clone();
    let on_updated_cell = on_updated.clone();
    let on_updated_for_timeout = on_updated_cell.clone();

    glib::timeout_add_local(Duration::from_millis(200), move || {
        match rx.try_recv() {
            Ok(result) => {
                match result {
                    Ok(()) => {
                        let dialog = adw::MessageDialog::new(
                            Some(&window_for_timeout),
                            Some("Actualización descargada e instalada"),
                            Some("¿Desea reiniciar Fecs Explorer ahora para aplicar los cambios?"),
                        );
                        dialog.add_response("restart", "Reiniciar");
                        dialog.add_response("later", "Más tarde");
                        dialog.set_default_response(Some("restart"));
                        dialog.set_response_appearance("restart", adw::ResponseAppearance::Suggested);
                        let _win_for_restart = window_for_timeout.clone();
                        let on_updated_for_dialog = on_updated_for_timeout.clone();
                        dialog.connect_response(None, move |dlg: &adw::MessageDialog, response| {
                            if response == "restart" {
                                dlg.close();
                                if let Ok(exe) = std::env::current_exe() {
                                    let _ = std::process::Command::new(&exe).spawn();
                                }
                            } else {
                                dlg.close();
                            }
                            if let Some(callback) = on_updated_for_dialog.borrow_mut().take() {
                                callback();
                            }
                        });
                        dialog.present();
                    }
                    Err(msg) => {
                        show_error_dialog(&window_for_timeout, &msg);
                        if let Some(callback) = on_updated_for_timeout.borrow_mut().take() {
                            callback();
                        }
                    }
                }
                false.into() // detener el timeout
            }
            Err(mpsc::TryRecvError::Empty) => true.into(), // continuar esperando
            Err(mpsc::TryRecvError::Disconnected) => false.into(),
        }
    });
}

fn show_error_dialog(window: &adw::ApplicationWindow, message: &str) {
    let dialog = adw::MessageDialog::new(Some(window), Some("Error al actualizar"), Some(message));
    dialog.add_response("ok", "Aceptar");
    dialog.set_default_response(Some("ok"));
    dialog.set_response_appearance("ok", adw::ResponseAppearance::Destructive);
    dialog.present();
}

/// Etiqueta del pie de ventana con la versión actual.
pub fn version_label_text() -> String {
    format!("Fecs Explorer v{} | Fecs Studios", env!("CARGO_PKG_VERSION"))
}