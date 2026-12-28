# Desarrollo de QuickSend

## Cómo funciona

```
Explorer ──► quicksend-shell.exe ──(named pipe, ~20 ms)──► QuickSend.exe (bandeja)
                                                             │  QUIC + TLS 1.3, certificados fijados
                                                             ▼
                                              Android: servicio en segundo plano (Rust)
                                              → MediaStore (Galería / Descargas) → notificación
```

- **Núcleo en Rust** (`core/`): QUIC (`quinn`) con BBR, ventanas de flujo grandes, varios archivos en
  paralelo (un stream por archivo), lectura y escritura de disco en hilos aparte, verificación BLAKE3.
- **Seguridad**: cada dispositivo tiene un certificado autofirmado. Al emparejar se fija la huella del
  certificado en los dos lados (TLS mutuo), así que el teléfono solo acepta archivos del PC emparejado.
  El token del QR nunca viaja por la red: el teléfono demuestra que lo vio con un HMAC.
- **Descubrimiento**: el teléfono se anuncia por mDNS (`_quicksend._udp`) con su huella. El PC prueba
  primero la última IP conocida y, si falla, lo busca por mDNS. **El PC nunca abre puertos.**
- **Del teléfono al PC**: los archivos viajan por la conexión que abrió el PC. Si no hay ninguna, el teléfono
  "toca el timbre": se anuncia un momento por mDNS como `_quicksend-tx._udp` y el PC, al verlo, se conecta.
  Cualquiera en la red puede tocar el timbre, pero el PC solo se conecta al certificado emparejado.
  QuickSend tiene que estar abierto en el PC (activa *Start when you log in*).
- **Windows** (`desktop/`, `shell/`): app de bandeja Tauri 2 + Svelte 5 + Tailwind.
  `quicksend-shell.exe` es el ejecutable que lanza el menú contextual: le pasa el archivo a la app de
  bandeja y, si esta no está abierta, lo envía él mismo. Solo muestra algo si hay un error.
- **Android** (`android/`, `ffi/`): Kotlin + Jetpack Compose + Material 3. Un servicio en primer plano
  ejecuta el receptor en Rust (puente con UniFFI). Escribe en MediaStore, así que las fotos y videos
  aparecen en la galería al instante, y por lo tanto en Instagram, WhatsApp, etc.

## Estructura

| Carpeta | Contenido |
|---|---|
| `core/` | Protocolo, transporte QUIC, emparejamiento, emisor y receptor (con test e2e) |
| `shell/` | `quicksend-shell.exe` + registro del menú contextual clásico (HKCU, sin admin) |
| `win11-menu/` | DLL `IExplorerCommand` + paquete MSIX disperso para el menú moderno de Windows 11 |
| `desktop/` | App de bandeja Tauri (Rust en `src-tauri/`, UI Svelte en `src/`) |
| `ffi/` | API para Kotlin (UniFFI) |
| `android/` | App Android |
| `tools/fake-phone/` | "Teléfono" de escritorio para probar sin Android |

## Linux

```bash
./scripts/install-linux.sh              # compila e instala para tu usuario, sin root (repetir para actualizar)
./scripts/install-linux.sh --uninstall
./scripts/build-linux.sh                # solo el paquete: target/linux/QuickSend-Linux-x86_64.tar.gz
```

Requisitos: Rust, Node.js y `webkit2gtk-4.1`. `packaging/linux/install.sh` agrega **Enviar al teléfono** al clic
derecho de Dolphin (service menu de KDE) y la app al menú de aplicaciones. La bandeja usa StatusNotifierItem y
`quicksend-shell` habla con la app por un socket Unix en `$XDG_RUNTIME_DIR`. Los datos están en
`~/.local/share/quicksend`.

## Compilar la app Android en Linux

```bash
cargo install cargo-ndk
./scripts/build-android.sh    # necesita JDK 17 y el SDK con platform 35, build-tools 34 y NDK
```

Sin más, el APK se firma con la clave de depuración de tu máquina: se instala, pero no puede actualizar uno
firmado con otra clave (hay que desinstalarlo antes y volver a emparejar).

El logo está en `desktop/app-icon.svg` (`npx tauri icon app-icon.svg` regenera los iconos de escritorio) y en
`android/app/src/main/res/drawable/ic_launcher_foreground.xml`.

## Desarrollo

Requisitos: Rust, Node.js, y para Android, Android Studio con el **NDK**.

```powershell
# Tests del núcleo (empareja y envía 200 MB por loopback)
cargo test -p quicksend-core --release

# App de escritorio con recarga en caliente
.\scripts\dev-windows.ps1

# Instalador de Windows (NSIS, por usuario) -> target\release\bundle\nsis\QuickSend_<ver>_x64-setup.exe
.\scripts\build-windows.ps1

# Librería Rust para Android + bindings Kotlin + APK
.\scripts\build-android.ps1
```

### Probar sin teléfono

```powershell
cargo run -p quicksend-fake-phone -- --out C:\temp\recibidos --pair "<link copiado con 'Copy link' en la app>"
```

## Publicar una versión

1. Sube el número de versión en `Cargo.toml`, `desktop/package.json`, `desktop/src-tauri/tauri.conf.json`,
   `win11-menu/package/AppxManifest.xml` y `android/app/build.gradle.kts` (ahí también `versionCode`).
2. `git tag v0.3.0 && git push origin master v0.3.0`

`.github/workflows/release.yml` compila Windows, Linux y Android y publica la release con las descargas. El APK se
firma con la clave guardada en los secretos `ANDROID_KEYSTORE_BASE64` y `ANDROID_KEYSTORE_PASSWORD`. Esa clave es
irreemplazable: sin ella, quienes ya tengan la app no podrán actualizarla.

## Menú de Windows 11 y certificado

Explorer solo muestra en el menú moderno extensiones de apps con identidad de paquete. Por eso
`scripts\win11-menu.ps1 build` empaqueta `win11-menu/package/AppxManifest.xml` y lo firma con un
certificado autofirmado `CN=QuickSend`. Ese certificado se crea en `CurrentUser\My` de la máquina
que compila, y su clave privada no sale de ahí. El instalador lo agrega a
`LocalMachine\TrustedPeople`, lo que muestra un aviso UAC la primera vez, y registra el paquete
apuntando a la carpeta de instalación. El interruptor de la app oculta ambas entradas (clásica y moderna).
