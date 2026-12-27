# RapBear v1.0.2：下载、版本与签名说明

更新日期：2026-12-27。本文对应 [v1.0.2 发布页](https://github.com/chichi233/Raper-B/releases/tag/v1.0.2)；功能、手动下载资源的新目录和从源码构建的方法见[中文首页](../README.md)和[English README](../README.en.md)。

## 当前发布什么

- **x64 安装版**：`RapBear-1.0.2-Windows-x64.msi`，4,284,416 字节。本次直接读取 MSI 属性，ProductName、Manufacturer 均为 `RapBear`，ProductVersion 为 `1.0.2`。安装范围是单机所有用户，默认安装至 `C:\Program Files\RapBear`，需要管理员权限；创建名为 `RapBear` 的开始菜单快捷方式。安装包不带模型、引擎或用户数据。
- **x64 轻量便携版**：`RapBear-Portable-v1.0.2-win-x64.zip`，4,946,286 字节。完整解压后运行 `RapBear-Portable-v1.0.2-win-x64\RapBear.exe`。ZIP 包含主程序、便携标记、初始设置、说明与校验元数据，不含模型、推理引擎或完整的 WebView2；需要电脑已有 Microsoft Edge WebView2 Runtime。
- 两项发布物各有同名的附加 `.sha256` 文件。另提供随便携包一致的 `NOTICE.md` 校验元数据，列出引擎和模型的来源、长度与 SHA-256；它也是说明文件，不是签名证书。

## 当前是否签名

2026-12-27 直接检查待发布原件所得：

| 对象 | Windows `Get-AuthenticodeSignature` 与包检查结果 |
| --- | --- |
| v1.0.2 MSI | `NotSigned`；没有签名者证书或时间戳证书。 |
| 便携版包内 `RapBear.exe` | 从 ZIP 提取到临时目录后检查，`NotSigned`；没有签名者证书或时间戳证书。 |
| 便携版 ZIP 本身 | ZIP 是归档格式，没有对其成员逐文件施加 Authenticode；包内主程序也已单独检查，结果为 `NotSigned`。 |

**本版本未做 Authenticode 代码签名。** 没有证书链或签名时间戳可供验签；Windows 可能显示 SmartScreen 或未知发布者提醒。哈希一致、文件名中有 RapBear 或 Windows 的“没有检测到问题”都不等于签名。SignPath Foundation 远程签名尚未接入；没有私钥、证书、PFX 或 API Token 随包发布。

## 怎么核对下载

在 PowerShell 中进入下载目录，把对应的 `.sha256` 文件和发布附件放在一起：

```powershell
Get-FileHash .\RapBear-1.0.2-Windows-x64.msi -Algorithm SHA256
Get-FileHash .\RapBear-Portable-v1.0.2-win-x64.zip -Algorithm SHA256
Get-Content .\RapBear-1.0.2-Windows-x64.msi.sha256
Get-Content .\RapBear-Portable-v1.0.2-win-x64.zip.sha256
```

应得到下列摘要，并与[发布页](https://github.com/chichi233/Raper-B/releases/tag/v1.0.2)附件中的同名 `.sha256` 文件核对：

| 发布文件 | SHA-256 |
| --- | --- |
| `RapBear-1.0.2-Windows-x64.msi` | `c589fc2c628a0ecc816325c91a38c6bee4f7309e35479f3838bff4168040a2d9` |
| `RapBear-Portable-v1.0.2-win-x64.zip` | `521e4cdca7b951b9667d8303b186408e0637d6509da60f247f5ef432eeaf3f9c` |

下载完整性不能补足代码签名或来源认证。

## 从 v1.0.1 升级或第一次安装

先退出正在运行的 RapBear，备份重要数据、模型与设置。v1.0.2 安装版默认数据根由 `%LOCALAPPDATA%\Raper-B-Typer` 改为 `%LOCALAPPDATA%\RapBear`；若旧默认目录存在且新默认目录尚不存在，首次启动会把旧目录整体改名迁入，不重新下载，也不另做一份副本。**若新目录已经存在，则使用现有新目录，不覆盖、不合并，也不自动导入旧目录内容。** 两个目录同时存在时，先确认哪份是你要用的数据；手工指定或放在其他位置的资源不自动搬走。

安装版使用 `%LOCALAPPDATA%\RapBear\backends\` 与 `%LOCALAPPDATA%\RapBear\models\`；便携版只使用 `<解压目录>\userdata\backends\` 与 `<解压目录>\userdata\models\`，不自动借用安装版或旧位置资源。资源清单、手动放置层级和便携包的独立使用方式见[中文首页](../README.md#下载-v102-与本次更新)与 [English README](../README.en.md#download-v102-and-what-changed)。校验文件不替代签名检查。

## 名称、源码与截图的实际状态

- **对外发布品牌为 RapBear。** v1.0.2 的两个发行文件、程序文件名和发布页采用同一名称；中文名「话多熊」，英文名「Rap Bear」。仓库地址中的历史拼写保持不变，避免破坏已有链接。
- **安装包不是由当前公开仓库的 CI 构建的。** v1.0.2 由维护者在本地编译、封装后手动发布。现有 [Windows build and tests 工作流](../.github/workflows/release.yml)只运行测试，不上传安装包、不提交云签请求、不创建 Release。
- **公开源码与发布包不是完全相同的快照。** 当前公开源码仍有旧默认值、旧文档所说的快捷键和内部兼容标识，新增测试或发布文档也不会自动改变程序。v1.0.2 的默认语音键为 **右 Ctrl**、默认数据根以发布说明和包内实际配置为准；不要从这份较旧公开源码推断已上传二进制里的全部行为。
- **13 张截图是原始图片附件，未编辑图像。** 实拍中的左 Ctrl、模型路径、示例数据和历史名称属于拍摄时的界面，不是 v1.0.2 的全部默认值。首页收录 8 张原图的逐页介绍；清单见[截图索引](SCREENSHOTS.md)。

## 本次核验范围与签名路线

本次核对包括四个发布文件的字节长度与 SHA-256、便携 ZIP 的 CRC 和条目、便携主程序与 MSI 的 Windows 签名查询、MSI 产品属性，以及公开仓库上传后的内容回读。数据迁移条件、资源目录、安装启动与听写的验证来源分别见版本发布说明和包内文档；本次上线没有重新编译、重新签名、安装运行或实测真人录音、全局热键、文字注入及在线模型下载，不把历史验证写成对这些操作的独立复验。

以后接入公开构建、SignPath Foundation 或其他代码签名时，应先使公开源码与拟发布版本对应，建立可追溯的构建，再配置并验证实际签名链。实际签名结果出来之前，本页不把申请、证书、Publisher 或时间戳当作已有状态。

## 反馈

可通过仓库 Issues 报告问题或核对文档。附上版本、最小复现步骤、显卡与脱敏日志，不要公开发布令牌、私钥、证件材料、录音、个人设置或未脱敏的听写原文。
