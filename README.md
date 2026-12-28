<p align="center">
  <img src="desktop/app-icon.svg" width="112" alt="">
</p>

<h1 align="center">QuickSend</h1>

<p align="center">
  Move files between your PC and your Android phone in a couple of clicks.<br>
  No cables, no cloud and no accounts: they go straight over your Wi-Fi.
</p>

<p align="center">
  <a href="https://github.com/ZTormDev/QuickSend/releases/latest/download/QuickSend-Windows-Setup.exe"><b>Windows</b></a> ·
  <a href="https://github.com/ZTormDev/QuickSend/releases/latest/download/QuickSend-Linux-x86_64.tar.gz"><b>Linux</b></a> ·
  <a href="https://github.com/ZTormDev/QuickSend/releases/latest/download/QuickSend-Android.apk"><b>Android</b></a>
</p>

<p align="center">
  <img src="docs/img/desktop.png" width="360" alt="QuickSend on the PC">
  &nbsp;&nbsp;
  <img src="docs/img/android.png" width="360" alt="QuickSend on Android">
</p>

## Using it

- **PC to phone:** right-click a file or folder → **Send to Phone**, or drop it on the window. Photos and videos show
  up in your gallery right away.
- **Phone to PC:** **Share → QuickSend** from any app. Files are saved in `Documents/QuickSend`.

There is nothing to accept on the other side: once paired, files simply arrive.

## Installation

You need the app on both devices, connected to the same network.

**1. On your PC**

- **Windows 10/11:** run [QuickSend-Windows-Setup.exe](https://github.com/ZTormDev/QuickSend/releases/latest/download/QuickSend-Windows-Setup.exe). The installer has no
  commercial signature, so Windows may say "Windows protected your PC": click *More info → Run anyway*. It also asks for
  permission to add the certificate used by the right-click menu.
- **Linux:** download [QuickSend-Linux-x86_64.tar.gz](https://github.com/ZTormDev/QuickSend/releases/latest/download/QuickSend-Linux-x86_64.tar.gz) and run:

  ```bash
  tar xzf QuickSend-Linux-x86_64.tar.gz && ./QuickSend/install.sh
  ```

  It is made for KDE Plasma (the right-click menu works in Dolphin) and needs WebKitGTK 4.1.

**2. On your phone** (Android 10 or later)

Download [QuickSend-Android.apk](https://github.com/ZTormDev/QuickSend/releases/latest/download/QuickSend-Android.apk) and open it. Android will ask you to allow installs from your
browser.

**3. Pair them**

Click **Pair your phone** on the PC and scan the code with the phone app. You only do this once.

> QuickSend must be running on the PC for your phone to send files to it: turn on *Start when you log in* in the
> settings.

## Privacy and security

- Files go directly from one device to the other, encrypted with TLS 1.3. There are no servers.
- Each device only accepts files from the one you paired with the QR code.
- The PC opens no ports, so there is no firewall to configure.
- Every file is verified on arrival, and existing files are never overwritten.

## Is it slow?

Speed depends on your Wi-Fi. Connect both devices to the **5 GHz** band, or plug the PC into the router.

## Development

Rust (QUIC), Tauri + Svelte on the PC, and Kotlin + Jetpack Compose on Android. The architecture and build instructions
are in [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).

[MIT](LICENSE) license.
