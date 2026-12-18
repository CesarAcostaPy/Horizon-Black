# Multijugador

En un servidor de este fork abre **Esc → Multijugador**. El panel consulta al servidor mientras está abierto. Los controles de viaje aparecen cuando el servidor confirma que admite estas funciones. Los mensajes del servidor se muestran en español.

La portada muestra seis tarjetas con iconos. Las tarjetas atenuadas indican funciones no disponibles. Si la pantalla es muy pequeña se usa la lista compacta.

## Voz y jugadores

Activa **Chat de voz** en la pantalla principal. La indicación bajo **Ajustes de audio** muestra el modo configurado. Si usas **Pulsar para hablar**, mantén V durante la partida. En **Ajustes de audio** puedes elegir el dispositivo, cambiar el modo y comprobar la autorización del servidor.

En **Jugadores en línea**, elige a otra persona para ajustar su volumen o silenciarla. En **Viajes** puedes elegir a quién pedir teletransporte, responder solicitudes y volver al punto de aparición. Usa **Volver a multijugador** para elegir otra sección.

## Guardar tu primera casa

1. Sitúate sobre suelo firme con espacio para estar de pie. Abre **Mis hogares** y pulsa **Guardar aquí**. El primer hogar se llama casa, y los siguientes casa2, casa3 y así sucesivamente.
2. Pulsa el nombre del hogar para recorrer la lista. Usa Mayús + clic para retroceder. Pulsa **Viajar** y permanece en el mismo bloque hasta completar la espera.
3. Para borrar el hogar seleccionado, pulsa **Eliminar** y confirma antes de cinco segundos. Para darle un nombre personalizado al crearlo, usa el chat.

| Comando | Función |
| --- | --- |
| /sethome mina | Guarda la ubicación actual. No sobrescribe otro hogar. |
| /homes | Enumera tus hogares de este mundo. |
| /home mina | Viaja al hogar llamado mina. |
| /delhome mina | Elimina mina inmediatamente. La doble confirmación solo se aplica al menú. |
| /tpa Alex | Pide permiso para viajar hasta Alex. |
| /tpaccept o /tpdeny | Responde a la solicitud pendiente. Caduca a los 60 segundos. |
| /spawn | Viaja al punto de aparición del mundo. |
| /back | Regresa al origen del último viaje exitoso de esta sesión. |

Sin nombre, los comandos de hogar usan casa. Los nombres admiten de 1 a 16 letras ASCII, números, guion o guion bajo. Se guardan en minúsculas. Cada mundo conserva sus hogares en data/horizon/homes, en un archivo por UUID. Incluye esa carpeta en las copias de seguridad.

El servidor comprueba identidad, dimensión y destino. El jugador debe estar vivo, fuera de vehículos y fuera del modo espectador. El viaje se cancela al cambiar de bloque durante la espera. Si el terreno tarda más de 15 segundos adicionales en cargar o el punto de llegada ya no es seguro, el servidor cancela el viaje. Las solicitudes llevan al lugar donde estaba el destinatario al aceptar.

## Ajustes del anfitrión

Copia [el ejemplo](multiplayer.example.toml) como multiplayer.toml junto a horizon-voice.json. Si ya existe, añade únicamente las secciones que falten. Sin archivo, ambos módulos de viajes están activos.

- En [homes], enabled controla los hogares y max_homes admite de 1 a 16. El valor inicial es 3. Reducirlo mantiene los hogares existentes.
- En [teleport], enabled controla solicitudes, aparición y regreso. El tiempo de preparación warmup admite de 0 a 60 segundos. La espera entre viajes cooldown admite de 0 a 3600 segundos. Ambos tiempos se aplican también a los hogares. Los valores iniciales son 5 y 60 segundos.
- Para desactivar todos los viajes, cambia enabled a false en ambas secciones. Un TOML ilegible o con claves desconocidas desactiva los módulos.

## Comprobación en partida

Usa dos perfiles en un mundo de prueba. Guarda un hogar distinto por perfil, reconecta y comprueba que las listas conservan sus valores. Prueba rechazar una solicitud y luego aceptar otra. Comprueba que solo viaja el solicitante. Repite cambiando de bloque durante la espera. Finalmente, bloquea el espacio de llegada de un hogar y verifica que se cancela el viaje.

## Terrenos

