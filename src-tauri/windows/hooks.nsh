; Up to 2.x the installer shipped agentboard-mcp.exe. Updating does not remove files that are
; no longer bundled, and the old one may still be running (registered in an agent), so delete
; it now or, if locked, on the next reboot.
!macro NSIS_HOOK_PREINSTALL
  Delete /REBOOTOK "$INSTDIR\agentboard-mcp.exe"
  Delete /REBOOTOK "$INSTDIR\agentboard-mcp.exe*.old"
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  Delete /REBOOTOK "$INSTDIR\agentboard-mcp.exe"
  Delete /REBOOTOK "$INSTDIR\agentboard-mcp.exe*.old"
!macroend
