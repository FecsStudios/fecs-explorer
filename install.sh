#!/usr/bin/env bash
set -euo pipefail

BIN_NAME="fecs-explorer"
INSTALL_DIR="$HOME/.local/bin"
DESKTOP_DIR="$HOME/.local/share/applications"
DOWNLOAD_URL="https://github.com/FecsStudios/fecs-explorer/releases/latest/download/fecs-explorer"

echo "=== Instalador de Fecs Explorer ==="

# Crear directorios si no existen
mkdir -p "$INSTALL_DIR"
mkdir -p "$DESKTOP_DIR"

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

# Crear lanzador de escritorio (.desktop)
cat > "$DESKTOP_DIR/fecs-explorer.desktop" <<EOF
[Desktop Entry]
Name=Fecs Explorer
Comment=Native GTK4 file manager for Linux
Exec=$INSTALL_DIR/$BIN_NAME
Icon=org.gnome.Nautilus
Terminal=false
Type=Application
Categories=System;FileManager;
EOF

echo "Lanzador creado en $DESKTOP_DIR/fecs-explorer.desktop"
echo ""
echo "¡Instalación completa! Puede ejecutar Fecs Explorer desde el menú de aplicaciones o con:"
echo "  $INSTALL_DIR/$BIN_NAME"