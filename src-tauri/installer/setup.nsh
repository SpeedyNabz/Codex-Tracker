!macro NSIS_HOOK_PREINSTALL
  DetailPrint "Installing Codex Tracker for this Windows user."
!macroend

!macro NSIS_HOOK_POSTINSTALL
  DetailPrint "Open Codex Tracker from the Start menu. Start at login is available in Settings."
!macroend
