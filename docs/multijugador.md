# Hogares y viajes

En un servidor de este fork abre **Esc → Multijugador**. El panel consulta al servidor mientras está abierto. Los controles de viaje aparecen cuando el servidor confirma que admite estas funciones. Los mensajes del servidor se muestran en español.

## Guardar tu primera casa

1. Sitúate sobre suelo firme con espacio para estar de pie. Pulsa **Guardar aquí**. El primer hogar se llama casa, y los siguientes casa2, casa3 y así sucesivamente.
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
