# Isla y parcelas

El administrador construye la isla a mano y delimita una zona segura rectangular. Los límites incluyen ambas esquinas y toda la altura de la dimensión. No se detecta la costa automáticamente.

## Configuración desde el menú

En el servidor, abre **Esc → Multijugador → Parcelas**. Los operadores de nivel 3 o 4 tienen un apartado **Configurar isla**.

1. Ajusta **Lado del terreno** y pulsa **Usar para próximas entregas iniciales** si quieres cambiar el valor de 30. El tamaño de los bloques ya emitidos se conserva.
2. Desde una esquina pulsa **Marcar primera esquina**. Cierra el menú y ve a la esquina opuesta. Vuelve al panel y pulsa **Confirmar esquina final**. Comprueba los límites con **Consultar zona y tamaño inicial**.
3. Para entregar un palo adicional, elige el tamaño y el destinatario conectado. Pulsa **Entregar palo de este tamaño**. Esta acción no cambia el tamaño inicial.

## Ver la parcela en el mundo

Selecciona el palo de protección en la mano principal y apunta al suelo. El perímetro sigue la mira y solo tú lo ves. Las partículas verdes indican una ubicación válida y las de enfado una ubicación rechazada. **Parcelas → Vista previa** permite consultar la posición durante 12 segundos. Haz clic derecho en el centro para reclamar. El palo se consume incluso en creativo y el terreno queda intacto.

En **Buscar jugador** o **Configurar isla → Buscar destinatario**, escribe parte del nombre del jugador conectado. El filtro ignora mayúsculas y minúsculas. Selecciona el resultado y confirma la acción con **Aplicar** o **Entregar palo de este tamaño**.

Dentro de la parcela usa **Ver límites** para repetir el efecto. El propietario puede seleccionar a otro jugador en línea y aplicar **Puertas y cofres** sin conceder construcción. **Liberar** exige confirmación y devuelve un palo del tamaño original. Si falta una ranura libre o hay un contenedor abierto, la parcela sigue protegida.

## Preparar el servidor por comandos

1. Entra al servidor. Si hace falta, escribe `op JugadorUno` en la consola del servidor local. Los comandos de administración de isla requieren nivel 3 o 4.
2. En el chat, marca una esquina con `/isla inicio`. Ve a la esquina opuesta y escribe `/isla fin`. La zona funciona desde ese momento. Repite ambos pasos para cambiarla. La nueva zona debe incluir las parcelas existentes.
3. Consulta los límites y tu posición relativa con `/isla info`. La entrada y la salida se notifican en el chat y sobre la barra de objetos del jugador que cruza. El servidor mantiene las reglas de equipo y de PvP del mundo fuera de la isla. Si el mundo desactiva el PvP, salir de la isla no lo activa.
4. Si quieres cambiar el tamaño inicial, usa por ejemplo `/isla tamano 40` antes de marcar la zona. Afecta a entregas futuras. El lado admite de 1 a 256 bloques. Por defecto es 30.
5. Para entregar un palo adicional a alguien conectado, usa `/isla palo Alex 60`. Si omites 60, usa el tamaño inicial. El jugador debe tener espacio y cerrar cualquier contenedor.

## Reclamar y compartir

Al entrar por primera vez en la isla con espacio libre, recibes un palo de protección vinculado a tu jugador. Si tienes el inventario lleno, libera una ranura y cierra los contenedores. Haz clic derecho en el terreno. Para un lado de 30, la parcela va desde 15 bloques al oeste y al norte hasta 14 al este y al sur del centro, contando el propio bloque. No puede cruzar el límite, invadir otra parcela ni ocupar la protección de aparición del servidor. Usa `/claimborder` desde dentro para ver el perímetro y `/claiminfo` para consultar propietario y límites.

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

Las parcelas existentes conservan su protección. Los antiguos bloques especiales siguen siendo utilizables como palos. El comando anterior `/isla bloque` también entrega un palo. Los terrenos antiguos de 16 × 16 conservan sus dueños. El ajuste `[claims].max_chunks` en multiplayer.toml limita la cantidad de terrenos por dueño, contando cada parcela como uno.

## Alcance

La protección de PvP se aplica a golpes directos, barridos, lanzas, tridentes y proyectiles de jugador si el atacante o la víctima está dentro al resolverse el impacto. No convierte la isla en una zona de invulnerabilidad frente a monstruos, caídas, lava u otros daños indirectos.

Guarda una copia del mundo antes de actualizar. El registro data/horizon/claims.json contiene los terrenos, la zona y los palos emitidos. El formato nuevo lee los registros antiguos. No abras el registro actualizado con un ejecutable anterior. No uses el servidor local sin autenticación para una partida pública.
