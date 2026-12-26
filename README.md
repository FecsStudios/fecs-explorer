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

## Novedades en v1.0.1

- **Actualizador mejorado**: nuevo módulo de actualización con diálogo estilo Vidrio que muestra la versión disponible y las novedades, con botones "Actualizar" y "Más tarde". Opción "Buscar actualizaciones" en el menú Opciones. Descarga a archivo temporal, verificación, reemplazo atómico del binario y oferta de reinicio, todo sin necesidad de `sudo`.
- **Pie de ventana dinámico**: la versión mostrada en el pie de la ventana se lee ahora de `CARGO_PKG_VERSION` en lugar de estar hardcodeada.
- **Vistas mejoradas**:
  - **Lista**: filas compactas con solo icono y nombre, sin encabezados.
  - **Detalles**: filas con Nombre, Tipo, Tamaño y Fecha de modificación, columnas alineadas, encabezados visibles solo en este modo.
  - **Íconos**: rejilla de tarjetas (~140×145 px) con icono de 80 px centrado y nombre centrado debajo (máximo 2 líneas con "…").
  - **Galería**: tarjetas más grandes (~200×190 px) con miniatura de imágenes y PDF, nombre centrado debajo.
- **Menú "Ver"**: marca la vista activa y la aplicación la recuerda al reiniciar.
- **Ctrl+A**: selecciona todo en ambos paneles (ListBox y vistas de rejilla).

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
