# Voz nativa de proximidad (prototipo)

Incluida en el ejecutable con `horizon-extras` y `audio` (características por defecto).
Ambos jugadores deben usar esta compilación. No requiere mods del cliente.
El servidor debe implementar y autorizar el protocolo `horizon:voice`.
Ya está implementado en el servidor integrado/LAN y dedicado de Horizon.
Un servidor Java, Paper o Spigot necesita un plugin compatible: activar una
propiedad en un servidor Java vanilla no agrega el protocolo.
No es compatible con el protocolo de Simple Voice Chat y no contiene su código.

## Panel multijugador

Abre **Esc → Multijugador**. Pulsa el nombre para elegir al siguiente jugador
o usa Mayús + clic para retroceder. El volumen individual (0–200 %) multiplica
el volumen general. Silenciar a alguien solo afecta a lo que tú escuchas.
El juego guarda ambos ajustes por UUID en tu perfil. Para volver al volumen
original, selecciona 100 %. Si estás solo, puedes configurar tu micrófono.

## Configuración del servidor

Copia [multiplayer.example.toml](multiplayer.example.toml) como
**multiplayer.toml** en la carpeta que contiene horizon-voice.json del anfitrión
o servidor. El archivo es opcional. La sección [voice] admite dos ajustes.

- **enabled** permite que el mundo autorice la voz. Con false se bloquea
  incluso si el anfitrión la activó. Con true se respeta el permiso del mundo
  o la propiedad horizon-voice-chat del servidor dedicado.
- **range** limita el envío a distancias menores que el valor elegido, de
  1 a 48 bloques. La muestra usa 32. Si se omite, se usan 48.

Los cambios se leen durante la actividad de voz, aproximadamente cada segundo.
Un archivo ilegible, una clave desconocida o un valor inválido bloquean la
retransmisión hasta que se corrija. Los clientes conservan su configuración.

## Probar entre dos personas

El menú se abre con **Esc → Multijugador → Chat de voz...**. Usa los botones y el deslizador
de Minecraft: activa tu voz, ajusta el volumen y consulta la autorización.
Puedes elegir **Pulsar para hablar** o **Micrófono abierto**, activar RNNoise
y silenciar solo tu micrófono sin dejar de oír. Las configuraciones anteriores
conservan pulsar para hablar; la reducción de ruido está activada por defecto.
**Micrófono de entrada** permite recorrer los dispositivos detectados: pulsa
para avanzar o Mayús + clic para retroceder. **Predeterminado del sistema** usa
el que tenga seleccionado Windows. **Actualizar micrófonos** busca dispositivos
recién conectados y permite reintentar después de un error. La elección se
guarda por perfil y cambia la captura sin reiniciar el juego. Si un micrófono
elegido desaparece, se conserva su nombre y se indica que no está disponible;
puedes reconectarlo o elegir otro.
El modo abierto detecta voz, con un margen breve para conservar los comienzos
y pausas entre sílabas. La transmisión se detiene en menús, al morir, al
silenciar el micrófono o si el servidor no autoriza voz. El filtro se ejecuta
localmente, sin instalación adicional, y se adapta al ruido del entorno.

El micrófono de píxeles abajo a la izquierda muestra voz apagada, espera de
permiso, silencio, listo, hablando o error. Los jugadores que recibes hablando
muestran un micrófono verde sobre su nombre: respeta visibilidad y paredes,
y desaparece poco después de terminar de hablar.
El creador del mundo es automáticamente el anfitrión. Solo él puede cambiar
**Permitir voz en este mundo**; los invitados ven ese botón deshabilitado.
También se puede abrir desde **Opciones del mundo → Chat de voz...**, antes
de compartir por LAN. Los cambios de voz se guardan al pulsar sus controles;
Hecho vuelve a la pantalla anterior.

1. El anfitrión abre un mundo, lo comparte por LAN y escribe `/hvoice host on`.
2. El invitado se conecta como de costumbre.
3. Ambos escriben `/hvoice on` en el chat.
4. Esperen el mensaje de autorización y mantengan **V** para hablar.
5. Acérquense: la voz tiene posición estéreo y disminuye con la distancia.
   El servidor solo envía voz dentro del alcance configurado (48 bloques por defecto) y en la misma dimensión.

