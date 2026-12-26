# pack/redist

Optional directory: use it only if you want the generated Inno Setup installer to include Microsoft's official online installer bootstrapper when WebView2 is missing.

- Filename: `MicrosoftEdgeWebView2Setup.exe`
- Source: Microsoft's official Evergreen Bootstrapper page (https://developer.microsoft.com/microsoft-edge/webview2/)
- The binary itself is not committed to the repository (see `pack/redist/*.exe` in the root `.gitignore`).
- Even when present, it is not included in the default installer. Only when you pass `-WebView2Bootstrapper <path>` to `pack/build.ps1` locally (or set the `HLZ_WEBVIEW2_BOOTSTRAPPER` environment variable) does Inno Setup temporarily include it in the installer and run it silently on the target machine. The CI MSI build includes only programs built from the public source code.
