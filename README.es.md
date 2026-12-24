# RustFin

[Português](README.md) · [English](README.en.md) · [Español](README.es.md)

Cliente de Jellyfin y Ferrofin en Rust para Android, sin cliente web
integrado y sin ser solo una carcasa. Toda la interfaz se dibuja en
Rust con Slint, con el aspecto y el comportamiento de Jellyfin, y
Media3 con ExoPlayer entra solo como motor de reproducción
controlado por Rust.

## Qué hace

- Descubrimiento de servidores en la red local, servidores
  recordados y conexión automática opcional al último servidor, con
  caída entre red local y Tailscale cuando una dirección no
  responde.
- Inicio con seguir viendo, próximos episodios y añadidos
  recientemente, biblioteca en cuadrícula, búsqueda al escribir y
  detalles con reparto, temporadas y episodios.
- Reproductor con continuar donde quedó, pistas de audio y
  subtítulos, calidad, velocidad y pantalla completa. Reproducción
  directa cuando el aparato decodifica y transcodificación del
  servidor como reserva.
- Descargas para ver sin conexión, con pausa y reanudación.
- Perfiles con cambio de usuario sin salir del servidor.
- Temas claro, oscuro y OLED, tableta desde 600dp, barra inferior
  flotante inteligente y volver dentro de la app.
- Actualización dentro de la app descargando la release de GitHub.
- Portugués, inglés y español, siguiendo el idioma del sistema con
  opción manual en Ajustes.

PC y webOS llegan después de la 1.0 de Android, con el mismo núcleo
Rust.

## Compilar

```sh
cargo test
cargo build -p rustfin-android
```

El APK arm64 firmado sale de los scripts en `scripts/`, con la
biblioteca Rust compilada por cargo-ndk, el dex de Media3 y el
montaje con aapt2, zipalign de página de 16 KB y apksigner. La
release de GitHub trae el APK dentro de un zip.

## Licencia

MIT. RustFin es un cliente independiente, sin código, logo ni arte
de Jellyfin, y no está afiliado al proyecto Jellyfin.
