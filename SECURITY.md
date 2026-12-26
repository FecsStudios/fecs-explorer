# Seguridad

Fecs Explorer usa APIs nativas de Rust y GIO. No solicita privilegios de administrador ni ejecuta archivos mediante shell.

## Riesgos conocidos

- Las operaciones sobre sistemas de archivos remotos dependen de permisos y comportamiento de GVfs/GIO.
- Las aplicaciones predeterminadas pueden cambiar el proceso desde el sistema.
- La sincronización entre puntos de montaje y la gestión de carreras de archivos requieren pruebas adicionales.
- La vista previa y el organizador deben limitarse a archivos locales antes de ampliar el soporte.

## Reportar problemas

Los fallos de integridad o seguridad deben incluir una reproducción mínima, rutas omitidas y el estado de los permisos. No adjuntar datos personales.
