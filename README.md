# RapBear

**简体中文** | [English](README.en.md)

**打字像说唱一样快。**

RapBear 是一款本地语音输入软件：你开口说话，它在当前窗口写字。

RapBear 是一款 Windows 桌面语音输入工具。按一下快捷键开始说话，再按一下结束，识别的文字就写进当前窗口；也可以按住说话，松开上字。语音识别在本机完成，不上传录音；还提供听写历史、自定义词典、可选翻译和三种界面外观。

## 看图认识 RapBear

这些是实拍。每张图介绍的是屏幕上这一页，不是把你的电脑设置成和图上一样。

### 常规：让文字写进你正在用的软件

![RapBear 常规页浅色实拍，快捷键为左 Ctrl，图上选的是点按和长句输出](docs/assets/general-light-live.jpg)

图上「听写」区把这件小事说得很清楚：先定快捷键，再说怎么开口、说完怎么上字。**点一下开始，再点一下结束**，或者**按住说话、松开结束**。图里的**短句、长句**是两种把文字送进当前窗口的方式，不是让你给软件写指令。下面的声音设置可以打开录音提示条、调整它的底部边距，也能在录音时让系统声音静音；提示条放在屏幕底部，不会替你修改正文。

这张示例把快捷键设成了 **左 Ctrl**，并选了中文识别。你自己的入口以「常规」页为准；v1.0.2 安装后的默认语音键是 **右 Ctrl**；图上的左 Ctrl 只是演示设置。识别语言可选中、英文或自动。

![RapBear 常规页另一张实拍，展示左 Ctrl 示例和录音提示条设置](docs/assets/regular-live.jpg)

### 模型与引擎：先把本地听写的基础备齐

![RapBear 模型与引擎页实拍，示例显示 Intel Arc A770 使用 Vulkan，Lite Q4 在用、标准 Q8 待使用](docs/assets/models-live.jpg)

这一页像「开工前的准备清单」。**推理引擎**负责运行识别，语音**模型**则决定怎样把声音变成文字。图上本机建议的是 Vulkan、状态显示就绪；下面的识别模型只有 Lite 和标准版两张卡：**Lite 版 Q4 已在用，标准版 Q8 还没启用**。想更省空间先选 Lite；想用标准版，再在两者中选一个，无需同时安装。

这张图是 Intel 显卡的示例，不是要求你的电脑也选 Vulkan。引擎建议随设备而变；两个模型和引擎都要另行准备，语音识别在本机完成。

### 翻译：把说过的话译成目标语言

![RapBear 翻译页实拍，启用开关关闭，翻译热键为右 Shift，目标语言英语](docs/assets/translation-live.jpg)

这张图里「启用翻译」还关着，此时按右 Shift 不会调用翻译。要启用时，先打开开关，再按**翻译热键**说一段话，译文就替换原文写进当前窗口。图上选的是译成英语；其他目标语言也可在页面里选。

翻译用的是单独的**接口**（软件把文字交出去翻译的入口），不是随听写附带的离线模型。图上保留了默认的本机地址和模型名输入框。你需要自己准备兼容的翻译服务；听写照常可以在本机单独使用，翻译接口出错时，原文仍会输出。

### 历史：说过的话，回头还能找到

![RapBear 历史页实拍，按时间列出听写记录，保留期示例为 7 天，右上角有导出和清空按钮](docs/assets/history-live.jpg)

「历史」是一页按时间排列的听写记录。这张图上每行有一条原文和时间，右端的小叉用来删除单条；右上角可把记录导出为 **CSV 表格**，也可清空。它不是聊天记录，也不是另存一份录音。

图里的「保存历史」选的是 **7 天**，只是示例。软件默认**永久保留**，还可选 30 天、7 天或 24 小时。需要保留的文字，记得在清空或卸载之前导出。

### 使用情况：看看语音输入帮你写了多少

![RapBear 使用情况页实拍，包括累计字数、已用天数、输入速度、使用次数、时长和近 14 天柱状图](docs/assets/usage-live.jpg)

