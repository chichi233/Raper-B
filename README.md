# 话痨熊 · RaperB

把语音变成可编辑文字的 Windows 桌面听写工具：按下快捷键说话，识别结果直接进入当前应用；也能把中文语音转成英文等目标语言。界面与后台用 Rust 编写，设置窗口基于 Tauri 2，前端资源直接内嵌。

> 说明：本仓库是 RaperB（曾用名“话痨熊”）的 1.0.1 源码。软件本身不内置语音模型与推理引擎，首次使用需要在应用内按显卡选择并下载到本机数据目录；本仓库与 CI 不携带这些二进制。

> **发布状态：** 当前公开的是源码和未签名的 Windows CI 构建，尚未获得 SignPath Foundation 签名，也未发布正式版。正式发布流程见 [发布、签名与 GitHub Actions](#发布签名与-github-actions)。未签名 CI 文件只用于开发测试，请勿当作已通过身份核验的安装包分发。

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

1. SignPath Foundation 申请和准入尚待办理；在此之前，仓库没有可直接安装的正式版。可自行按下方说明从源码构建未签名 MSI 做测试。安装范围是当前用户，无需管理员权限。
2. 启动后打开设置窗口，进入“模型 / 引擎”页面，选择 Lite Q4 或 标准 Q8。应用按本机显卡型号从清单所列上游地址下载推理引擎（audio.cpp v0.9.4）与 GGUF 模型，并校验 SHA-256。
3. 选择麦克风、触发方式与热键（默认 `Ctrl+Shift+F9`），确认悬浮状态可用即可。
4. 需要翻译时，在“翻译”页启用并填写兼容服务地址。默认地址 `http://127.0.0.1:1234/v1/chat/completions` 指向本机；软件也允许配置其他 HTTP(S) 地址，此时待翻译文本会发送到你指定的服务。不要把敏感内容交给不信任的服务。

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

**目标流程：** 公开源码 → GitHub Actions 可复现构建 → SignPath Foundation 人工审批并云端签名 → 验证签名后发布 GitHub Release。**当前阶段：** 云端未签名构建已跑通；正式签名流程的代码已准备，申请、审批和控制台配置尚待完成。

- `push` 到 `main`、推送 `v*` 标签会触发 `.github/workflows/release.yml`；PR 与手动触发只跑构建与测试。
- 构建任务在 GitHub 托管 runner（`windows-latest`）上编译、运行测试，并产出一个**未签名的 MSI**，作为临时的 CI Artifact 保存，供检查构建结果或后续提交签名；它不等同于正式版。获得 SignPath 审批并完成配置后，CI 才会通过官方 `signpath/github-action-submit-signing-request` 提交 MSI，等待签名完成后取回签名文件；仓库不保存任何私有密钥，签名请求使用的提交令牌只以 GitHub Actions Secret 的形式引用。
- 签名使用 `.signpath/artifact-configuration-msi.xml`：SignPath 先签 MSI 内嵌的 `RaperB.exe`，再重打包并签外层 MSI。证书仅托管在 SignPath 的 HSM 中。
- 签名完成后工作流用 `Get-AuthenticodeSignature` 检查 `Status=Valid`，再上传 `.msi` 与对应的 `.sha256` 文件到签名产物。
- 只有推送 `v*` 标签且签名成功时，才会自动创建 GitHub Release，并仅附带：`RaperB-1.0.1-Windows-x64.msi`、`RaperB-1.0.1-Windows-x64.msi.sha256`。

### 当前还缺哪些步骤

以下事项涉及外部审核或账户权限，尚未完成。源码中的入口已经准备，但不代表 SignPath 已批准、已收到请求或已经能签出文件：

1. 核对项目的公开依据和正式发布条件，提交 SignPath Foundation 申请；等待人工审批。申请使用的项目说明、维护者信息和隐私说明见 [申请资料](docs/SIGNPATH-APPLICATION.md)。
2. 获批后登录控制台，以实际批准的配置创建 Project、Origin 和 Signing Policy。Origin 限定为公开仓库 `chichi233/Raper-B` 的构建，策略采用每次发布人工审批；Artifact Configuration 按控制台要求上传 `.signpath/artifact-configuration-msi.xml`。实际项目名、策略和配置标识以控制台返回值为准。
3. 获批后在 GitHub 仓库 `Settings > Secrets and variables > Actions` 创建：
   - Secret：`SIGNPATH_API_TOKEN`（仅授予提交签名请求所需的最小权限）。
   - Variables：`SIGNPATH_ORGANIZATION_ID`、`SIGNPATH_PROJECT_SLUG`、`SIGNPATH_SIGNING_POLICY_SLUG`、`SIGNPATH_ARTIFACT_CONFIG_SLUG`。
4. 先用真实的签名请求验证内嵌可执行文件、外层 MSI、时间戳和 GitHub 下载结果。验证通过后，把对外候选构建的版本号固定，使用同一提交和受保护标签发起签名；在 SignPath 控制台核对来源并人工批准。未配置以上变量时工作流只构建、不签名。

**签名验证方法**（待真正签出后在 Windows 上执行）：

```powershell
Get-AuthenticodeSignature .\RaperB-1.0.1-Windows-x64.msi | Format-List Status, SignerCertificate, TimeStamperCertificate
Get-FileHash .\RaperB-1.0.1-Windows-x64.msi -Algorithm SHA256
# 与下载的同名 .sha256 文件对照
```

预期发布者为 **SignPath Foundation**，并带可信时间戳；签名有效性还要按时戳校验时间和证书链核对。免费证书解决签名身份问题，不代表杀毒软件或 SmartScreen 一定立即放行。

## Code signing policy

**拟采用的免费代码签名政策：** Free code signing provided by SignPath.io, certificate by SignPath Foundation.

此政策是申请目标，非当前已获得的签名服务。申请获批并完成接入后，签名仅面向本仓库维护者构建的 Windows 发行文件；每次实际发布由维护者核对提交、构建来源和待签文件，在 SignPath 控制台人工批准。私钥由 SignPath 的云端环境保管。仅计划签我们的 MSI 与内嵌 `RaperB.exe`，不签运行时下载的上游推理引擎或模型。

- **维护者与职责：** 当前仅公开维护者 [@chichi233](https://github.com/chichi233) 负责源码编写、合并审查与签名批准；新增协作者前先明确对应权限。[贡献指南](CONTRIBUTING.md)要求非维护者通过 Pull Request 提交变更，由维护者审查。维护者启用多重身份验证，不在仓库保存签名令牌。
- **隐私说明：** [PRIVACY.md](docs/PRIVACY.md) 说明本地数据、按需下载和可配置翻译接口。软件不提供自建云服务；用户主动下载资源或配置第三方接口时，对应上游会收到必要的网络请求。
- **下载与来源：** 本页及 [Releases](https://github.com/chichi233/Raper-B/releases) 是正式下载位置；当前无正式签名版。个别新签名可能需要积累信誉，其他网站或个人自行重打包的文件不在签名来源之内。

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
