# QuickSend development

## How it works

```
Explorer / Dolphin ──► quicksend-shell ──(named pipe / Unix socket)──► QuickSend (tray app)
                                                                         │  QUIC + TLS 1.3, pinned certificates
                                                                         ▼
                                                          Android: background service (Rust)
                                                          → MediaStore (Gallery / Downloads) → notification
```

- **Rust core** (`core/`): QUIC (`quinn`) with BBR, large flow-control windows, several files in parallel (one stream
  per file), disk reads and writes on separate threads, BLAKE3 verification.
- **Security**: each device has a self-signed certificate. Pairing pins the certificate fingerprint on both sides
  (mutual TLS), so each device only accepts files from the one it was paired with. The QR token never travels over the
  network: the phone proves it saw the code with an HMAC.
- **Discovery**: the phone advertises itself over mDNS (`_quicksend._udp`) with its fingerprint. The PC first tries the
  last known IP address and falls back to mDNS. **The PC never opens ports.**
- **Phone to PC**: files travel over the connection the PC opened. If there is none, the phone "rings": it advertises
  `_quicksend-tx._udp` over mDNS for a moment, and the PC connects when it sees it. Anyone on the network can ring, but
  the PC only connects to the paired certificate. QuickSend must be running on the PC (turn on *Start when you log in*).
- **Desktop** (`desktop/`, `shell/`): Tauri 2 + Svelte 5 + Tailwind tray app. `quicksend-shell` is what the context
  menu launches: it hands the file to the tray app, or sends it itself if the app is not running. It only shows
  something when there is an error.
- **Android** (`android/`, `ffi/`): Kotlin + Jetpack Compose + Material 3. A foreground service runs the Rust node
  (bridged with UniFFI). It writes to MediaStore, so photos and videos show up in the gallery right away.

## Layout

| Folder | Contents |
|---|---|
| `core/` | Protocol, QUIC transport, pairing, sender and receiver (with end-to-end tests) |
| `shell/` | `quicksend-shell` + context menu registration (Windows registry, KDE service menu) |
| `win11-menu/` | `IExplorerCommand` DLL + sparse MSIX package for the modern Windows 11 menu |
| `desktop/` | Tauri tray app (Rust in `src-tauri/`, Svelte UI in `src/`) |
| `ffi/` | Kotlin API (UniFFI) |
| `android/` | Android app |
| `packaging/linux/` | Installer shipped in the Linux package |
| `tools/fake-phone/` | Desktop "phone" for testing without Android |

## Tests

```bash
cargo test -p quicksend-core --all-features --release   # pairs and sends files both ways over loopback
```

To try the desktop app without a phone, pair it with the fake one:

```bash
cargo run -p quicksend-fake-phone -- --out received --pair "<link copied with 'Copy link' in the app>"
cargo run -p quicksend-fake-phone -- --out received --send photo.jpg   # phone to PC
```

## Linux

```bash
./scripts/install-linux.sh              # build and install for your user, no root (run again to update)
./scripts/install-linux.sh --uninstall
./scripts/build-linux.sh                # only the package: target/linux/QuickSend-Linux-x86_64.tar.gz
```

Requires Rust, Node.js and `webkit2gtk-4.1`. The installer adds **Send to Phone** to Dolphin's context menu (a KDE
service menu) and QuickSend to the app menu. The tray icon uses StatusNotifierItem. Data is stored in
`~/.local/share/quicksend`.

## Windows

Requires Rust, Node.js and the Windows 10/11 SDK.

```powershell
.\scripts\dev-windows.ps1     # desktop app with hot reload
.\scripts\build-windows.ps1   # installer (NSIS, per user) in target\release\bundle\nsis\
```

### Windows 11 menu and certificate

Explorer only shows extensions from apps with package identity in the modern menu. That is why
`scripts\win11-menu.ps1 build` packages `win11-menu/package/AppxManifest.xml` and signs it with a self-signed
`CN=QuickSend` certificate. The certificate is created in `CurrentUser\My` on the machine that builds, and its private
key never leaves it. The installer adds the certificate to `LocalMachine\TrustedPeople`, which shows a UAC prompt the
first time, and registers the package pointing at the install folder. The switch in the app hides both the classic and
the modern entries.

## Android

Requires JDK 17, rustup, `cargo install cargo-ndk`, and the Android SDK with platform 35, build-tools 34 and the NDK.

```bash
./scripts/build-android.sh     # Linux: Rust library + Kotlin bindings + APK
```

```powershell
.\scripts\build-android.ps1    # Windows
```

By default the APK is signed with your machine's debug key: it installs, but it cannot update one signed with another
key (uninstall that one first, then pair again).

## Icon

The source is `desktop/app-icon.svg`. `npx tauri icon app-icon.svg` (in `desktop/`) regenerates the desktop icons; the
Android one is `android/app/src/main/res/drawable/ic_launcher_foreground.xml`.

## Publishing a version

1. Bump the version in `Cargo.toml`, `desktop/package.json`, `desktop/src-tauri/tauri.conf.json`,
   `win11-menu/package/AppxManifest.xml` and `android/app/build.gradle.kts` (there, `versionCode` too).
2. `git tag v0.3.0 && git push origin master v0.3.0`

`.github/workflows/release.yml` builds Windows, Linux and Android and publishes the release with the downloads. The APK
is signed with the key stored in the `ANDROID_KEYSTORE_BASE64` and `ANDROID_KEYSTORE_PASSWORD` secrets. That key cannot
be replaced: without it, people who already have the app would not be able to update it.