En **Esc → Multijugador → Terrenos**, comprueba las coordenadas del chunk, el nombre del dueño y tu cupo usado. Un guion indica que el terreno está libre. Cada terreno ocupa 16 × 16 bloques y abarca toda la altura de esa dimensión. **Ver límites** dibuja el perímetro unos instantes a la altura de tus pies. Solo tú recibes esas partículas.

Pulsa **Reclamar** fuera del área reservada para la aparición. Para compartir el terreno, selecciona a otro jugador conectado y el permiso que quieras darle. **Aplicar** sustituye sus permisos anteriores sobre ese terreno. **Retirar todos** deja a ese jugador sin permisos. **Liberar** requiere dos pulsaciones en cinco segundos y elimina también la lista de permisos.

| Comando | Acción sobre el chunk donde estás |
|---|---|
| /claim | Reclama el terreno libre. |
| /claimborder | Muestra los límites con partículas. |
| /claiminfo | Consulta dueño y cupo. El dueño también recibe la lista de miembros en el chat. |
| /trust Alex use | Permite accionar mecanismos como puertas, botones y palancas. |
| /trust Alex containers | Permite abrir contenedores, incluidos cofres y barriles. |
| /trust Alex build | Permite colocar y romper bloques. Para romper un cofre también se necesita containers. |
| /trust Alex use,containers | Combina permisos. Para conceder los tres, usa all. |
| /untrust Alex | Revoca todos los permisos de Alex, incluso si se desconectó. |
| /unclaim | Muestra el comando de confirmación con las coordenadas del chunk. |

Usa la mano vacía para abrir cofres o activar mecanismos si no tienes permiso de construcción. Un cofre doble requiere permiso en las dos mitades. Los permisos se vinculan al UUID del jugador. El dueño puede tener hasta 64 miembros por terreno.

En la sección [claims] de multiplayer.toml, max_chunks tiene un valor inicial de 16 por jugador y admite de 1 a 256. El cupo suma las dimensiones del mismo mundo. Reinicia el servidor o vuelve a abrir el mundo para aplicar cambios. Con enabled en false se conservan los datos y se desactivan las protecciones. Incluye data/horizon/claims.json en tus copias de seguridad. Si el registro está dañado, el servidor devuelve un error al cargarlo para evitar abrir el mundo sin protección.

### Alcance y pruebas en partida

La protección cubre acciones directas sobre bloques, accesos a contenedores y mecanismos habituales, daño de explosiones a bloques, propagación del fuego y movimientos de fluidos o pistones desde fuera del terreno. El daño a jugadores y criaturas sigue las reglas del mundo. Las tolvas, vagonetas, entidades y circuitos complejos requieren pruebas adicionales antes de abrir un servidor público.

1. Con dos perfiles, reclama un chunk y prueba romper y colocar bloques desde el contiguo. Repite en coordenadas negativas.
2. Concede solo containers y prueba abrir un cofre con la mano vacía, romperlo y usar una palanca. Revoca el permiso mientras el cofre está abierto.
3. Comprueba los límites con un cofre doble, agua y pistones que crucen la frontera. Prueba también dos terrenos contiguos del mismo dueño.
4. Reinicia, comprueba dueño y permisos, libera el terreno y confirma que vuelve a quedar disponible.

## Tumbas privadas

Al morir, el servidor guarda los objetos que normalmente caerían al suelo en una tumba personal. Nadie más puede recogerlos con los comandos de tumbas. El mundo conserva sus bloques y la experiencia sigue las reglas habituales del juego.

1. Tras reaparecer, abre **Esc → Multijugador → Tumba más cercana**. La sección de tumbas muestra dimensión, coordenadas y número de pilas de la tumba más cercana. Si todas están en otras dimensiones, muestra la más reciente.
2. Usa **Ver todas en el chat** o escribe **/graves** para consultar todos los lugares pendientes.
3. Vuelve a la misma dimensión y busca las partículas azules que solo tú ves a menos de 24 bloques. A un máximo de cuatro bloques del centro de la tumba, cierra cualquier contenedor y pulsa **Recuperar** o escribe **/recover**.
4. Cada pila ocupa una ranura vacía del inventario. La armadura y la mano secundaria se recuperan como objetos. Si falta espacio, libera ranuras y repite el proceso. La tumba desaparece cuando queda vacía.