这一页是听写记录的**汇总账本**，不是键盘打字比赛，也不是读完哪些书的证明。大字是累计字数，附近还显示今天写了多少、用了几天；下方三项是每分钟字数、使用次数和累计时长。柱状图用每根柱表示当天写下的字数，看最近 14 天哪几天说得多。

照片里的数字只是这台示例机器的记录。你清掉历史，或记录到期被自动清理，这里的对应数字也会减少。想回看具体句子，去「历史」；想估一估自己写了多少，来这里。

### 词典：把常被听错的名字告诉软件

![RapBear 词典页空列表实拍，有导入和添加热词入口，计数为 0/40](docs/assets/vocabulary-live.jpg)

图上**还没有热词**，显示 `0 / 40`。这里的「热词」= 希望软件认真识别、别写错的专有名词或常用说法。点「添加热词」是告诉它该留意什么词，不是编辑已识别出来的一段话。也可以用「导入」带入词典文件；这个空白页只展示入口与上限，不是已填好的示例。

### 风格：换外观，功能照旧

![RapBear 风格页实拍，列出浅色、暗色、玻璃三种外观，当前选中玻璃](docs/assets/appearance-live.jpg)

这一页只决定设置窗口看起来是什么样。图里选中了「玻璃」，下方说明三种选项都使用 Windows 的窗口材质。挑一个顺眼的即可，不会换掉识别语言、模型或你的历史；上面的常规页两张图也是不同外观下的同一类设置。

## 下载 v1.0.2 与本次更新

