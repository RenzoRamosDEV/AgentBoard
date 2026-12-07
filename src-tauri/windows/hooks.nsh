!include LogicLib.nsh

; Claude Code keeps agentboard-mcp.exe running as an MCP server, so Windows locks it and
; File cannot overwrite it. A running exe can still be renamed, so move it aside first.
!macro NSIS_HOOK_PREINSTALL
  Delete "$INSTDIR\agentboard-mcp.exe*.old"
  ${If} ${FileExists} "$INSTDIR\agentboard-mcp.exe"
    ${If} ${FileExists} "$INSTDIR\agentboard-mcp.exe.old"
      ; The copy set aside by a previous update is still running.
      Push $0
      System::Call "kernel32::GetTickCount() i .r0"
      Rename "$INSTDIR\agentboard-mcp.exe.old" "$INSTDIR\agentboard-mcp.exe.$0.old"
      Delete /REBOOTOK "$INSTDIR\agentboard-mcp.exe.$0.old"
      Pop $0
    ${EndIf}
    Rename "$INSTDIR\agentboard-mcp.exe" "$INSTDIR\agentboard-mcp.exe.old"
    Delete /REBOOTOK "$INSTDIR\agentboard-mcp.exe.old"
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  Delete /REBOOTOK "$INSTDIR\agentboard-mcp.exe"
  Delete /REBOOTOK "$INSTDIR\agentboard-mcp.exe*.old"
!macroend
