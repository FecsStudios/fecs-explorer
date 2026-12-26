<p align="center">
  <img src="assets/fecs-explorer.png" alt="Fecs Explorer" width="128" />
</p>
<h1 align="center">Fecs Explorer</h1>

Gestor de archivos nativo para Linux, desarrollado por Fecs Studios con Rust, GTK4 y Libadwaita.

## Instalación rápida (un solo comando)

```bash
curl -fsSL https://raw.githubusercontent.com/FecsStudios/fecs-explorer/master/install.sh | bash
```

Esto instala el binario en `$HOME/.local/bin/fecs-explorer` y crea el lanzador de escritorio, sin necesidad de `sudo`.

## Compatibilidad

El binario oficial funciona en CachyOS/Arch, Fedora, Ubuntu 24.04+ y Linux Mint 22+ (incluido XFCE). Si usas XFCE y falta la librería, instálala con:

```bash
sudo apt install libadwaita-1-0
```

## Actualizaciones automáticas

La aplicación comprueba automáticamente si hay una nueva versión disponible en GitHub Releases y muestra un banner discreto con la opción de actualizar y reiniciar, todo sin necesidad de `sudo`.

## Estado actual

Incluye navegación por pestañas, barra lateral, búsqueda recursiva, selección múltiple, creación de carpetas, apertura con la aplicación predeterminada, copiar, cortar, pegar, renombrar y eliminación permanente con confirmación.

Las pestañas se pueden reordenar arrastrándolas. El botón **Panel doble** abre una segunda ubicación con historial Atrás/Adelante, búsqueda recursiva, orden y vista propios; la ubicación se restaura al iniciar. Los elementos se pueden copiar o mover entre paneles desde su menú o arrastrándolos a una carpeta. También se aceptan varios archivos desde otras aplicaciones; mantén **Ctrl** al soltarlos para copiar en lugar de mover.

Incluye vistas de lista, iconos, detalles y galería; ordenación por nombre, tamaño, fecha y tipo; iconos por tipo de archivo y miniaturas con caché local; papelera mediante GIO; ejecución y reglas persistentes de Fecs Smart Organizer; historial y deshacer seguro de movimientos.

Las miniaturas de PDF y vídeo usan `pdftoppm` (paquete `poppler`) y `ffmpegthumbnailer` cuando están instalados. Sin esas herramientas, los archivos siguen abriéndose con la aplicación predeterminada.

Las ubicaciones se manejan con GIO: los montajes GVfs aparecen en la barra lateral y se pueden navegar por URI, incluyendo operaciones básicas, búsqueda, historial, pestañas y transferencias. Los protocolos disponibles dependen de los backends GVfs instalados/configurados (por ejemplo, SMB, SFTP, WebDAV o MTP); Fecs Explorer no instala ni configura esos backends.

La aplicación puede registrarse como manejador de carpetas; al abrir una carpeta desde el escritorio, la ubicación se envía al explorador. Desde **Configuración → Tema** puedes elegir **Automático**, **Claro** u **Oscuro**; Automático sigue el tema del sistema. La interfaz Fluent se inspira en el Explorador de Windows 11 y adapta los colores, los iconos de carpetas y los controles al tema elegido.


## Compilar

```bash
cargo build
cargo test
cargo run
```

Para construir el paquete Arch desde un checkout local:

```bash
cd packaging/arch
makepkg -si
```

El PKGBUILD empaqueta el checkout actual; falta definir una URL de publicación antes de distribuirlo como paquete fuente remoto.

Dependencias de desarrollo en Arch Linux:

```bash
sudo pacman -S --needed rust gtk4 libadwaita
```

Para miniaturas opcionales de PDF y vídeo:

```bash
sudo pacman -S --needed poppler ffmpegthumbnailer
```