Las tumbas se guardan en los datos del jugador con su inventario. Conserva las copias de seguridad del mundo y de los jugadores juntas. No hay vencimiento automático. Si la muerte ocurre fuera de los límites verticales, la coordenada Y se ajusta al interior del mundo. El terreno y los peligros del lugar siguen presentes.

### Reglas y ajustes

- Con keepInventory activo no se crean tumbas. Se respetan el modo espectador y la maldición de desaparición. En extremo se mantienen las caídas habituales.
- En multiplayer.toml, [graves] admite enabled y max_graves. El límite predeterminado es 8 y el intervalo es de 1 a 16. Reinicia el servidor o vuelve a abrir el mundo para aplicar los cambios.
- Desactivar la creación permite recuperar las tumbas existentes. Si se alcanza el límite o el servidor no puede conservar fielmente una pila, todo el botín de esa muerte cae al suelo como de costumbre.
- Para probarlo en un mundo de ensayo, usa dos perfiles. Muere con una herramienta encantada, comprueba que el segundo jugador no puede recogerla, reinicia el servidor y vuelve con una sola ranura libre. Recoge el resto en una segunda visita y comprueba que repetir /recover no entrega objetos adicionales.

## Clanes y alianzas

Abre **Esc → Multijugador → Clanes**. Pulsa **Crear clan...**, completa el nombre en el chat y confirma con Enter. Admite de 3 a 16 letras ASCII, números, guion y guion bajo. Cada jugador pertenece a un solo clan por mundo.

El líder administra rangos, alianzas y emblema. Los oficiales pueden invitar y expulsar miembros de rango inferior. Todos los miembros pueden conversar y compartir sus propios terrenos. **Miembros y alianzas** muestra los rangos, las alianzas y las propuestas recibidas. El panel muestra hasta 32 relaciones de cada tipo. Usa /clan info para ver la lista completa.

| Comando | Acción |
|---|---|
| /clan create Mina | Crea Mina y te asigna el liderazgo. |
| /clan invite Alex | Invita a un jugador conectado durante 120 segundos. |
| /clan accept Mina o /clan deny Mina | Responde a la invitación. |
| /clan promote Alex o /clan demote Alex | Asigna el rango de oficial o de miembro. |
| /clan kick Alex | Expulsa a un miembro de rango inferior. |
| /clan transfer Alex | Entrega el liderazgo y pasa a oficial. |
| /clan leave | Sale del clan. El líder debe transferir el cargo antes de salir. |
| /clan disband Mina | Disuelve el clan de forma inmediata. Solo el líder puede hacerlo. |
| /clan banner | Copia el color y hasta seis patrones del estandarte de la mano principal. Se muestran como texto. |
| /clan ally Pico | Propone una alianza. El líder de Pico la acepta con /clan ally Mina. |
| /clan unally Pico | Cancela la propuesta o la alianza. |
| /clan share on o /clan share off | Comparte o deja de compartir el terreno propio donde te encuentras. |
| /cc mensaje | Envía un mensaje a los miembros conectados de tu clan. |

**Compartir terreno** concede a todos los miembros acceso para construir, abrir contenedores y usar mecanismos. El propietario conserva la gestión. La autorización de clan solo funciona mientras ambos jugadores pertenezcan a ese clan. Si el dueño sale y luego vuelve al mismo clan, el acceso compartido vuelve a tener efecto. Los permisos individuales de /trust son independientes. Las alianzas no conceden acceso a tierras, chat ni voz.

**Hablar solo al clan** cambia el destino del micrófono durante esta conexión. Requiere que el servidor y el jugador tengan la voz habilitada. El indicador de voz muestra Clan. Los demás miembros con voz activa pueden escucharte incluso en otra dimensión. Sigues oyendo a quienes hablan por proximidad. Al dejar el clan, el servidor descarta esos envíos. Desactiva el interruptor para volver a hablar por proximidad. Al desconectar se restablece el modo de proximidad. El servidor procesa los mensajes y el audio. No hay cifrado de extremo a extremo.

En multiplayer.toml, [clans] admite enabled y max_members. El valor inicial es 20 y el intervalo va de 2 a 64. Reinicia el servidor para aplicar cambios. Las invitaciones caducan al reiniciar. Para restaurar un mundo, conserva juntos data/horizon/clans.json y data/horizon/claims.json.

### Prueba en partida

