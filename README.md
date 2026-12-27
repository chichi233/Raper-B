# RapBear · 说唱熊

**简体中文** | [English](README.en.md)

**打字像说唱一样快。**

**RapB** 是这款开源语音输入项目的名称，**RapBear（说唱熊）** 是产品名。

RapBear 是一款 Windows 桌面语音输入工具。按一下快捷键开始说话，再按一下结束，识别的文字就写进当前窗口；也可以按住说话，松开上字。语音识别在本机完成，不上传录音；还提供听写历史、自定义词典、可选翻译和三种界面外观。

![RapBear 常规页面实拍：左 Ctrl 快捷键、点击切换与按住说话、短句与长句输出、中文识别、录音提示条和录音时静音](docs/assets/regular-live.jpg)

**从「常规」页开始用。** 图上显示的是维护者当前自定义的**左 `Ctrl`**，不是所有人的默认键。默认快捷键是 `Ctrl+Shift+F9`，可以按自己的习惯重新设置；识别语言和录音时静音等设置也在这里。画面只展示常规页的上半部分，下方的语言、启动等设置同样可以调整。

图片是当前版本设置界面的实拍；界面中的名称沿用当前版本，待界面改名后更新截图。功能说明以本页文字为准。

## 为什么用它

- **说完就上屏。** 默认热键是 `Ctrl+Shift+F9`，可以在设置中更换，并选择点按或按住说话。光标在哪个软件里，文字就写到哪个软件。
- **本机识别，结果可回看。** 引擎和语音模型都在这台电脑上运行。历史可以复制、导出为 CSV，也可以按天设置自动清理；常用名字和术语可以加进词典。
- **外观随你挑。** 浅色、暗色和带背景模糊的玻璃三种风格，只改外观，不改功能。
- **翻译按需搭配。** 它走单独的 OpenAI 兼容接口，默认地址是 `http://127.0.0.1:1234/v1/chat/completions`，指向本机 LM Studio 的 `1234` 端口。翻译默认关闭，需要手动启用并准备好服务；翻译不依赖语音模型完成。

## 历史与使用情况

**说过的话可以回看，省下的时间也看得见。**「历史」在本地保存听写原文；「使用情况」把已保存的记录汇总成统计，帮你回顾用语音输入了多少。历史页里点一条记录可复制全文，也可以导出 CSV、逐条删除或清空；默认永久保留，可改为保留 30 天、7 天或 24 小时。复制入口用剪贴板，不会自动粘贴到其他窗口；界面显示的是摘要，导出后再保存需要的全文。

![RapBear 使用情况页面实拍：累计输入字数、今日字数、使用天数、输入速度、使用次数、时长和近 14 天字数柱状图](docs/assets/usage-live.jpg)

打开「使用情况」，六项数字可以直接看：

- **累计输入字数**：所有已保存听写记录的字数总和；它下面另列今天的字数。
- **已使用天数**：有记录的自然日数量，不是连续打卡天数；同时显示第一条记录的日期。
- **每分钟字数、使用次数、已使用时间**：按听写记录汇总的输入速度、条数和累计时长。速度根据已保存记录的总字数和总时长计算，不是键盘盲打测试。
- **近 14 天字数**：从今天往前数 14 个自然日，每天的输入字数；当天没输入就不画柱。

「使用情况」是从「历史」的同一份本地记录汇总出来的，清空或自动清理历史后，对应统计也会变化。上方实拍中的 **5,431 字、5 天、305 次、32 分钟**是维护者当时本机的数据，`《孙子兵法》已输入十分之九`是累计字数的阅读量类比，不代表实际读过这本书。你的数字会不同。

## 界面一览

**常规、模型与引擎、使用情况、翻译、风格。** 同一个设置窗口，按需要切换页面；下面都是实际界面。

![RapBear 模型与引擎页面实拍：Intel Arc A770 只保留 Vulkan，引擎已就绪，Lite 版 Q4 正在使用，标准版 Q8 待使用](docs/assets/models-live.jpg)

**模型与引擎。** 图上这台电脑只保留 Vulkan；已选 Lite 版 Q4，标准版 Q8 也可切换。其他显卡或尚未下载资源的电脑，页面建议和状态会不同。

![RapBear 翻译页面实拍：翻译默认关闭，右 Shift 作为翻译热键，目标语言英语，默认本机接口地址](docs/assets/translation-live.jpg)

**翻译。** 默认关闭；开启后可使用翻译热键，把译文送到当前窗口。接口与模型需要单独准备，识别和翻译是两套流程。

![RapBear 风格页面实拍：界面模式浅色、暗色、玻璃，当前选中玻璃](docs/assets/appearance.png)

**风格。** 浅色、暗色、玻璃三种模式，只改外观，不改功能。

## 下载与开始使用

