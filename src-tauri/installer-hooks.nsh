; Removes Coldfox's browser registration (written by the app for the current
; user) when Coldfox is uninstalled.
!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegKey HKCU "Software\Clients\StartMenuInternet\Coldfox"
  DeleteRegKey HKCU "Software\Classes\ColdfoxURL"
  DeleteRegKey HKCU "Software\Classes\ColdfoxHTML"
  DeleteRegValue HKCU "Software\RegisteredApplications" "Coldfox"
!macroend
