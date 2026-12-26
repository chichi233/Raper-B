# pack/redist

可选目录：仅当你希望生成的 Inno Setup 安装包在缺少 WebView2 时带上“微软官方在线安装引导器”时才使用。

- 文件名：`MicrosoftEdgeWebView2Setup.exe`
- 来源：微软官方 Evergreen Bootstrapper 页面（https://developer.microsoft.com/microsoft-edge/webview2/）
- 二进制本身不入库（见仓库根 `.gitignore` 的 `pack/redist/*.exe`）。
- 即使放入，它也不会被打包进默认安装包，也不会提交给 SignPath；只有本地给 `pack/build.ps1` 传 `-WebView2Bootstrapper <路径>`（或设置环境变量 `HLZ_WEBVIEW2_BOOTSTRAPPER`）时，Inno Setup 才会把它临时带进安装包并在目标机静默运行。正式 CI 安装包只包含由公开源码构建出的程序。
