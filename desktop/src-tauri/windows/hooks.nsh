; QuickSend installer hooks (Tauri NSIS, per-user install).
; After install: Windows 11 modern menu (sparse package; one UAC prompt the first time to trust
; the QuickSend certificate), then the classic entry only where the modern one is unavailable.

!macro NSIS_HOOK_POSTINSTALL
  nsExec::Exec 'powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File "$INSTDIR\win11-menu.ps1" install -Dir "$INSTDIR" -Msix "$INSTDIR\QuickSendMenu.msix" -Cer "$INSTDIR\QuickSendMenu.cer"'
  ; After the package: --register skips the classic verbs when the modern menu is present.
  nsExec::Exec '"$INSTDIR\quicksend-shell.exe" --register'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec 'powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File "$INSTDIR\win11-menu.ps1" uninstall'
  nsExec::Exec '"$INSTDIR\quicksend-shell.exe" --unregister'
!macroend
