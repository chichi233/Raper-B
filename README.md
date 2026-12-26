# 话痨熊 · RaperB

把语音变成可编辑文字的 Windows 桌面听写工具：按下快捷键说话，识别结果进入当前应用；也能把中文语音转成英文等目标语言。界面与后台用 Rust 编写，设置窗口基于 Tauri 2，前端资源直接内嵌。

> **发布状态：** v1.0.1 已在 [GitHub Releases](https://github.com/chichi233/Raper-B/releases/tag/v1.0.1) 发布**未签名**的 Windows x64 安装包和便携版分卷。已有的便携版 ZIP 超过 GitHub 单附件上限，按原始字节拆成三卷；校验值与还原方法见 [下载与文件校验说明](docs/CODE-SIGNING.md)。当前未接入云端代码签名服务；Windows 可能提示发布者未知或显示 SmartScreen 提示。

## 功能

- **本地听写**：按住或切换全局热键录音，松开后由本地推理服务输出文字并输入到当前光标位置。
- **本地翻译**：在设置中配置本地 OpenAI 兼容服务（默认 `http://127.0.0.1:1234/v1/chat/completions`），把中文语音转成英文文本。
- **本地存储**：识别历史与设置保存在当前用户数据目录；历史自动清理，可设置保留 24 小时、7 天或 30 天；其它取值（如永久保留）不自动清理。
- **低打扰界面**：托盘运行，悬浮录音状态胶囊，暗色/亮色外观跟随系统或手动切换。

## 下载和首次使用

1. **安装版**：从 [v1.0.1 Releases](https://github.com/chichi233/Raper-B/releases/tag/v1.0.1) 下载 `RaperB-1.0.1-Windows-x64.msi`。它面向 Windows 10/11 x64，当前用户安装。首次使用时按应用内提示选择推理引擎与模型。
2. **便携版**：同一个 Release 中的三卷 `RaperB-Portable-v1.0.1-win-x64.zip.part.001`、`.002`、`.003` 都要下载，核对后按顺序合并还原原始 ZIP，再解压运行其中 `RaperB.exe`。便携包随附运行组件与模型，原 ZIP 为 5,915,721,058 字节；合并命令与整包 SHA-256 见[校验说明](docs/CODE-SIGNING.md)。
3. 启动后打开设置窗口，检查麦克风、触发方式与热键（默认 `Ctrl+Shift+F9`）。使用安装版时，可在“模型 / 引擎”页面选择 Lite Q4 或标准 Q8，应用会从清单所列上游地址下载对应引擎与 GGUF 模型并校验 SHA-256。
4. 需要翻译时，在“翻译”页启用并填写兼容服务地址。默认地址 `http://127.0.0.1:1234/v1/chat/completions` 指向本机；软件也允许配置其他 HTTP(S) 地址，此时待翻译文本会发送到你指定的服务。使用外部地址前请先了解该服务的规则。

## 支持的平台

- Windows 10/11 x64（开发与发布构建的目标平台）。
- 需要 WebView2 运行时（Windows 11 自带；Windows 10 可从微软官方安装；便携包随附固定版本运行时）。
- 音频设备、全局热键、悬浮窗等桌面集成功能基于 Windows API，其他系统不在当前发布范围内。

## 从源码构建

### 开发环境

- Windows 10/11 x64，Visual Studio 2022 Build Tools（含“使用 C++ 的桌面开发”）。
- Rust stable（带 `rustfmt`、`clippy`，见 `rust-toolchain.toml`），目标 `x86_64-pc-windows-msvc`。
- [可选] WiX Toolset 3.14.1，仅构建 MSI 安装包时需要；脚本在缺失时会从官方 release 下载到 `%TEMP%` 并校验哈希。
- [可选] Inno Setup 6，仅本地构建 EXE 安装包时需要。
- Node.js **不需要**：前端为静态文件，已经随仓库提供。Tauri 通过 Cargo 编译。

### 常用命令

```powershell
# 运行全部测试（首次编译需要几分钟）
cargo test --workspace --locked

# 只编译主程序与核心进程
cargo build --release --target x86_64-pc-windows-msvc -p hlz-desktop -p hlz-core

# 构建未签名的 x64 MSI 到 out\ci-msi-unsigned\，用于检查构建结果（CI 也使用此入口）
powershell -NoProfile -ExecutionPolicy Bypass -File pack\build_msi.ps1 -Version 1.0.1 -UnsignedForCI

# 构建未签名的 x64 EXE 安装包与内部可执行文件到 out\ci-unsigned\
powershell -NoProfile -ExecutionPolicy Bypass -File pack\build.ps1 -Arch x64 -UnsignedForCI

# 可选：使用自己提供的本地证书构建带签名的 EXE（不参与 CI 或本仓库发布）
#   RAPERB_SIGN_PFX / RAPERB_SIGN_PFX_PASSWORD 或 RAPERB_SIGN_THUMBPRINT
powershell -NoProfile -ExecutionPolicy Bypass -File pack\build.ps1 -Arch x64

# 便携版（需自行准备 GGUF 模型与引擎压缩包，体积大，不入库）
python pack\package_portable.py --help
```

构建产物统一写到仓库内已忽略的 `tmp/` 或 `out/`。`-UnsignedForCI` 生成的包**不带数字签名**，只用于本地检查或 CI Artifact，不随推送标签自动发布。仓库不保存任何私钥、证书或 `.pfx`；`pack/sign.ps1` 只为自行签名的场景提供本地工具，发布者身份与信任链取决于调用者提供的证书。

## GitHub Actions 与发布

- `.github/workflows/release.yml` 在 `push` 到 `main`、推送 `v*` 标签、Pull Request 或手动触发时运行：在托管 `windows-latest` 运行器上编译、执行 `cargo test --workspace --locked`，并生成未签名的 MSI 供检查。
- 该 workflow 不调用云端签名，不需要 SignPath Token，也不会在打标签时自动创建、更新或覆盖 GitHub Release。CI 的未签名 Artifact 保留 7 天，与 Release 附件是两个不同的下载位置。
- 当前 v1.0.1 Release 的 MSI 与便携版分卷由维护者核对后手工发布，并附带 SHA-256 清单；没有声称由该标签触发的 CI 重新构建。后续版本应先确认测试和产物来源，再按相同方式附上可核对的校验值。
- 发布源码不需要把私钥交给 CI；当前发布物不带 Authenticode 签名，未接入云端代码签名服务。详细状态见 [CODE-SIGNING.md](docs/CODE-SIGNING.md)。

## 项目结构

| 路径 | 作用 |
| --- | --- |
| `apps/hlz-app/` | 桌面设置窗口（Tauri 2）、托盘、全局热键、界面静态资源。 |
| `crates/hlz-core/` | 听写状态机、引擎进程管理、翻译、资源清单校验。 |
| `crates/hlz-engine/` | 本地推理 HTTP 客户端与回环地址校验。 |
| `crates/hlz-platform/` | 录音、键盘注入、GPU 识别、桌面窗口等 Windows 集成。 |
| `crates/hlz-text/` | 文本规范化、替换词典、去重与旧版行为对照测试。 |
| `crates/hlz-storage/` | 设置与历史记录的本地持久化。 |
| `crates/hlz-pill/` | 悬浮录音状态胶囊。 |
| `crates/hlz-types/` | 共享数据类型与序列化。 |
| `pack/` | MSI / EXE / 便携版打包脚本，以及生成的 MSI 输入（`msi/`、`hlz.iss`）。 |
| `resources/manifest.json` | 运行时下载的推理引擎与模型清单（版本、大小、SHA-256、上游地址）。 |
| `.github/workflows/release.yml` | GitHub Actions 测试与未签名 MSI 构建。 |

## 第三方组件与开源许可

- 本项目**源码许可证**为 [Apache License 2.0](LICENSE)，Copyright 2026 RaperB contributors。
- **推理引擎**：`audio.cpp` v0.9.4（`0xShug0/audio.cpp`，Apache-2.0），是独立上游组件；源码仓库不附带该引擎，安装版可由应用按需下载，现有便携包随包提供相应引擎文件。
- **语音模型**：Confucius4 R2T2 的 GGUF 量化权重来自 `Nairod785/Confucius4-R2T2-Q4_K_M-GGUF` 与 `davidxifeng/Confucius4-R2T2-gguf`；模型权重适用网易有道模型使用许可（**非**本项目的 Apache-2.0）。仓库不跟踪模型文件；安装版可由应用按需下载，便携包随附所用模型。
- **界面字体**：得意黑 Smiley Sans v1.1.1，SIL Open Font License 1.1，版权归 atelierAnchor。
- **安装包运行时**：Windows 11 自带 WebView2；Windows 10 可按微软官方方式安装 WebView2 Evergreen Runtime。便携包随附固定版本运行时。

本仓库中不含任何私钥、证书或 API Token。

## 常见问题

- **首次启动没有引擎/模型（安装版）**：进入设置页按显卡下载推荐的推理后端，并选择 Lite Q4（约 1.1 GB）或 Q8（约 2.3 GB）模型；下载后应用校验 SHA-256。使用带运行组件的便携包时无需另行安装这些组件。
- **下载便携版时只看到一个或两个分卷**：GitHub Release 将三个 `.part.*` 文件分别列出，全部下载并核对后才能还原原 ZIP。三卷不能分别解压。
- **Windows 提示未知发布者**：v1.0.1 附件未做 Authenticode 代码签名。请按 [校验说明](docs/CODE-SIGNING.md) 核对 SHA-256 并确认来源。
- **`pack/build_msi.ps1` 下载 WiX 失败**：可从官方 release 手工下载后通过 `-WixBin <bin 目录>` 或 `HLZ_WIX_BIN` 指定。
- **模型下载很慢**：清单默认使用 Hugging Face 镜像地址（见 `resources/manifest.json`），可自行修改为其他可信镜像。

## 许可证

本项目以 Apache License 2.0 发布，详见 [LICENSE](LICENSE)。