**当前公开版是 v1.0.1，安装包未做数字签名。** 到 [GitHub Releases](https://github.com/chichi233/Raper-B/releases/tag/v1.0.1) 选择安装版或轻量便携版，并一并下载对应校验文件，先按[下载与文件校验说明](docs/CODE-SIGNING.md)核对 SHA-256。Windows 可能提示未知发布者或 SmartScreen；校验值用于核对文件，不等于数字签名。

| 发布包 | 适合怎么用 |
| --- | --- |
| Windows x64 安装版（`.msi`） | 从 Release 附件下载，为当前用户安装。 |
| Windows x64 轻量便携版（`.zip`） | 从 Release 附件下载，解压整个压缩包到可写的普通文件夹后运行其中的主程序 `.exe`。 |

当前 v1.0.1 附件的文件名沿用历史标识，本次没有重新打包；附件内容和校验值未变。

两种包都需要系统已安装 Microsoft Edge WebView2 Runtime（Windows 11 通常已自带）。它们**不含语音引擎、模型或 CUDA 运行库**，首次使用需要下载对应资源。应用界面和后台以 Rust 编写，设置窗口使用 Tauri 2，前端资源打包在应用内。适用于 Windows 10/11 x64；其他系统不在当前发布范围内。

### 先选语音模型：两款配置，选一个用

采用 **Confucius4-R2T2 1.7B**。Lite 版 Q4 约 **1.11 GiB**，更省空间；标准版 Q8 约 **2.31 GiB**，更精细。选一款即可，不用都下载。

[作者论文](https://arxiv.org/abs/2611.06043)报告：在 13 项中英文流式测试中，R2T2 的识别错误率为 **5.76%**，在参评开源模型中排名第一。**这是作者按其测试设置得到的结果，不是全球所有模型的统一排名。** 模型支持 80 ms–2 s 的音频分块；在 80 ms 的省延迟设置中（准确率略有取舍），作者报告平均输出滞后低于 **0.5 秒**。这指文字何时稳定输出，不含计算、排队和上屏耗时。**当前软件是录完再识别**，并不是实时字幕。

### 再选语音引擎：跟着显卡选

打开「模型」页，先处理应用为本机推荐的语音引擎，再任选一款模型。使用 [audio.cpp v0.9.4 官方包](https://github.com/0xShug0/audio.cpp/releases/tag/v0.9.4)，**无需另装 CUDA Toolkit**。若模型页的自动选择不适合你的环境，也可以展开手动选择；按官方支持范围选包。

- **NVIDIA RTX 20–50**：驱动主版本 ≥580、且程序只检测到 NVIDIA 卡时，通常选 CUDA 13.3；驱动低于 580 时选 CUDA 12.4，或先按显卡说明升级驱动。
- **带 Intel／AMD 核显的 RTX 笔记本、AMD／Intel 显卡**：软件通常选 Vulkan。
- **没有可用显卡**：选 CPU。CUDA 13.3 要求计算能力 ≥7.5、驱动 ≥580；GTX 10 系和 V100 不在 CUDA 13.3 包的支持范围内；CPU 或 Vulkan 是否可用仍以本机显卡、驱动、模型页推荐和官方包说明为准。[NVIDIA 兼容说明](https://docs.nvidia.com/cuda/cuda-toolkit-release-notes/index.html)。

选完引擎后，在同一个页面的「识别模型」区域选择 Lite 或标准版，详见上图。

### 自动下载不成功时：手动放模型

推荐先尝试模型页内置下载。以下直链固定到具体提交，版本与当前源码清单一致；原站及镜像内容相同，镜像只是第三方线路。下载的是一个完整 `.gguf` 文件，不是安装程序。**若镜像的自动下载返回“Entry not found”、文件很小或始终无法校验，请先保留镜像地址，用同版本的 Hugging Face 原站直链手动下载并校验。** 实际可用性以网络测得的结果为准，见[资源说明](docs/RESOURCES.md)。

| 选择 | 原站 | 镜像 | 清单 SHA-256 |
| --- | --- | --- | --- |
| Lite 版 Q4 | [Hugging Face](https://huggingface.co/Nairod785/Confucius4-R2T2-1.7B-GGUF/resolve/b1ea19256fb77a8d8ab7b091dc75378e15952605/r2t2-q4_k_m.gguf) | [hf-mirror](https://hf-mirror.com/Nairod785/Confucius4-R2T2-1.7B-GGUF/resolve/b1ea19256fb77a8d8ab7b091dc75378e15952605/r2t2-q4_k_m.gguf) | `d740d6636f2ea2f3736800c3c88a6e22ecb6c0f26c567fe22b0572ae9c2c4ec8` |
| 标准版 Q8 | [Hugging Face](https://huggingface.co/davidxifeng/Confucius4-R2T2-gguf/resolve/a8e6b385d7df7eae9519363e07034a209004797a/r2t2-q8_0.gguf) | [hf-mirror](https://hf-mirror.com/davidxifeng/Confucius4-R2T2-gguf/resolve/a8e6b385d7df7eae9519363e07034a209004797a/r2t2-q8_0.gguf) | `19f5ccd624484bcb5d44301437de41560b0ecc40c430e8850dfeefefbe82ccf5` |

保留 `.gguf` 后缀，文件名和子目录要一致。实际目录以应用模型页显示为准：

- **普通安装版：** 打开应用内的「模型」页，按页面显示的当前用户模型目录来放；在它的 `models` 子目录下使用 `r2t2-q4_k_m\r2t2-q4_k_m.gguf`，标准版把 `q4_k_m` 换成 `q8_0`。
- **便携运行位置**（目录带 `portable.flag`，或设置了 `HB_PORTABLE=1`）：程序目录下 `userdata\models\r2t2-q4_k_m\r2t2-q4_k_m.gguf`，适用相同规则。

关闭软件后，把未下完的 `.part` 或通不过校验的旧文件改名留存，将完整的 `.gguf` 复制到准确的模型子目录，再启动软件、在模型页点「重新校验」。清单会同时核对字节数和 SHA-256；不要同时自动下载和手动复制同一文件。

## 隐私与翻译

录音交给本机推理引擎，听写内容写入应用数据目录；安装版使用当前用户数据目录，便携版使用自己的 `userdata`。历史**默认永久保留**，可在设置中选择 30 天、7 天或 24 小时的自动清理，也可在历史页逐条或全部删除。复制历史、清空历史或卸载应用前，先留意需要保留的内容。

翻译默认关闭，手动启用后，按翻译快捷键（默认 `右 Shift`）说出要翻译的内容。默认接口位于本机，仍需要单独运行服务，模型名按该服务配置；如果改填外部 HTTP(S) 地址，待翻译文字会发给该地址对应的服务，录音识别与翻译走的是两套流程。完整说明见[隐私声明](docs/PRIVACY.md)。

| 可选翻译界面 | 自定义词典 |
| --- | --- |
| ![翻译设置](docs/assets/translation.png) | ![空词典与添加热词入口](docs/assets/dictionary.png) |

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

仓库的「Windows build and tests」[Actions 工作流](.github/workflows/release.yml)在推送 `main`、标签 `v*`、Pull Request 或手动触发时检查测试，可另构建未签名的检查用 MSI。**CI 不上传云签请求，不自动改写 Releases；未签名构件保留 7 天。** 当前 v1.0.1 附件是维护者核验后手动上传的既有安装包，不代表由标签 CI 重新构建；MSI 与便携 ZIP 内主程序均未做 Authenticode 签名。现有[本地签名助手](pack/sign.ps1)只在调用者自行提供证书时使用，仓库不包含私钥、证书或 API Token，不隶属于某个云签服务。

改动与反馈请读[贡献指南](CONTRIBUTING.md)，先留最小复现步骤与版本；不要上传真实录音、听写历史、令牌或证件。需要核对历史安装器，见[下载与文件校验说明](docs/CODE-SIGNING.md)。

## 目录与第三方组件

| 目录 | 作用 |
| --- | --- |
| `apps/hlz-app/` | Tauri 2 设置窗口、托盘、全局热键和静态界面。 |
| `crates/hlz-core/` | 听写状态机、引擎进程管理、翻译、资源校验。 |
| `crates/hlz-engine/`、`crates/hlz-platform/` | 本机推理接口，以及 Windows 录音、键盘、显卡和窗口集成。 |
| `crates/hlz-text/`、`crates/hlz-storage/` | 文本后处理与词典；设置和历史存储。 |
| `crates/hlz-pill/`、`crates/hlz-types/` | 悬浮状态条和共享类型。 |
| `resources/manifest.json` | 按需下载的引擎、模型版本、来源、长度与 SHA-256。见[资源清单说明](docs/RESOURCES.md)。 |
| `pack/`、`.github/workflows/release.yml` | 安装器构建脚本、检查用 CI。 |

**本仓库源码采用 [Apache License 2.0](LICENSE)，Copyright 2026 RapB contributors。** `audio.cpp` v0.9.4（`0xShug0/audio.cpp`，Apache-2.0）是由独立上游提供的语音引擎；量化模型来自 `Nairod785` 和 `davidxifeng` 发布的 Confucius4 R2T2 GGUF 仓库，模型权重适用网易有道的[模型使用许可](https://github.com/netease-youdao/Confucius4-R2T2/blob/master/MODEL_LICENSE)，**不等同于本项目的 Apache-2.0 许可证**。两者均按需下载，不随仓库或轻量包附送。界面字体 Smiley Sans v1.1.1 使用 SIL Open Font License 1.1，版权归 atelierAnchor。第三方组件的发布、修改与再分发请核对其来源与许可。