前往 [RapBear v1.0.2 发布页](https://github.com/chichi233/Raper-B/releases/tag/v1.0.2) 下载。普通用户使用打包好的文件，无需自行编译：

| 文件 | 怎么选 |
| --- | --- |
| `RapBear-1.0.2-Windows-x64.msi` | 安装版。写入 `C:\Program Files\RapBear`，创建开始菜单快捷方式，需要管理员权限。 |
| `RapBear-Portable-v1.0.2-win-x64.zip` | 轻量便携版。完整解压后运行 `RapBear.exe`；程序数据放在同目录的 `userdata` 下。需要电脑已有 Microsoft Edge WebView2 Runtime。 |

每个包各有同名 `.sha256` 文件，用来核对下载是否完整。**v1.0.2 的 MSI、便携包内主程序和 ZIP 归档均未做 Authenticode 数字签名**；哈希只核对文件，不代表代码签名。签名状态、取证范围和已知命名差异见[版本与签名说明](docs/CODE-SIGNING.md)。两个包都不含语音模型、推理引擎或完整 WebView2，仍需单独准备。

**这版的更新围绕「资源更好找，升级少动手」：**

- **安装版数据统一搬家。** 默认数据根从 `%LOCALAPPDATA%\Raper-B-Typer` 改为 `%LOCALAPPDATA%\RapBear`。配置、历史、词库、模型和引擎默认都在这里，不再散落在旧品牌目录。
- **首次启动自动迁移旧默认目录。** 旧默认目录存在且新默认目录尚不存在时，程序把旧目录整体改名迁入，不需重新下载资源；迁移的是位置，不额外复制一份。**新默认目录已存在就不覆盖、不合并，也不导入旧目录。** 原先手工指定的外部资源位置不自动搬；升级前先退出旧程序，备份重要数据。
- **安装版与便携版的数据各归各的。** 安装版用用户数据根，便携版只用解压目录里的 `userdata`，不会自动借用另一版的数据、引擎或模型。移动便携版时一起移动整个解压目录。
- **发行标识统一。** 两款 Windows x64 包同步为 v1.0.2，程序文件名为 `RapBear.exe`。中文名「话多熊」，英文名「Rap Bear」。

## 界面截图

上面按页面展示了 **8 张原图**，仓库共收录 **13 张原始截图**：12 张界面图（含 1 张窄幅导航局部）和 1 张图标。其余照片与图标见[截图索引与说明](docs/SCREENSHOTS.md)。所有原图均未修改，拍摄时的旧界面名称、示例数据和本机路径照样保留。

公开源码并非完全等同于此次发布包所用的源码快照。例如公开源码的默认热键和旧数据路径仍为旧值，v1.0.2 默认以发布说明、包内预设与实际界面为准。部分历史截图、界面或内部标识仍保留旧名，详见[版本与签名说明](docs/CODE-SIGNING.md)。

应用界面和后台以 Rust 编写，设置窗口使用 Tauri 2，前端资源打包在应用内。适用于 Windows 10/11 x64，运行需要 Microsoft Edge WebView2 Runtime（Windows 11 通常已自带）。源码和自行构建的程序不含语音引擎、模型或 CUDA 运行库。

### 先选语音模型：两款配置，选一个用

采用 **Confucius4-R2T2 1.7B**。Lite 版 Q4 约 **1.11 GiB**，更省空间；标准版 Q8 约 **2.31 GiB**，更精细。只选一款，不必都下载。

[作者论文](https://arxiv.org/abs/2611.06043)报告：在 13 项中英文流式测试中，R2T2 的识别错误率为 **5.76%**，在参评开源模型中排名第一。**这是作者按其测试设置得到的结果，不是全球所有模型的统一排名。** 模型支持 80 ms–2 s 的音频分块；在 80 ms 的省延迟设置中（准确率略有取舍），作者报告平均输出滞后低于 **0.5 秒**。这指文字何时稳定输出，不含计算、排队和上屏耗时。**当前软件是录完再识别**，并不是实时字幕。

### 再选语音引擎：跟着显卡选

打开「模型与引擎」页，先处理应用为本机推荐的语音引擎，再任选一款模型。使用 [audio.cpp v0.9.4 官方包](https://github.com/0xShug0/audio.cpp/releases/tag/v0.9.4)，**无需另装 CUDA Toolkit**。若模型页的自动选择不适合你的环境，也可以展开手动选择；按官方支持范围选包。

- **NVIDIA RTX 20–50**：驱动主版本 ≥580、且程序只检测到 NVIDIA 卡时，通常选 CUDA 13.3；驱动低于 580 时选 CUDA 12.4，或先按显卡说明升级驱动。
- **带 Intel／AMD 核显的 RTX 笔记本、AMD／Intel 显卡**：软件通常选 Vulkan。
- **没有可用显卡**：选 CPU。CUDA 13.3 要求计算能力 ≥7.5、驱动 ≥580；GTX 10 系和 V100 不在 CUDA 13.3 包的支持范围内；CPU 或 Vulkan 是否可用仍以本机显卡、驱动、模型页推荐和官方包说明为准。[NVIDIA 兼容说明](https://docs.nvidia.com/cuda/cuda-toolkit-release-notes/index.html)。

选完引擎后，在同一个页面的「识别模型」区域选择 Lite 或标准版。

### 手动下载：引擎和模型放在哪里

建议先试「模型与引擎」页的内置下载。**引擎和模型分开准备：下面四种引擎只放本机适用的一种，两种模型任选一个。** 下表按 v1.0.2 发布包内的下载清单给出资源；引擎包先解压，再按子目录放好，模型必须是完整 `.gguf`。

| 用户下载并解压的文件 | 引擎根 `backends` 下的最终位置 | 模型根 `models` 下的最终位置 |
| --- | --- | --- |
| [Vulkan 引擎包](https://github.com/0xShug0/audio.cpp/releases/download/v0.9.4/audio-v0.9.4-bin-windows-x64-vulkan.zip) | `bin-vulkan\audiocpp_server.exe` | — |
| [CPU 引擎包](https://github.com/0xShug0/audio.cpp/releases/download/v0.9.4/audio-v0.9.4-bin-windows-x64-cpu.zip) | `bin\audiocpp_server.exe` | — |
| [CUDA 12.4 引擎包](https://github.com/0xShug0/audio.cpp/releases/download/v0.9.4/audio-v0.9.4-bin-windows-x64-cuda12.4.zip) 与 [运行库包](https://github.com/0xShug0/audio.cpp/releases/download/v0.9.4/audio-v0.9.4-cudart-windows-x64-cuda12.4.zip) | `bin-cuda12.4\audiocpp_server.exe` | — |
| [CUDA 13.3 引擎包](https://github.com/0xShug0/audio.cpp/releases/download/v0.9.4/audio-v0.9.4-bin-windows-x64-cuda13.3.zip) 与 [运行库包](https://github.com/0xShug0/audio.cpp/releases/download/v0.9.4/audio-v0.9.4-cudart-windows-x64-cuda13.3.zip) | `bin-cuda13.3\audiocpp_server.exe` | — |
| [Lite Q4 模型](https://hf-mirror.com/Nairod785/Confucius4-R2T2-Q4_K_M-GGUF/resolve/main/r2t2-q4_k_m.gguf) | — | `r2t2-q4_k_m\r2t2-q4_k_m.gguf` |
| [标准版 Q8 模型](https://hf-mirror.com/davidxifeng/Confucius4-R2T2-gguf/resolve/main/r2t2-q8_0.gguf) | — | `r2t2-q8_0\r2t2-q8_0.gguf` |

**引擎根和模型根由版本和用法决定，先找对根再放文件：**

| 用法 | 引擎根目录 | 模型根目录 |
| --- | --- | --- |
| 安装版 | `%LOCALAPPDATA%\RapBear\backends\` | `%LOCALAPPDATA%\RapBear\models\` |
| 便携版 | `<解压目录>\userdata\backends\` | `<解压目录>\userdata\models\` |

- **引擎解压与最终路径：** 把包内文件放进对应的 `bin…` 子目录，`audiocpp_server.exe` 在该子目录内，DLL 与它同位；不要形成多一层同名目录。以安装版 Vulkan 为例，最终可执行文件是 `%LOCALAPPDATA%\RapBear\backends\bin-vulkan\audiocpp_server.exe`；便携版仅把根换为 `<解压目录>\userdata\backends\`。CUDA 的引擎包和运行库包要合并解到同一个 `bin-cuda…`，保留包内子目录。不要把 ZIP 或 `.part` 残片当引擎，也不需要为此另装 CUDA Toolkit。
- **模型保存：** 安装版标准版 Q8 的完整路径是 `%LOCALAPPDATA%\RapBear\models\r2t2-q8_0\r2t2-q8_0.gguf`，Lite Q4 用同一规则换成 `r2t2-q4_k_m\r2t2-q4_k_m.gguf`。便携版把根换成 `<解压目录>\userdata\models\`。保留各模型的独立子目录、文件名和 `.gguf` 后缀，不在根目录散放；不要把未下完的 `.part` 改名当成品，也不要让自动下载与手动复制同时写同一个文件。

模型的长度与 SHA-256 和各引擎包的校验值见 [v1.0.2 的 `NOTICE.md`](https://github.com/chichi233/Raper-B/releases/download/v1.0.2/NOTICE.md)。这里链接的是应用内置下载所用的资源来源；当前公开仓库的资源清单和源码默认值属于旧快照；自动下载是否可用以当前网络为准。放好后重启应用，到「模型与引擎」页核对通过校验的引擎与模型并选用；如可手动重新校验，请执行一次。不要混用安装版和便携版的资源目录。镜像或原站线路、历史资源说明和固定提交见[资源说明](docs/RESOURCES.md)。

## 隐私与翻译

录音交给本机推理引擎，听写内容写入应用数据目录；安装版默认写入 `%LOCALAPPDATA%\RapBear`，便携版写入自己的 `userdata`。历史**默认永久保留**，可在设置中选择 30 天、7 天或 24 小时的自动清理，也可在历史页逐条或全部删除。复制历史、清空历史或卸载应用前，先留意需要保留的内容。

翻译默认关闭，手动启用后，按翻译快捷键（默认 `右 Shift`）说出要翻译的内容。默认接口位于本机，仍需要单独运行服务，模型名按该服务配置；如果改填外部 HTTP(S) 地址，待翻译文字会发给该地址对应的服务，录音识别与翻译走的是两套流程。完整说明见[隐私声明](docs/PRIVACY.md)。

## 从源码构建与参与贡献

准备 Windows 10/11 x64、Visual Studio 2022 Build Tools 的 **使用 C++ 的桌面开发**工作负载、Rust stable（`rustfmt`、`clippy`，见 `rust-toolchain.toml`，目标 `x86_64-pc-windows-msvc`）。本地构建 MSI 需要 WiX Toolset 3.14.1，构建 EXE 安装器需要 Inno Setup 6，都是可选工具；前端使用仓库里的静态文件，不需要 Node.js。

```powershell
# 运行整个工作区的测试和 Clippy 检查
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked

# 构建主程序及后台核心进程
cargo build --release --target x86_64-pc-windows-msvc -p hlz-desktop -p hlz-core

# 构建仅用于检查的未签名 x64 安装器
powershell -NoProfile -ExecutionPolicy Bypass -File pack\build_msi.ps1 -Version 1.0.2 -UnsignedForCI
powershell -NoProfile -ExecutionPolicy Bypass -File pack\build.ps1 -Arch x64 -UnsignedForCI
```

仓库的「Windows build and tests」[Actions 工作流](.github/workflows/release.yml)在推送 `main`、标签 `v*`、Pull Request 或手动触发时只运行测试。**该工作流不构建发布包、不提交云签请求，也不创建 Releases。** v1.0.2 由维护者在本地打包并手动上传；当前公开源码不与之逐字对应。现有 [CI 工作流](.github/workflows/release.yml)只运行测试，不等同于 v1.0.2 的全程公开构建。现有[本地签名助手](pack/sign.ps1)只在构建者自行提供证书时使用；SignPath Foundation 远程签名尚未接入。

改动与反馈请读[贡献指南](CONTRIBUTING.md)，先留最小复现步骤与版本；不要上传真实录音、听写历史、令牌或证件。当前下载与签名状态见[构建与签名说明](docs/CODE-SIGNING.md)。

## 目录与第三方组件

| 目录 | 作用 |
| --- | --- |
| `apps/hlz-app/` | Tauri 2 设置窗口、托盘、全局热键和静态界面。 |
| `crates/hlz-core/` | 听写状态机、引擎进程管理、翻译、资源校验。 |
| `crates/hlz-engine/`、`crates/hlz-platform/` | 本机推理接口，以及 Windows 录音、键盘、显卡和窗口集成。 |
| `crates/hlz-text/`、`crates/hlz-storage/` | 文本后处理与词典；设置和历史存储。 |
| `crates/hlz-pill/`、`crates/hlz-types/` | 悬浮状态条和共享类型。 |
| `resources/manifest.json` | 按需下载的引擎、模型版本、来源、长度与 SHA-256。见[资源清单说明](docs/RESOURCES.md)。 |
| `pack/`、`.github/workflows/release.yml` | 可选的本机构建脚本、仅运行测试的 CI。 |

**本仓库源码采用 [Apache License 2.0](LICENSE)，Copyright 2026 RapBear contributors。** `audio.cpp` v0.9.4（`0xShug0/audio.cpp`，Apache-2.0）是由独立上游提供的语音引擎；量化模型来自 `Nairod785` 和 `davidxifeng` 发布的 Confucius4 R2T2 GGUF 仓库，模型权重适用网易有道的[模型使用许可](https://github.com/netease-youdao/Confucius4-R2T2/blob/master/MODEL_LICENSE)，**不等同于本项目的 Apache-2.0 许可证**。两者均按需单独取得，不随本仓库或源码附送。界面字体 Smiley Sans v1.1.1 使用 SIL Open Font License 1.1，版权归 atelierAnchor。第三方组件的发布、修改与再分发请核对其来源与许可。
