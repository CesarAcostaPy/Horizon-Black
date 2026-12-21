# Horizon Black Server · Beta 12 · Windows x64

## Servidor independiente

1. Extrae el ZIP **Standalone** en una carpeta propia con permisos de escritura. Si ya tienes un servidor, haz una copia de seguridad, apágalo con stop y coloca el ejecutable junto a su server.properties.
2. Ejecuta **HorizonBlack-Server.exe**. Crea server.properties, multiplayer.toml y eula.txt si faltan. Conserva los que ya existen.
3. Lee https://aka.ms/MinecraftEULA. Si aceptas, cambia eula=false por eula=true en eula.txt y guarda.
4. Vuelve a ejecutar HorizonBlack-Server.exe. Si solicita recursos, selecciona la carpeta de una instalación de Horizon Black que ya pueda jugar a Minecraft Java 26.3. La ruta se guarda en recursos.txt. También puedes escribir la ruta absoluta en ese archivo sin comillas. Si tienes una carpeta con horizon-resources.json, puedes ponerla en data/Recursos. El servidor busca también en la carpeta superior.
5. Espera a que aparezca Done. Desde el cliente entra en Multijugador y conéctate a 127.0.0.1:25565 en la misma PC.
6. Una vez conectado, escribe op TuNombre en la consola del servidor para administrar la isla. Sustituye TuNombre por el nombre exacto del jugador. Consulta isla.md para configurar parcelas.
7. Para guardar el mundo y cerrar escribe stop. Espera a que termine antes de hacer una copia de seguridad.

No necesitas abrir el lanzador para iniciar el servidor. El motor se extrae en MotorServidor al primer arranque. Reserva espacio para esa carpeta y para MundoBlack. El ZIP no contiene archivos de Minecraft. Si aún no tienes recursos preparados, usa el cliente de Horizon Black para prepararlos con tu propia copia antes de alojar la partida.

## Configuración

server.properties controla la dirección, el puerto, el mundo y los jugadores. multiplayer.toml controla voz, parcelas y descanso. Reinicia después de editar los archivos. Al actualizar conserva todo el directorio del servidor.

La configuración inicial es local, sin autenticación ni lista blanca. No expongas este servidor a Internet. Cualquiera con acceso al puerto puede usar un nombre de administrador. Para jugar entre equipos usa una red privada restringida y configura la dirección privada del anfitrión.

## Versión anterior

El paquete anterior incluye Servidor.cmd y el lanzador. En ese paquete los archivos de configuración y el mundo están en Servidor. No ejecutes ambos servidores a la vez sobre el mismo mundo o puerto.

## Compilar en Windows

En PowerShell, desde la raíz del repositorio, compila el motor compartido y luego el servidor independiente.

```powershell
cargo build --locked --release -p horizon-client --bin horizon-client
.\tools\horizon-black\server\build-server.ps1 -Engine .\target\release\horizon-client.exe -Output .\HorizonBlack-Server.exe
```
