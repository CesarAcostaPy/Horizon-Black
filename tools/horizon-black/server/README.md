# Horizon Black Server · Beta 11 · Windows x64

## Primera partida local

1. Extrae todo el ZIP del servidor en una carpeta corta con permiso de escritura. No mezcles el ZIP con una partida existente.
2. Abre HorizonBlack.exe y prepara los recursos de tu copia de Minecraft Java 26.3. Cuando se habilite Jugar, puedes cerrar el lanzador. Si ya tienes recursos preparados, también puedes poner la carpeta que contiene horizon-resources.json en data/Recursos.
3. Lee https://aka.ms/MinecraftEULA. Si aceptas, cambia eula=false por eula=true en Servidor/eula.txt y guarda el archivo.
4. Ejecuta Servidor.cmd. Espera a que aparezca Done. El primer inicio crea el mundo MundoBlack.
5. Abre HorizonBlack.exe y pulsa Jugar. En Multijugador conecta a 127.0.0.1:25565.
6. Para administrar la isla, escribe op TuNombre en la consola del servidor una vez que hayas entrado. Sustituye TuNombre por tu nombre exacto. Consulta isla.md para marcar la zona segura y entregar palos de protección.
7. Escribe stop en la consola y espera el cierre antes de copiar o actualizar el servidor.

## Configuración

Servidor/server.properties controla la dirección, el puerto, el mundo y el máximo de jugadores. Servidor/multiplayer.toml controla el chat de voz, las parcelas y el descanso. Reinicia tras editar estos archivos.

La configuración inicial admite conexiones solo desde esta PC. No verifica identidades y no tiene lista blanca. Cualquier persona con acceso al puerto puede elegir un nombre de administrador. No expongas esta configuración a Internet. Para pruebas desde otros equipos usa una red privada de confianza con acceso restringido y configura la dirección privada del anfitrión. La lista blanca por sí sola no autentica al jugador.

Haz una copia de Servidor antes de actualizar. Conserva la carpeta completa, incluidos los datos de los jugadores y las parcelas. No vuelvas a extraer las plantillas encima del mundo usado. No compartas la instalación usada, sus perfiles ni sus archivos de configuración generados.
