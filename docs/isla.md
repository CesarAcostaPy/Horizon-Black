# Isla y parcelas

El administrador construye la isla a mano y delimita una zona segura rectangular. Los límites incluyen ambas esquinas y toda la altura de la dimensión. No se detecta la costa automáticamente.

## Preparar el servidor

1. Entra al servidor. Si hace falta, escribe `op JugadorUno` en la consola del servidor local. Los comandos de administración de isla requieren nivel 3 o 4.
2. En el chat, marca una esquina con `/isla inicio`. Ve a la esquina opuesta y escribe `/isla fin`. La zona funciona desde ese momento. Repite ambos pasos para cambiarla. La nueva zona debe incluir las parcelas existentes.
3. Consulta los límites y tu posición relativa con `/isla info`. La entrada y la salida se notifican solo al jugador que cruza. El servidor mantiene las reglas de equipo y de PvP del mundo fuera de la isla. Si el mundo desactiva el PvP, salir de la isla no lo activa.
4. Si quieres cambiar el tamaño inicial, usa por ejemplo `/isla tamano 40` antes de marcar la zona. Afecta a entregas futuras. El lado admite de 1 a 256 bloques. Por defecto es 30.
5. Para entregar un bloque adicional a alguien conectado, usa `/isla bloque Alex 60`. Si omites 60, usa el tamaño inicial. El jugador debe tener espacio y cerrar cualquier contenedor.

## Reclamar y compartir

Al entrar por primera vez en la isla con espacio libre, recibes un bloque de césped de parcela vinculado a tu jugador. Si tienes el inventario lleno, libera una ranura y cierra los contenedores. Colócalo encima de un bloque sólido con aire libre. Para un lado de 30, la parcela va desde 15 bloques al oeste y al norte hasta 14 al este y al sur del marcador, contando el propio bloque. No puede cruzar el límite, invadir otra parcela ni ocupar la protección de aparición del servidor. Usa `/claimborder` desde dentro para ver el perímetro y `/claiminfo` para consultar propietario y límites.

Los terrenos libres se pueden construir y romper incluso dentro de la zona segura. En una parcela, el dueño administra los permisos desde dentro del terreno. El invitado debe estar conectado al conceder permisos.

| Comando | Efecto |
|---|---|
| /trust Alex use | Usar puertas, trampillas, portones y mecanismos |
| /trust Alex containers | Abrir cofres y otros contenedores |
| /trust Alex use,containers | Ambas cosas sin permiso de construcción |
| /trust Alex all | También construir y romper |
| /untrust Alex | Revocar el acceso individual |
| /unclaim | Mostrar el comando de confirmación para liberar la parcela |

Cada concesión sustituye la anterior. Si el invitado solo tiene permiso de uso o de contenedores, debe interactuar con la mano vacía. Los permisos compartidos con el clan son independientes.

El registro de propiedad permanece aunque se rompa el césped. Liberar un terreno no devuelve el bloque. El administrador puede entregar otro si se pierde. Con una isla activa, las nuevas parcelas requieren un bloque de protección. Los terrenos antiguos de 16 × 16 conservan sus dueños. El ajuste `[claims].max_chunks` en multiplayer.toml limita la cantidad de terrenos por dueño, contando cada parcela como uno.

## Alcance

La protección de PvP se aplica a golpes directos, barridos, lanzas, tridentes y proyectiles de jugador si el atacante o la víctima está dentro al resolverse el impacto. No convierte la isla en una zona de invulnerabilidad frente a monstruos, caídas, lava u otros daños indirectos.

Guarda una copia del mundo antes de actualizar. El registro data/horizon/claims.json contiene los terrenos, la zona y los bloques emitidos. El formato nuevo lee los registros antiguos. No abras el registro actualizado con un ejecutable anterior. No uses el servidor local sin autenticación para una partida pública.
