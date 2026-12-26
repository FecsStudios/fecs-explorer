use serde::Deserialize;
use std::time::Duration;

pub const GITHUB_RELEASES_API: &str = "https://api.github.com/repos/FecsStudios/fecs-explorer/releases/latest";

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

pub struct UpdateInfo {
    pub version: String,
    pub notes: String,
    pub download_url: String,
}

pub fn check_for_update() -> Option<UpdateInfo> {
    let resp: ReleaseResponse = match ureq::get(GITHUB_RELEASES_API)
        .set("User-Agent", "Fecs-Explorer")
        .timeout(Duration::from_secs(6))
        .call()
        .ok()?
        .into_json()
        .ok()
    {
        Some(r) => r,
        None => return None,
    };

    let download_url = resp.assets.into_iter().find(|a| a.name == "fecs-explorer")?.browser_download_url;

    let remote_tag = resp.tag_name.trim_start_matches('v');
    let remote_version = match semver::Version::parse(remote_tag) {
        Ok(v) => v,
        Err(_) => return None,
    };
    let local_version = semver::Version::parse(env!("CARGO_PKG_VERSION")).ok()?;

    if remote_version > local_version {
        Some(UpdateInfo {
            version: resp.tag_name,
            notes: resp.body,
            download_url,
        })
    } else {
        None
    }
}

pub fn download_and_apply_update(download_url: &str) -> Result<(), String> {
    let current_exe = std::env::current_exe().map_err(|e| format!("No se pudo obtener la ruta del ejecutable: {}", e))?;
    let tmp_path = current_exe.with_extension("tmp");

    // Descargar binario
    let response = ureq::get(download_url)
        .timeout(Duration::from_secs(30))
        .call()
        .map_err(|e| format!("Error al descargar la actualización: {}", e))?;

    let mut file = std::fs::File::create(&tmp_path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp_path);
        format!("No se pudo crear el archivo temporal: {}", e)
    })?;

    std::io::copy(&mut response.into_reader(), &mut file).map_err(|e| {
        let _ = std::fs::remove_file(&tmp_path);
        format!("Error al escribir el archivo temporal: {}", e)
    })?;
    drop(file);

    // Aplicar permisos de ejecución
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&tmp_path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp_path);
            format!("No se pudo leer metadatos del temporal: {}", e)
        })?.permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&tmp_path, perms).map_err(|e| {
            let _ = std::fs::remove_file(&tmp_path);
            format!("No se pudo asignar permisos de ejecución: {}", e)
        })?;
    }

    // Reemplazo atómico
    match std::fs::rename(&tmp_path, &current_exe) {
        Ok(()) => {}
        Err(e) => {
            let _ = std::fs::remove_file(&tmp_path);
            if e.kind() == std::io::ErrorKind::PermissionDenied {
                return Err("No se tiene permiso de escritura en la ubicación del ejecutable (ej. /usr/bin). Actualice manualmente descargando el binario desde GitHub Releases.".to_string());
            }
            return Err(format!("No se pudo reemplazar el ejecutable: {}", e));
        }
    }

    // Relanzar la app
    let _ = std::process::Command::new(&current_exe).spawn();

    Ok(())
}