# Horizon Black

Cliente experimental de Horizon para Windows x64, orientado a partidas privadas de Minecraft Java 26.3.

**[Descargar la Beta 12](https://github.com/CesarAcostaPy/Horizon-Black/releases/tag/v0.1.0-beta.12)** · [Guía de instalación](tools/horizon-black/LEEME.txt) · [Isla y parcelas](docs/isla.md)

![Paisaje de Horizon Black](tools/horizon-black/Valle.png)

La Beta 12 incluye el motor Rust compilado en modo **Release** para el cliente y el servidor dedicado. Los dos ZIP son independientes.

## Cómo jugar

1. Descarga el ZIP de Windows de la publicación y extrae **todo** en una carpeta con permisos de escritura.
2. Ejecuta **HorizonBlack.exe**. Mantén el cliente dentro de la carpeta Motor.
3. Prepara tu propia copia de Minecraft Java 26.3. El botón Jugar se habilita tras verificar los recursos.
4. Entra en Multijugador para conectarte a un servidor compatible.

El ZIP del cliente contiene el juego de Horizon y el lanzador. Los recursos de Minecraft se obtienen por separado. La descarga completa requiere una cuenta de Microsoft con Minecraft Java. No compartas tus perfiles ni tu instalación usada.

## Servidor para Windows

[Descargar Horizon Black Server Beta 12](https://github.com/CesarAcostaPy/Horizon-Black/releases/download/v0.1.0-beta.12/HorizonBlack-Server-Standalone-v0.1.0-beta.12-win-x64.zip) · [Guía de configuración](tools/horizon-black/server/README.md)

Extrae el ZIP en una carpeta propia y abre **HorizonBlack-Server.exe**. Incluye el motor dedicado y genera la configuración al primer inicio. Necesita recursos de Horizon ya preparados para Java 26.3 y la aceptación de la EULA. La dirección inicial es **127.0.0.1:25565**. No expongas el modo offline a Internet.

## Multijugador

- Chat de voz por proximidad y ajustes de audio.
- Zona segura con avisos de entrada y salida.
- Parcelas con límites visibles, palos de protección recuperables y permisos por jugador.
- Búsqueda de jugadores para gestionar permisos y entregas.

Para consultar publicaciones desde el lanzador, abre **Actualizaciones** e introduce `CesarAcostaPy/Horizon-Black`.

## Desarrollo

El lanzador de Windows se compila con [build.cmd](tools/horizon-black/build.cmd). Para compilar el cliente Rust consulta la [guía técnica](docs/native-client.md). Los flujos de trabajo heredados se conservan desactivados en `.github/upstream-workflows`.

Proyecto derivado de [Horizon](https://github.com/horizon-rust/horizon), a partir de [bc1b539](https://github.com/horizon-rust/horizon/commit/bc1b539fb63c8468259255a023e4e0c36ec8b704). Consulta el [README original](README-HORIZON.md), la [licencia MIT](LICENSE) y los [avisos de terceros](THIRD_PARTY_NOTICES.md).

No es un producto oficial de Minecraft. No está aprobado por Mojang ni Microsoft.
