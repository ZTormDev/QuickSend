; QuickSend installer hooks (Tauri NSIS, per-user install).
; After install: classic right-click entry (HKCU) + Windows 11 modern menu (sparse package,
; one UAC prompt the first time to trust the QuickSend certificate).

!macro NSIS_HOOK_POSTINSTALL
  nsExec::Exec '"$INSTDIR\quicksend-shell.exe" --register'
  nsExec::Exec 'powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File "$INSTDIR\win11-menu.ps1" install -Dir "$INSTDIR" -Msix "$INSTDIR\QuickSendMenu.msix" -Cer "$INSTDIR\QuickSendMenu.cer"'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec 'powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File "$INSTDIR\win11-menu.ps1" uninstall'
  nsExec::Exec '"$INSTDIR\quicksend-shell.exe" --unregister'
!macroend