Con tres perfiles, crea un clan con dos jugadores y deja al tercero cerca del emisor. Comprueba que solo el compañero recibe /cc y la voz del clan, incluso al cambiar de dimensión. Comparte un terreno, expulsa al compañero y comprueba que pierde el acceso de clan. Reinicia el mundo y revisa la lista de miembros, el estandarte y la propiedad del terreno.

## Comercio y mercado

Abre Esc → Multijugador → Comercio y mercado. En multiplayer.toml, la sección [economy] admite enabled. El comercio está activo por defecto. Para desactivarlo, establece enabled = false y reinicia el servidor.

Ambos jugadores deben estar vivos y conectados en supervivencia o aventura, sin contenedores abiertos ni objetos en el cursor. La moneda son las esmeraldas normales del inventario. Los pagos y precios admiten entre 1 y 2304 esmeraldas.

- /balance muestra el saldo disponible. /pay Alex 5 transfiere cinco esmeraldas de inmediato.
- /sell 12 anuncia toda la pila de la mano principal por doce esmeraldas en total. /unsell retira el anuncio. Cada vendedor puede publicar una pila a la vez y debe retirarla antes de iniciar un intercambio directo.
- /market muestra los anuncios. Usa /market next y /market prev para cambiar de página. /buy 1 compra el anuncio número 1 de inmediato. En el menú, pulsa dos veces el mismo anuncio en cinco segundos para comprar.
- /trade Alex inicia un intercambio de dos minutos. Usa /offer para ofrecer la pila de la mano o /offer 5 para ofrecer cinco esmeraldas. Consulta ambas ofertas con /trade. Cada jugador debe escribir /confirm N con el número de revisión actual. Cualquier cambio anula ambas confirmaciones. /canceltrade cancela la operación.

El objeto anunciado sigue en su ranura. Moverlo, cambiar la pila, morir o desconectarse retira el anuncio. Los anuncios se pierden al reiniciar. El servidor comprueba que ambas entregas quepan antes de aplicar la operación. Los inventarios dependen del guardado habitual del mundo.

### Prueba en partida

Con dos jugadores, cambia una oferta después de la primera confirmación y comprueba que la revisión anterior ya no sirve. Intenta comprar con el inventario lleno y verifica que ambos conservan sus objetos y esmeraldas si la entrega no cabe. Libera una ranura, completa la compra y comprueba que el anuncio desaparece y el precio se cobra una sola vez.

## Descanso multijugador

En multiplayer.toml, configura percentage de 1 a 100 en [sleep] y reinicia el servidor. Si omites el ajuste se conserva players_sleeping_percentage del mundo. El ejemplo usa 50 %. Con tres jugadores activos y un espectador hacen falta dos personas durmiendo. Siempre se redondea hacia arriba y hace falta al menos una persona. La barra de acción indica el progreso al cambiar la cantidad de jugadores o durmientes. El salto requiere 100 ticks de sueño.

## Permisos y administración

Los jugadores conectados pueden escribir /mp status para ver su nivel, los mínimos de cada grupo de comandos y el porcentaje de descanso. El servidor usa el nivel de operador existente. La sección [permissions] fija el nivel mínimo de 0 a 4 para ejecutar comandos de hogares, viajes, terrenos, tumbas, clanes y comercio. El nivel 0 permite el uso general. Estos ajustes se leen al iniciar el servidor. También se comprueban al ejecutar comandos desde el menú, aunque los botones pueden seguir visibles. Los permisos de uso de terrenos y los rangos internos de clan siguen siendo independientes.

Los siguientes comandos de chat requieren nivel 3 o 4.

| Comando | Efecto |
|---|---|
| /mp inspect Alex | Consulta el nivel de un jugador conectado. |
| /mp kick Alex | Desconecta a un jugador de nivel inferior. Puede volver a entrar. |
| /mp sleep 50 | Establece el porcentaje para esta sesión. |
| /mp sleep reset | Usa la regla del mundo hasta reiniciar. |

### Prueba en partida

Prueba con tres jugadores activos y un espectador al 50 %. Comprueba que una cama no basta y que dos permiten pasar la noche. Cambia el porcentaje a 100 y repite. Configura economy = 2, reinicia y verifica que un jugador de nivel 0 no puede usar /pay mientras uno de nivel 2 sí puede. Comprueba que un operador de nivel 3 no puede expulsar a otro del mismo nivel.
