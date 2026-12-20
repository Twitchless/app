!include "LogicLib.nsh"

!macro _TL_DOWNLOAD URL FILE
  nsExec::ExecToLog `curl.exe -fsSL --max-time 600 -o "${FILE}" "${URL}"`
  Pop $0
  ${If} $0 != "0"
    nsExec::ExecToLog `powershell -NoProfile -Command "$$ProgressPreference='SilentlyContinue'; Invoke-WebRequest -Uri '${URL}' -OutFile '${FILE}' -UseBasicParsing -TimeoutSec 600"`
    Pop $0
  ${EndIf}
  Push $0
!macroend

!macro NSIS_HOOK_PREINSTALL
  DetailPrint "Checking internet connection..."
  !insertmacro _TL_DOWNLOAD "https://github.com/robots.txt" "$PLUGINSDIR\tl-conncheck.txt"
  Pop $0
  Delete "$PLUGINSDIR\tl-conncheck.txt"
  StrCmp $0 "0" tl_conn_ok 0
    MessageBox MB_ICONSTOP|MB_OK \
      "Twitchless cannot be installed while offline.$\r$\n$\r$\nSetup downloads its video engine and stream support from the internet. Please connect to the internet and run the installer again."
    Abort
  tl_conn_ok:
!macroend

!macro NSIS_HOOK_POSTINSTALL
  Delete "$INSTDIR\libmpv-2.dll.new"
  Delete "$INSTDIR\libmpv-2.dll.old"
  Delete "$INSTDIR\.tl-mpv-pending"
  Delete "$INSTDIR\.tl-streamlink-pending"
  RMDir /r "$INSTDIR\streamlink.new"
  RMDir /r "$INSTDIR\streamlink.old"

  DetailPrint "Checking streamlink..."
  nsExec::ExecToLog `powershell -NoProfile -ExecutionPolicy Bypass -File "$INSTDIR\windows\streamlink.ps1" -Archive "$PLUGINSDIR\streamlink.zip" -VersionFile "$PLUGINSDIR\streamlink-version.txt" -ExtractDir "$PLUGINSDIR\sl" -InstalledDir "$INSTDIR\streamlink"`
  Pop $0
  StrCmp $0 "2" tl_sl_present
  StrCmp $0 "0" tl_sl_ready
    MessageBox MB_ICONSTOP|MB_OK \
      "Twitchless could not download streamlink.$\r$\n$\r$\nPlease check your internet connection and run the installer again."
    Abort
  tl_sl_ready:

  DetailPrint "Installing streamlink (this can take a minute)..."
  RMDir /r "$INSTDIR\streamlink"
  Rename "$PLUGINSDIR\sl\streamlink" "$INSTDIR\streamlink"
  IfFileExists "$INSTDIR\streamlink\bin\streamlink.exe" tl_sl_ok 0
  CopyFiles /SILENT "$PLUGINSDIR\sl\streamlink\*.*" "$INSTDIR\streamlink"
  IfFileExists "$INSTDIR\streamlink\bin\streamlink.exe" tl_sl_ok 0
    MessageBox MB_ICONSTOP|MB_OK \
      "Twitchless could not install streamlink.$\r$\n$\r$\nPlease run the installer again."
    Abort
  tl_sl_ok:
  FileOpen $R0 "$PLUGINSDIR\streamlink-version.txt" r
  FileRead $R0 $R1
  FileClose $R0
  FileOpen $R0 "$INSTDIR\streamlink\.tl-version" w
  FileWrite $R0 "$R1"
  FileClose $R0
  tl_sl_present:

  DetailPrint "Downloading video engine..."
  nsExec::ExecToLog `powershell -NoProfile -ExecutionPolicy Bypass -File "$INSTDIR\windows\mpv.ps1" -Archive "$PLUGINSDIR\mpv-dev.7z" -VersionFile "$PLUGINSDIR\mpv-version.txt"`
  Pop $0
  StrCmp $0 "0" TL2_dl_ok 0
    MessageBox MB_ICONEXCLAMATION|MB_OK \
      "Twitchless is installed, but its video engine could not be downloaded.$\r$\n$\r$\nCheck your internet connection, then open Settings > Runtime and choose Install video engine. Playback needs it."
    Goto tl_mpv_done
  TL2_dl_ok:

  DetailPrint "Installing video engine..."
  nsExec::ExecToLog '"$INSTDIR\windows\7zr.exe" e -y "$PLUGINSDIR\mpv-dev.7z" libmpv-2.dll -o"$INSTDIR"'
  Pop $0
  StrCmp $0 "0" tl_mpv_extracted 0
    MessageBox MB_ICONEXCLAMATION|MB_OK \
      "Twitchless is installed, but its video engine could not be unpacked.$\r$\n$\r$\nOpen Settings > Runtime and choose Install video engine. Playback needs it."
    Goto tl_mpv_done
  tl_mpv_extracted:

  IfFileExists "$INSTDIR\libmpv-2.dll" tl_mpv_present 0
    MessageBox MB_ICONEXCLAMATION|MB_OK \
      "Twitchless is installed, but its video engine is missing from the download.$\r$\n$\r$\nOpen Settings > Runtime and choose Install video engine. Playback needs it."
    Goto tl_mpv_done
  tl_mpv_present:

  FileOpen $R0 "$PLUGINSDIR\mpv-version.txt" r
  FileRead $R0 $R1
  FileClose $R0
  ${If} $R1 != ""
    FileOpen $R0 "$INSTDIR\.tl-mpv-version" w
    FileWrite $R0 "$R1"
    FileClose $R0
  ${EndIf}
  tl_mpv_done:

  DetailPrint "Setup complete."
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  IfFileExists "$INSTDIR\streamlink\bin\streamlink.exe" 0 tl_un_sl_done
    MessageBox MB_YESNO|MB_ICONQUESTION \
      "Also remove the bundled streamlink?" \
      IDYES tl_un_sl_yes IDNO tl_un_sl_done
  tl_un_sl_yes:
    DetailPrint "Removing streamlink..."
    RMDir /r "$INSTDIR\streamlink"
  tl_un_sl_done:

  IfFileExists "$INSTDIR\libmpv-2.dll" 0 tl_un_mpv_done
    MessageBox MB_YESNO|MB_ICONQUESTION \
      "Also remove the bundled video engine (libmpv)?" \
      IDYES tl_un_mpv_yes IDNO tl_un_mpv_done
  tl_un_mpv_yes:
    DetailPrint "Removing video engine..."
    Delete "$INSTDIR\libmpv-2.dll"
    RMDir "$INSTDIR"
  tl_un_mpv_done:
!macroend