La voz y el permiso del anfitrión están apagados por defecto. El micrófono solo
se abre después de activar la voz y recibir autorización. En modo pulsar para hablar solo se transmiten muestras al mantener V. En
modo abierto se transmiten al detectar voz, dentro del juego y estando vivo.
Abrir un menú o perder el foco detiene la transmisión. No se guarda audio en disco.

| Comando local | Uso |
| --- | --- |
| `/hvoice on` / `/hvoice off` | Activar o desactivar voz y micrófono |
| `/hvoice status` | Ver autorización, paquetes y posibles errores de micrófono |
| `/hvoice volume 100` | Volumen recibido, entre 0 y 200 |
| `/hvoice mode open` / `/hvoice mode ptt` | Micrófono abierto o mantener V |
| `/hvoice noise on` / `/hvoice noise off` | Reducción de ruido |
| `/hvoice mic mute` / `/hvoice mic unmute` | Silenciar o reactivar solo tu micrófono |
| `/hvoice mute Nombre` / `/hvoice unmute Nombre` | Silenciar un jugador conectado |
| `/hvoice host on` / `/hvoice host off` | Permiso del mundo hospedado en este cliente |
| `/hvoice test-tone` | Enviar un tono breve de diagnóstico sin usar el micrófono |

Se conserva la configuración en `horizon-voice.json` dentro de `--game-dir`.
`input_device: null` usa el micrófono predeterminado de Windows; se puede poner
el nombre exacto de otro dispositivo con el juego cerrado. Reiniciar la voz
con `off` y `on` permite reintentar después de un error de dispositivo.
En el servidor dedicado Horizon se permite con `horizon-voice-chat=true` en
`server.properties`, o `server_enabled: true` en `horizon-voice.json`.
Una propiedad explícita `horizon-voice-chat=false` tiene prioridad sobre el JSON.
Los servidores nuevos incluyen esa propiedad en `false`. Al crearlos también
se puede pasar `--dedicated --initSettings --voice-chat true` (o `false`).

## Protocolo inicial

Custom payload de juego `horizon:voice`, versión 1, enteros y dobles big endian:

| Dirección | Bytes |
| --- | --- |
| Cliente → servidor | `1, 0`: petición/latido cada 5 segundos |
| Servidor → cliente | `1, 1, permitido(u8)` |
| Cliente → servidor | `1, 2, secuencia(u32), opus` |
| Servidor → cliente | `1, 3, uuid(u128), secuencia(u32), x(f64), y(f64), z(f64), opus` |
| Cliente → servidor | `1, 4`: salir de voz |

Opus mono, 16 kHz, cuadros de 320 muestras/20 ms, objetivo 24 kbps, máximo
512 bytes por cuadro. El servidor determina identidad, posición de cabeza y
dimensión desde la conexión del jugador. Requiere permiso y opt-in de ambos
jugadores; rechaza repeticiones, limita frecuencia y descarta audio con la cola
de red congestionada. El cliente limita decodificadores y descarta audio viejo.

Este primer transporte usa TCP de Minecraft: comparte el puerto existente,
pero las descargas de chunks y retransmisiones de red pueden retrasar la voz.
No hay cancelación de eco, reverberación ni bloqueo por paredes. El cifrado es
el de la conexión del juego; una conexión offline sin cifrar tampoco cifra voz.
Las pruebas automáticas usan `HORIZON_NO_AUDIO=1` y tonos sintéticos, sin abrir
el micrófono. La calidad con micrófonos reales debe probarse con dos personas.

## Verificación de desarrollo

```powershell
cargo check -p horizon-client --profile fast
cargo test -p horizon-friends --features voice,audio --lib voice::
cargo test -p horizon-client-render --profile fast --lib audio::tests::live_audio
cargo test -p horizon-client-render --profile fast --lib audio::tests::mod_audio_is_panned
cargo clippy -p horizon-friends --features voice,audio --lib -- -D warnings
```
