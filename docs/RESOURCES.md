# RapBear 资源清单与上游说明

## 两款模型各自对应什么文件

表内是 2026 年 12 月 27 日实测可取得对应 GGUF 的固定提交直链。两份文件均取自 Hugging Face 原站完整下载并核对 SHA-256；**这不等于镜像自动下载、界面安装、引擎加载或听写实测通过**。资源清单随本仓库源码维护；RapBear 安装包和便携包可从 [v1.0.2 发布页](https://github.com/chichi233/Raper-B/releases/tag/v1.0.2)取得，包内不含模型或引擎。清单默认仍采用 `hf-mirror.com`。本次从原站取得同一份文件时，镜像的 `HEAD` 检查一度显示正确长度，但一次自动下载跟随跳转得到的是短文本而非 GGUF。原站和镜像由不同服务提供，能否下载以及是否跟随重定向均取决于线路与时刻。若内置镜像下载得不到完整文件，可保留镜像配置，用上表固定版本的原站链接手动下载并校验，随后在模型页点「重新校验」。无需把不同站点的文件混放。

| 模型 ID | 文件 | 字节数 | SHA-256 |
| --- | --- | ---: | --- |
| `r2t2-q4_k_m` | `r2t2-q4_k_m/r2t2-q4_k_m.gguf` | 1,186,939,968 | `d740d6636f2ea2f3736800c3c88a6e22ecb6c0f26c567fe22b0572ae9c2c4ec8` |
| `r2t2-q8_0` | `r2t2-q8_0/r2t2-q8_0.gguf` | 2,477,512,064 | `19f5ccd624484bcb5d44301437de41560b0ecc40c430e8850dfeefefbe82ccf5` |

两款是当前兼容型号的两种量化精度，不是两个必须同时下载的模型。可以用上表的模型文件配合已安装的 RapBear 使用；发布包不包含这两个 `.gguf`。要核对已下载的 `.gguf`，在 PowerShell 中运行（Q4 示例）：

```powershell
Get-FileHash .\r2t2-q4_k_m.gguf -Algorithm SHA256
```

文件实际路径按你的下载位置调整。哈希一致仅证明文件字节符合清单；它不是数字签名。Q4 与 Q8 放在各自对应子目录，保持文件名一致；不要重命名成另一个精度。常规运行、便携运行的具体目录和「重新校验」步骤见主 README。

## 语音引擎的来源与使用边界

`audio.cpp` v0.9.4 由独立项目发布，四种 Windows x64 引擎均由上游提供。应用按本机 GPU、驱动选择包，再解压到该引擎的目录。无需另装 CUDA Toolkit。若自动安装未完成，可从官方 Release 按规范目录手动选择对应的引擎压缩包。v1.0.2 安装版引擎根为 `%LOCALAPPDATA%\RapBear\backends\`，模型根为 `%LOCALAPPDATA%\RapBear\models\`；便携版为 `<解压目录>\userdata\backends\` 与 `<解压目录>\userdata\models\`。先解压再把包内文件放对层级，CUDA 引擎包和配套运行库包合并到同一个 `bin-cuda…`，不同版本、不同安装版与便携版的资源目录不共用。具体清单、来源和操作见[版本发布说明](https://github.com/chichi233/Raper-B/releases/tag/v1.0.2)及包内 `NOTICE.md`；本次文档核对没有重新下载或实测四种引擎的安装、启动与转写，实际可用性以模型页校验和官方支持说明为准。

| 引擎 ID | 规范目录（相对引擎根目录） | 上游压缩包（同一项目 v0.9.4） |
| --- | --- | --- |
| `vulkan-server` | `bin-vulkan/audiocpp_server.exe` | `audio-v0.9.4-bin-windows-x64-vulkan.zip` |
| `cpu-server` | `bin/audiocpp_server.exe` | `audio-v0.9.4-bin-windows-x64-cpu.zip` |
| `cuda12.4-server` | `bin-cuda12.4/audiocpp_server.exe` | `audio-v0.9.4-bin-windows-x64-cuda12.4.zip`，另需对应的 cudart 包 |
| `cuda13.3-server` | `bin-cuda13.3/audiocpp_server.exe` | `audio-v0.9.4-bin-windows-x64-cuda13.3.zip`，另需对应的 cudart 包 |

引擎的压缩包大小、最终 EXE 大小、SHA-256 以及 CUDA 配套包信息都以 [模型清单](../resources/manifest.json) 的 `engines` 为准。Vulkan/CPU 包由显卡驱动与相应 API 支撑，不是所有电脑都支持同一种后端；选择实际可运行且与当前清单一致的版本。**v1.0.2 的安装版和轻量便携版以发布包为准：** 安装版默认从 `%LOCALAPPDATA%\RapBear\backends\` 和同根的 `models/` 找；便携版只使用自己的 `userdata\backends\` 与 `userdata\models\`，不借用安装版。公开仓库这一快照的旧查找规则、旧数据根和下面的固定提交仅作历史参考，不覆盖新包的版本清单。不要跨两个位置同时放置资源或手工改名清单内文件。

## 软件与上游组件各自负责什么

- RapBear 的语音听写使用自带的推理管理和 **audio.cpp**，不是某个云端听写接口。离线 FAQ 中的“全程离线”指听写时不上传录音；下载引擎、模型或可选翻译仍需网络。
- 语音模型来自 `Nairod785/Confucius4-R2T2-1.7B-GGUF`（Q4）和 `davidxifeng/Confucius4-R2T2-gguf`（Q8）的公开镜像仓库。上游已在更新模型卡；**仓库这一快照的固定提交仅作参考**；v1.0.2 发布包采用其内置清单的版本、长度与哈希，手动下载以包内 `NOTICE.md` 和首页所列 v1.0.2 入口核对，不预期它跟随上游更新而自动升级。
- R2T2 是听写模型。翻译由单独的 OpenAI 兼容服务处理，默认指向本机 LM Studio；它不会随引擎下载自动准备。外网端点收到的数据由用户选择的端点负责。
- 本仓库的核心、GUI 和打包脚本以 Rust/Tauri 为主；引擎、模型、微软 WebView2 与可选外部翻译服务都是独立组件。其自有许可、维护与故障范围不自动归到本项目的 Apache-2.0 许可中。见主 [README](../README.md) 与[隐私声明](PRIVACY.md)。
