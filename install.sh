#!/usr/bin/env bash
set -euo pipefail

BIN_NAME="fecs-explorer"
INSTALL_DIR="$HOME/.local/bin"
DESKTOP_DIR="$HOME/.local/share/applications"
ICON_DIR="$HOME/.local/share/icons/hicolor/256x256/apps"
ICON_URL="https://raw.githubusercontent.com/FecsStudios/fecs-explorer/master/assets/fecs-explorer.png"
ICON_FILE="$ICON_DIR/fecs-explorer.png"
DOWNLOAD_URL="https://github.com/FecsStudios/fecs-explorer/releases/latest/download/fecs-explorer"

echo "=== Instalador de Fecs Explorer ==="

# Crear directorios si no existen
mkdir -p "$INSTALL_DIR"
mkdir -p "$DESKTOP_DIR"
mkdir -p "$ICON_DIR"

# Descargar el binario
echo "Descargando $BIN_NAME desde $DOWNLOAD_URL ..."
if command -v curl >/dev/null 2>&1; then
    curl -L --fail --silent --show-error --output "$INSTALL_DIR/$BIN_NAME" "$DOWNLOAD_URL"
elif command -v wget >/dev/null 2>&1; then
    wget -q -O "$INSTALL_DIR/$BIN_NAME" "$DOWNLOAD_URL"
else
    echo "Error: se requiere curl o wget para descargar el binario."
    exit 1
fi

# Asignar permisos de ejecución
chmod +x "$INSTALL_DIR/$BIN_NAME"
echo "Binario instalado en $INSTALL_DIR/$BIN_NAME"

# Descargar el icono oficial
echo "Descargando el icono desde $ICON_URL ..."
if command -v curl >/dev/null 2>&1; then
    curl -fsSL "$ICON_URL" -o "$ICON_FILE"
elif command -v wget >/dev/null 2>&1; then
    wget -q -O "$ICON_FILE" "$ICON_URL"
else
    echo "Advertencia: se requiere curl o wget para descargar el icono."
fi

# Crear lanzador de escritorio (.desktop) con el icono correcto
cat > "$DESKTOP_DIR/fecs-explorer.desktop" <<EOF
[Desktop Entry]
Name=Fecs Explorer
Comment=Native GTK4 file manager for Linux
Exec=$INSTALL_DIR/$BIN_NAME
Icon=fecs-explorer
Terminal=false
Type=Application
Categories=System;FileManager;
StartupWMClass=fecs-explorer
EOF

echo "Lanzador creado en $DESKTOP_DIR/fecs-explorer.desktop"

# Actualizar bases de datos de escritorio e iconos
update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true
gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" 2>/dev/null || true
kbuildsycoca6 --noincremental 2>/dev/null || true

echo ""
echo "¡Instalación completa! Puede ejecutar Fecs Explorer desde el menú de aplicaciones o con:"
echo "  $INSTALL_DIR/$BIN_NAME"