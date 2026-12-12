; Updates install over the previous version without removing its files. ggml
; loads every CPU backend it finds in backends\cpu, so a DLL that a release
; dropped must not stay behind, and the legal folder must match this release.
; Both folders hold only bundled files, never user data.
!macro NSIS_HOOK_PREINSTALL
  ; The DLLs of a running isoboard cannot be deleted.
  !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
  RMDir /r "$INSTDIR\backends"
  RMDir /r "$INSTDIR\legal"
!macroend
