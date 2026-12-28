<p align="center">
  <img src="desktop/app-icon.svg" width="112" alt="">
</p>

<h1 align="center">QuickSend</h1>

<p align="center">
  Pasa archivos entre tu PC y tu Android en un par de clics.<br>
  Sin cables, sin nube y sin cuentas: van directos por tu Wi-Fi.
</p>

<p align="center">
  <a href="https://github.com/ZTormDev/QuickSend/releases/latest/download/QuickSend-Windows-Setup.exe"><b>Windows</b></a> ·
  <a href="https://github.com/ZTormDev/QuickSend/releases/latest/download/QuickSend-Linux-x86_64.tar.gz"><b>Linux</b></a> ·
  <a href="https://github.com/ZTormDev/QuickSend/releases/latest/download/QuickSend-Android.apk"><b>Android</b></a>
</p>

<p align="center">
  <img src="docs/img/desktop.png" width="360" alt="QuickSend en el PC">
  &nbsp;&nbsp;
  <img src="docs/img/android.png" width="360" alt="QuickSend en Android">
</p>

## Cómo se usa

- **Del PC al teléfono:** clic derecho en un archivo o carpeta → **Send to Phone**, o arrástralo a la ventana.
  Las fotos y videos aparecen al instante en tu galería.
- **Del teléfono al PC:** **Compartir → QuickSend** desde cualquier app. Se guardan en `Documentos/QuickSend`.

No hay que aceptar nada en el otro lado: una vez emparejados, los archivos simplemente llegan.

## Instalación

Necesitas la app en los dos dispositivos, conectados a la misma red.

**1. En el PC**

- **Windows 10/11:** ejecuta [QuickSend-Windows-Setup.exe](https://github.com/ZTormDev/QuickSend/releases/latest/download/QuickSend-Windows-Setup.exe). Como el instalador no
  tiene una firma comercial, Windows puede mostrar "Windows protegió su PC": pulsa *Más información → Ejecutar de
  todas formas*. También pedirá permiso para agregar el certificado del menú de clic derecho.
- **Linux:** descarga [QuickSend-Linux-x86_64.tar.gz](https://github.com/ZTormDev/QuickSend/releases/latest/download/QuickSend-Linux-x86_64.tar.gz) y ejecuta:

  ```bash
  tar xzf QuickSend-Linux-x86_64.tar.gz && ./QuickSend/install.sh
  ```

  Está pensado para KDE Plasma (el clic derecho funciona en Dolphin) y necesita WebKitGTK 4.1.

**2. En el teléfono** (Android 10 o superior)

Descarga [QuickSend-Android.apk](https://github.com/ZTormDev/QuickSend/releases/latest/download/QuickSend-Android.apk) y ábrelo. Android te pedirá permitir la instalación desde
el navegador.

**3. Emparéjalos**

Pulsa **Pair your phone** en el PC y escanea el código con la app del teléfono. Solo se hace una vez.

> Para que el teléfono pueda enviar cuando quieras, QuickSend tiene que estar abierto en el PC: activa
> *Start when you log in* en los ajustes.

## Privacidad y seguridad

- Los archivos van directamente de un dispositivo al otro, cifrados con TLS 1.3. No hay servidores.
- Cada dispositivo solo acepta archivos del que emparejaste con el código QR.
- El PC no abre puertos, así que no hay que tocar el firewall.
- Cada archivo se verifica al llegar, y nunca se sobrescribe uno que ya tengas.

## ¿Va lento?

La velocidad depende de tu Wi-Fi. Conecta los dos dispositivos a la banda de **5 GHz**, o el PC por cable al router.

## Desarrollo

Rust (QUIC), Tauri + Svelte en el PC y Kotlin + Jetpack Compose en Android. La arquitectura y las instrucciones para
compilar están en [docs/DESARROLLO.md](docs/DESARROLLO.md).

Licencia [MIT](LICENSE).
