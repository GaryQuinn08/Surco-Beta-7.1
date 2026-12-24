# Interfaz web opcional y servidor HTTP básico

Para usar varios usuarios e invitaciones consulta [el servidor dedicado](servidor-linux.md). Aquí se explica el modo HTTP independiente de una sola clave.

Desde la raíz del repositorio compila el ejecutable local con Rust estable.

```sh
cargo build --locked --release --bin surco
cp target/release/surco ui/icon-192.png linux/
cd linux
./surco --open "$HOME/Música"
```

Cambia la ruta por la de tu colección. Si el navegador no se abre, visita **http://127.0.0.1:8787/**. El programa debe seguir ejecutándose mientras usas la biblioteca local. Si el puerto está ocupado, usa `--port 8790` y abre la dirección que imprime Surco.

Para añadir Surco a tu menú de aplicaciones sin permisos de administrador:

```sh
./instalar.sh
```

Al abrirlo desde el menú, Surco te pide la carpeta de música y recuerda la elección. La acción **Elegir carpeta de música** permite cambiarla. Cierra antes cualquier Surco que esté usando el mismo puerto.

Surco incluye subcarpetas, lee los metadatos y las portadas incrustadas y permite buscar por canción, artista o álbum. Usa el botón de actualizar después de añadir música. Las favoritas y las descargas se guardan en cada navegador. MP3, FLAC, M4A, Ogg, Opus y WAV se envían en su formato original. Los códecs que puede reproducir dependen del navegador.

## Crear tu servidor personal

En el Linux donde está la música:

```sh
./surco --server "$HOME/Música"
```

Copia la clave que imprime la terminal. Se genera una nueva cada vez que arrancas Surco. Para conservar una entre reinicios puedes configurar una clave larga y aleatoria en la variable de entorno `SURCO_PASSWORD` (mínimo 24 caracteres). Surco escucha en `127.0.0.1:8787` y requiere un proxy HTTPS en ese equipo para el teléfono.

### Acceso privado con Tailscale

1. Configura Tailscale en el Linux y el teléfono y conéctalos a la misma red de Tailscale.
2. Con Surco ejecutándose, usa `tailscale serve --bg 8787` en Linux y sigue el aviso para habilitar HTTPS si aparece.
3. Abre en el teléfono la URL HTTPS que imprime el comando y escribe la clave de Surco. El equipo Linux debe mantenerse encendido para el streaming.

[Documentación de Tailscale Serve](https://tailscale.com/docs/reference/tailscale-cli/serve)

### Acceso con tu propio dominio y Caddy

Con un nombre de dominio y HTTPS configurables en tu red, añade este bloque al Caddyfile. Sustituye el dominio de ejemplo por el tuyo y usa la raíz de ese nombre para Surco.

```caddyfile
musica.ejemplo.com {
    reverse_proxy 127.0.0.1:8787
}
```

Para una red privada sin dominio público puedes usar una IP local con `tls internal` y hacer que el teléfono confíe en la autoridad local de Caddy. Para instalar la app desde el teléfono, el navegador debe aceptar el certificado.

[HTTPS automático de Caddy](https://caddyserver.com/docs/automatic-https) · [Guía de proxy inverso](https://caddyserver.com/docs/quick-starts/reverse-proxy)

### Mantener Surco como servicio de Linux

Si tu distribución utiliza systemd y ya ejecutaste `./instalar.sh`, crea `~/.config/systemd/user/surco.service` con lo siguiente. Ajusta la carpeta a tu colección.

```ini
[Unit]
Description=Servidor personal de música Surco

[Service]
ExecStart="%h/.local/bin/surco" --server "%h/Música"
EnvironmentFile=%h/.config/surco/servidor.env
Restart=on-failure

[Install]
WantedBy=default.target
```

Guarda una clave privada y arranca el servicio:

```sh
mkdir -p ~/.config/surco ~/.config/systemd/user
(umask 077; set -C; printf 'SURCO_PASSWORD=%s\n' "$(openssl rand -hex 24)" > ~/.config/surco/servidor.env)
systemctl --user daemon-reload
systemctl --user enable --now surco
```

Lee la clave desde `~/.config/surco/servidor.env`. Dependiendo de la configuración de Linux, el servicio de usuario puede detenerse al cerrar tu sesión. En un equipo dedicado puedes habilitar su inicio independiente con `loginctl enable-linger "$USER"`. Usa un puerto diferente para ejecutar simultáneamente el modo local y el servidor.
