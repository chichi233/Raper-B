# 话痨熊 · RaperB

把语音变成可编辑文字的 Windows 桌面听写工具：按下快捷键说话，识别结果直接进入当前应用；也能把中文语音转成英文等目标语言。界面与后台用 Rust 编写，设置窗口基于 Tauri 2，前端资源直接内嵌。

> 说明：本仓库是 RaperB（曾用名“话痨熊”）的 1.0.1 源码。软件本身不内置语音模型与推理引擎，首次使用需要在应用内按显卡选择并下载到本机数据目录；本仓库与 CI 不携带这些二进制。

## 功能

- **本地听写**：按住或切换全局热键录音，松开后由本地推理服务输出文字并输入到当前光标位置。
- **本地翻译**：在设置中配置本地 OpenAI 兼容服务（默认 `http://127.0.0.1:1234/v1/chat/completions`），把中文语音转成英文文本。
- **本地存储**：识别历史与设置保存在当前用户数据目录；历史自动清理，可设置保留 24 小时、7 天或 30 天；其它取值（如永久保留）不自动清理。
- **低打扰界面**：托盘运行，悬浮录音状态胶囊，暗色/亮色外观跟随系统或手动切换。

## 支持的平台

- Windows 10/11 x64（开发与发布构建的目标平台）。
- 需要 WebView2 运行时（Windows 11 自带；Windows 10 可从微软官方安装）。
- 音频设备、全局热键、悬浮窗等桌面集成功能基于 Windows API，其它系统不在当前发布范围内。

## 运行与首次配置

1. 从 GitHub Releases 下载已签名的 `RaperB-<版本>-Windows-x64.msi`，或在源码目录运行安装包。安装范围是当前用户，无需管理员权限。
2. 启动后打开设置窗口，进入“模型 / 引擎”页面，选择 Lite Q4 或 标准 Q8。应用按本机显卡型号从清单所列上游地址下载推理引擎（audio.cpp v0.9.4）与 GGUF 模型，并校验 SHA-256。
3. 选择麦克风、触发方式与热键（默认 `Ctrl+Shift+F9`），确认悬浮状态可用即可。
4. 需要翻译时，在“翻译”页启用并填写本地兼容服务地址；本软件只访问本机回环地址，不会上传你的语音或文本。

## 从源码构建

### 开发环境

- Windows 10/11 x64，Visual Studio 2022 Build Tools（含“使用 C++ 的桌面开发”）。
- Rust stable（带 `rustfmt`、`clippy`，见 `rust-toolchain.toml`），目标 `x86_64-pc-windows-msvc`。
- [可选] WiX Toolset 3.14.1，仅构建 MSI 安装包时需要；脚本在缺失时会从官方 release 下载到 `%TEMP%` 并校验哈希。
- [可选] Inno Setup 6，仅构建 EXE 安装包时需要。
- Node.js **不需要**：前端为静态文件，已经随仓库提供。Tauri 通过 Cargo 编译。

### 常用命令

```powershell
# 运行全部测试（首次编译需要几分钟）
cargo test --workspace --locked

# 只编译主程序与核心进程
cargo build --release --target x86_64-pc-windows-msvc -p hlz-desktop -p hlz-core

# 构建未签名的 x64 MSI 到 out\ci-msi-unsigned\
powershell -NoProfile -ExecutionPolicy Bypass -File pack\build_msi.ps1 -Version 1.0.1 -UnsignedForSignPath

# 构建未签名的 x64 EXE 安装包与内部可执行文件到 out\ci-unsigned\
powershell -NoProfile -ExecutionPolicy Bypass -File pack\build.ps1 -Arch x64 -UnsignedForCI

# 本地带证书的正式 EXE 打包（证书只能来自环境变量，见 pack/sign.ps1）
#   RAPERB_SIGN_PFX / RAPERB_SIGN_PFX_PASSWORD 或 RAPERB_SIGN_THUMBPRINT
powershell -NoProfile -ExecutionPolicy Bypass -File pack\build.ps1 -Arch x64

# 便携版（需自行准备 GGUF 模型与引擎压缩包，体积大，不入库）
python pack\package_portable.py --help
```

构建产物统一写到仓库内已忽略的 `tmp/` 或 `out/`。`-UnsignedForCI` 与 `-UnsignedForSignPath` 生成的包**不带数字签名**，只用于 CI 交给 SignPath，禁止作为正式发布物。 [pack/sign.ps1](pack/sign.ps1) 只读取你本机环境变量里的证书，用于私钥自持场景；开源仓库不保存任何私钥或 `.pfx`。

## 发布、签名与 GitHub Actions

正式发布走 GitHub Actions 云端构建与 SignPath Foundation 开源签名：

