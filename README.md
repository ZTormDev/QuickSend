# QuickSend

Clic derecho en cualquier archivo de Windows → **Send to Phone** → aparece en tu teléfono Android.
Sin confirmaciones, sin nube y sin cables. El teléfono solo muestra una notificación de "archivo recibido".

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
- **Windows** (`desktop/`, `shell/`): app de bandeja Tauri 2 + Svelte 5 + Tailwind con efecto Mica.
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

## Estado

- [x] Núcleo QUIC, emparejamiento con QR, envío en paralelo verificado
- [x] App de bandeja de Windows + menú contextual clásico
- [x] Menú contextual moderno de Windows 11 (`IExplorerCommand` + paquete MSIX disperso)
- [x] App Android (receptor en segundo plano, MediaStore, notificaciones, escáner QR)
- [x] Carpetas: se envían como `<nombre> (folder).zip`
- [x] Instalador `.exe`
- [ ] Wi-Fi Direct para más velocidad sin pasar por el router

### Menú de Windows 11 y certificado

Explorer solo muestra en el menú moderno extensiones de apps con identidad de paquete. Por eso
`scripts\win11-menu.ps1 build` empaqueta `win11-menu/package/AppxManifest.xml` y lo firma con un
certificado autofirmado `CN=QuickSend`. Ese certificado se crea en `CurrentUser\My` de la máquina
que compila, y su clave privada no sale de ahí. El instalador lo agrega a
`LocalMachine\TrustedPeople`, lo que muestra un aviso UAC la primera vez, y registra el paquete
apuntando a la carpeta de instalación. El interruptor de la app oculta ambas entradas (clásica y moderna).
