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

这张示例把快捷键设成了 **左 Ctrl**，并选了中文识别。你自己的入口以「常规」页为准；安装后的默认快捷键是 **Ctrl+Shift+F9**，识别语言可选中、英文或自动。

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

## 下载 v1.0.1 与界面截图

前往 [RapBear v1.0.1 发布页](https://github.com/chichi233/Raper-B/releases/tag/v1.0.1) 下载。普通用户使用已打包的文件，无需自己编译：

| 文件 | 怎么选 |
| --- | --- |
| `RapBear-1.0.1-Windows-x64.msi` | 安装版。写入程序目录，并在开始菜单创建 `RapBear` 快捷方式。 |
| `RapBear-Portable-v1.0.1-win-x64.zip` | 便携版。解压后运行文件夹里的 `RapBear.exe`；程序数据放在同目录的 `userdata` 下。 |

两份包各自附 `.sha256` 文件，用来核对下载是否完整。**v1.0.1 的安装版、便携版和其中的主程序均未做 Authenticode 数字签名**；哈希只核对文件，不代表已经通过代码签名。签名状态、安装与卸载范围、已知命名差异见[版本与签名说明](docs/CODE-SIGNING.md)。安装或解压后仍要单独准备模型和语音引擎；它们不随安装包提供。

上面按页面展示了 **8 张原图**，仓库共收录 **13 张原始截图**：12 张界面图（含 1 张窄幅导航局部）和 1 张图标。其余照片与图标见[截图索引与说明](docs/SCREENSHOTS.md)。所有原图均未修改，拍摄时的旧界面名称、示例数据和本机路径照样保留。

安装版的 MSI 属性已统一为 `RapBear`，开始菜单快捷方式也叫 `RapBear`。现有公开源码并非完全等同于这份发布包所用的源码快照；部分界面、托盘和文件内部仍使用开发代号或兼容标识。详见[版本与签名说明](docs/CODE-SIGNING.md)，不要把这些名称当作另一个产品。

应用界面和后台以 Rust 编写，设置窗口使用 Tauri 2，前端资源打包在应用内。适用于 Windows 10/11 x64，运行需要 Microsoft Edge WebView2 Runtime（Windows 11 通常已自带）。源码和自行构建的程序不含语音引擎、模型或 CUDA 运行库。

### 先选语音模型：两款配置，选一个用

采用 **Confucius4-R2T2 1.7B**。Lite 版 Q4 约 **1.11 GiB**，更省空间；标准版 Q8 约 **2.31 GiB**，更精细。选一款即可，不用都下载。

[作者论文](https://arxiv.org/abs/2611.06043)报告：在 13 项中英文流式测试中，R2T2 的识别错误率为 **5.76%**，在参评开源模型中排名第一。**这是作者按其测试设置得到的结果，不是全球所有模型的统一排名。** 模型支持 80 ms–2 s 的音频分块；在 80 ms 的省延迟设置中（准确率略有取舍），作者报告平均输出滞后低于 **0.5 秒**。这指文字何时稳定输出，不含计算、排队和上屏耗时。**当前软件是录完再识别**，并不是实时字幕。

### 再选语音引擎：跟着显卡选

打开「模型」页，先处理应用为本机推荐的语音引擎，再任选一款模型。使用 [audio.cpp v0.9.4 官方包](https://github.com/0xShug0/audio.cpp/releases/tag/v0.9.4)，**无需另装 CUDA Toolkit**。若模型页的自动选择不适合你的环境，也可以展开手动选择；按官方支持范围选包。

- **NVIDIA RTX 20–50**：驱动主版本 ≥580、且程序只检测到 NVIDIA 卡时，通常选 CUDA 13.3；驱动低于 580 时选 CUDA 12.4，或先按显卡说明升级驱动。
- **带 Intel／AMD 核显的 RTX 笔记本、AMD／Intel 显卡**：软件通常选 Vulkan。
- **没有可用显卡**：选 CPU。CUDA 13.3 要求计算能力 ≥7.5、驱动 ≥580；GTX 10 系和 V100 不在 CUDA 13.3 包的支持范围内；CPU 或 Vulkan 是否可用仍以本机显卡、驱动、模型页推荐和官方包说明为准。[NVIDIA 兼容说明](https://docs.nvidia.com/cuda/cuda-toolkit-release-notes/index.html)。

选完引擎后，在同一个页面的「识别模型」区域选择 Lite 或标准版。

### 自动下载不成功时：手动放模型

推荐先尝试模型页内置下载。以下直链固定到具体提交，版本与当前源码清单一致；原站及镜像内容相同，镜像只是第三方线路。下载的是一个完整 `.gguf` 文件，不是安装程序。**若镜像的自动下载返回“Entry not found”、文件很小或始终无法校验，请先保留镜像地址，用同版本的 Hugging Face 原站直链手动下载并校验。** 实际可用性以网络测得的结果为准，见[资源说明](docs/RESOURCES.md)。

| 选择 | 原站 | 镜像 | 清单 SHA-256 |
| --- | --- | --- | --- |
| Lite 版 Q4 | [Hugging Face](https://huggingface.co/Nairod785/Confucius4-R2T2-1.7B-GGUF/resolve/b1ea19256fb77a8d8ab7b091dc75378e15952605/r2t2-q4_k_m.gguf) | [hf-mirror](https://hf-mirror.com/Nairod785/Confucius4-R2T2-1.7B-GGUF/resolve/b1ea19256fb77a8d8ab7b091dc75378e15952605/r2t2-q4_k_m.gguf) | `d740d6636f2ea2f3736800c3c88a6e22ecb6c0f26c567fe22b0572ae9c2c4ec8` |
| 标准版 Q8 | [Hugging Face](https://huggingface.co/davidxifeng/Confucius4-R2T2-gguf/resolve/a8e6b385d7df7eae9519363e07034a209004797a/r2t2-q8_0.gguf) | [hf-mirror](https://hf-mirror.com/davidxifeng/Confucius4-R2T2-gguf/resolve/a8e6b385d7df7eae9519363e07034a209004797a/r2t2-q8_0.gguf) | `19f5ccd624484bcb5d44301437de41560b0ecc40c430e8850dfeefefbe82ccf5` |

保留 `.gguf` 后缀，文件名和子目录要一致。实际目录以应用模型页显示为准：

- **常规运行位置：** 打开应用内的「模型」页，按页面显示的当前用户模型目录来放；在它的 `models` 子目录下使用 `r2t2-q4_k_m\r2t2-q4_k_m.gguf`，标准版把 `q4_k_m` 换成 `q8_0`。
- **便携运行位置**（目录带 `portable.flag`，或设置了 `HB_PORTABLE=1`）：程序目录下 `userdata\models\r2t2-q4_k_m\r2t2-q4_k_m.gguf`，适用相同规则。

关闭软件后，把未下完的 `.part` 或通不过校验的旧文件改名留存，将完整的 `.gguf` 复制到准确的模型子目录，再启动软件、在模型页点「重新校验」。清单会同时核对字节数和 SHA-256；不要同时自动下载和手动复制同一文件。

## 隐私与翻译

录音交给本机推理引擎，听写内容写入应用数据目录；常规运行使用当前用户数据目录，便携运行使用自己的 `userdata`。历史**默认永久保留**，可在设置中选择 30 天、7 天或 24 小时的自动清理，也可在历史页逐条或全部删除。复制历史、清空历史或卸载应用前，先留意需要保留的内容。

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
powershell -NoProfile -ExecutionPolicy Bypass -File pack\build_msi.ps1 -Version 1.0.1 -UnsignedForCI
powershell -NoProfile -ExecutionPolicy Bypass -File pack\build.ps1 -Arch x64 -UnsignedForCI
```

仓库的「Windows build and tests」[Actions 工作流](.github/workflows/release.yml)在推送 `main`、标签 `v*`、Pull Request 或手动触发时只运行测试。**该工作流不构建发布包、不提交云签请求，也不创建 Releases。** v1.0.1 由维护者在本地打包并手动上传；现有 [CI 工作流](.github/workflows/release.yml)不等同于该包的全程公开构建。现有[本地签名助手](pack/sign.ps1)只在构建者自行提供证书时使用；SignPath Foundation 远程签名尚未接入。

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