- `push` 到 `main`、推送 `v*` 标签会触发 `.github/workflows/release.yml`；PR 与手动触发只跑构建与测试。
- 构建任务在 GitHub 托管 runner（`windows-latest`）上编译、运行测试，并产出一个**未签名的 MSI**。CI 通过官方 `signpath/github-action-submit-signing-request` 提交 MSI，等待签名完成后取回签名文件；仓库不保存任何私有密钥，签名请求使用的提交令牌只以 GitHub Actions Secret 的形式引用。
- 签名使用 `.signpath/artifact-configuration-msi.xml`：SignPath 先签 MSI 内嵌的 `RaperB.exe`，再重打包并签外层 MSI。证书仅托管在 SignPath 的 HSM 中。
- 签名完成后工作流用 `Get-AuthenticodeSignature` 检查 `Status=Valid`，再上传 `.msi` 与对应的 `.sha256` 文件到签名产物。
- 只有推送 `v*` 标签且签名成功时，才会自动创建 GitHub Release，并仅附带：`RaperB-1.0.1-Windows-x64.msi`、`RaperB-1.0.1-Windows-x64.msi.sha256`。

### 首次接入 SignPath 前要做的事

这些属于 GitHub 仓库和 SignPath 控制台的人工配置，源码已准备好对应入口：

1. 在 SignPath Foundation 官网提交项目申请（公开仓库、OSI 许可证、用途说明），获批后登录控制台创建 Project。
2. 在 SignPath 控制台配置 Origin（绑定 GitHub 仓库与本仓库的 `release.yml`）和 Signing Policy（按需选择人工 Approve），上传 `.signpath/artifact-configuration-msi.xml` 作为 Artifact Configuration。
3. 在 GitHub 仓库 `Settings > Secrets and variables > Actions` 创建：
   - Secret：`SIGNPATH_API_TOKEN`（仅授予提交签名请求所需的最小权限）。
   - Variables：`SIGNPATH_ORGANIZATION_ID`、`SIGNPATH_PROJECT_SLUG`、`SIGNPATH_SIGNING_POLICY_SLUG`、`SIGNPATH_ARTIFACT_CONFIG_SLUG`。
4. 发版前把版本号改为新版本（修改 `Cargo.toml` 的 workspace version 及打包脚本参数），推送 `v新版本号` 标签；在 SignPath 控制台批准待签名请求。未配置以上变量时工作流只构建、不签名。

签名后的 MSI 可以这样验证：

```powershell
Get-AuthenticodeSignature .\RaperB-1.0.1-Windows-x64.msi | Format-List Status, SignerCertificate, TimeStamperCertificate
Get-FileHash .\RaperB-1.0.1-Windows-x64.msi -Algorithm SHA256
# 与下载的同名 .sha256 文件对照
```

Windows 资源管理器的“属性 → 数字签名”应显示发布者为 **SignPath Foundation**，并带 RFC 3161 时间戳；首次发布的新证书仍可能需要一段时间积累 SmartScreen 信誉。

## Code signing policy

Free code signing provided by SignPath.io, certificate by SignPath Foundation.

签名请求只由公开仓库的 `v*` 标签或满足条件的 `main` 构建发起。采用人工审批策略时，维护者在 SignPath 控制台核对构建来源后批准；私钥由 SignPath 的云端签名环境托管。签回的 MSI 与其内嵌的 `RaperB.exe` 均应通过 Authenticode 验证。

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
| `.signpath/` | SignPath Artifact Configuration（MSI 与备选的 EXE 安装包）。 |
| `.github/workflows/release.yml` | GitHub Actions 构建、测试、SignPath 签名与 Release 发布。 |

## 第三方组件与开源许可

- 本项目**源码许可证**为 [Apache License 2.0](LICENSE)，Copyright 2026 RaperB contributors。
- **推理引擎**：`audio.cpp` v0.9.4（`0xShug0/audio.cpp`，Apache-2.0），运行时从上游 GitHub release 按需下载，不包含在本仓库或签名安装包中。
- **语音模型**：Confucius4 R2T2 的 GGUF 量化权重来自 `Nairod785/Confucius4-R2T2-Q4_K_M-GGUF` 与 `davidxifeng/Confucius4-R2T2-gguf`；模型权重适用网易有道模型使用许可（**非**本项目的 Apache-2.0），仅在运行时由应用按需下载，本仓库不附带模型文件。
- **界面字体**：得意黑 Smiley Sans v1.1.1，SIL Open Font License 1.1，版权归 atelierAnchor。
- **安装包运行时**：Windows 11 自带 WebView2；Windows 10 可按微软官方方式安装 WebView2 Evergreen Runtime。安装脚本不默认内嵌任何第三方可执行引导器。

本仓库中不含任何私钥、证书或 API Token。

## 常见问题

- **首次启动没有引擎/模型**：这是预期行为。进入设置页按显卡下载推荐的推理后端，并选择 Lite Q4（约 1.1 GB）或 Q8（约 2.3 GB）模型；下载后应用校验 SHA-256。
- **安装时提示需要 WebView2**：安装微软官方的 WebView2 Evergreen Runtime，或使用带 WebView2 的 Windows 11。
- **`pack/build_msi.ps1` 下载 WiX 失败**：可从官方 release 手工下载后通过 `-WixBin <bin 目录>` 或 `HLZ_WIX_BIN` 指定。
- **模型下载很慢**：清单默认使用 Hugging Face 镜像地址（见 `resources/manifest.json`），可自行修改为其它可信镜像。

## 许可证

本项目以 Apache License 2.0 发布，详见 [LICENSE](LICENSE)。
