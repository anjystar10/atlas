{
  "targets": [{
    "target_name": "atlas_hand",
    "sources": ["hand.c"],
    "defines": ["NAPI_VERSION=8", "UNICODE", "_UNICODE", "WINVER=0x0A00", "_WIN32_WINNT=0x0A00"],
    "libraries": ["user32.lib"],
    "msvs_settings": { "VCCLCompilerTool": { "WarningLevel": 4, "Optimization": 2 } }
  }]
}
