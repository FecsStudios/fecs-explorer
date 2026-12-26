# Limitaciones conocidas

- Las ubicaciones de ambos paneles se restauran, y cada panel mantiene su propio historial Atrás/Adelante, búsqueda y orden/vista durante la sesión.
- La navegación, metadatos, operaciones básicas y búsqueda usan GIO y aceptan ubicaciones GVfs por URI. Los protocolos concretos disponibles dependen de los backends instalados y de sus credenciales/configuración. No se pudo validar contra un montaje remoto real en este entorno.
- El arrastre acepta listas de archivos expuestas por GDK como `FileList`, incluidas URI GVfs. El movimiento entre backends/sistemas de archivos distintos puede depender de sus capacidades; los errores se muestran y no se reemplazan destinos existentes.
- Las miniaturas de PDF requieren `pdftoppm` (paquete `poppler`) y las de vídeo requieren `ffmpegthumbnailer`. Son miniaturas, no reproductor de vídeo ni visor PDF integrado.
- Las miniaturas y Fecs Smart Organizer/terminal siguen limitados a archivos y carpetas locales.
- El PKGBUILD construye desde un checkout local. Para publicar el paquete hay que definir la URL upstream del proyecto y una fuente versionada con su checksum.
- La búsqueda recursiva remota puede tardar según la conexión y el backend; busca nombres, no el contenido de los archivos.
- Al deshacer una organización, los conflictos no se sobrescriben: sus registros permanecen para poder reintentar después de resolverlos.
