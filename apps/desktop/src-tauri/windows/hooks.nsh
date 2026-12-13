; Kaldırırken Dosya Gezgini'ndeki "RustSync: Sürüm geçmişi" sağ tık menüsünü de temizle.
; (Uygulama her açılışta bu anahtarı kendisi yazıyor, kurulumda bir şey yapmaya gerek yok.)
!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegKey HKCU "Software\Classes\*\shell\RustSync.Gecmis"
!macroend
