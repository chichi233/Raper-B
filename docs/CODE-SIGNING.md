# RapBear v1.0.1：下载、版本与签名说明

更新日期：2026-12-27。本文对应 [v1.0.1 发布页](https://github.com/chichi233/Raper-B/releases/tag/v1.0.1)；功能与从源码构建的方法见[中文首页](../README.md)和[English README](../README.en.md)。

## 当前发布什么

- **x64 安装版**：`RapBear-1.0.1-Windows-x64.msi`，4,280,320 字节。MSI 属性中的 ProductName、Manufacturer 均为 `RapBear`，ProductVersion 为 `1.0.1`。安装范围是单机所有用户，默认安装至 `C:\Program Files\RapBear`，需要管理员权限；开始菜单快捷方式名为 `RapBear`。
- **x64 便携版**：`RapBear-Portable-v1.0.1-win-x64.zip`，4,946,365 字节。解压后使用 `RapBear-Portable-v1.0.1-win-x64\RapBear.exe`。压缩包含主程序、说明、许可及默认的便携数据；不含模型、推理引擎或 WebView2。
- 两项发布物各有同名的附加 `.sha256` 文件。文件哈希用于确认下载到的字节；它们不提供数字签名，也不用于证明发布者身份。

## 当前是否签名

| 对象 | 2026-12-27 的检查结果 |
| --- | --- |
| v1.0.1 MSI | Windows `Get-AuthenticodeSignature` 返回 `NotSigned`。 |
| 便携版包内 `RapBear.exe` | 解压到临时目录后返回 `NotSigned`。 |
| 便携版 ZIP 本身 | ZIP 是归档格式，不按 Authenticode 给其中的每个文件签名；包内主程序也已单独检查，结果为 `NotSigned`。 |

本版本没有 Authenticode 代码签名、证书链或签名时间戳可供验签。Windows 可能显示 SmartScreen 或未知发布者提醒；不能把哈希一致、文件名中有 RapBear 或 Windows 的“没有检测到问题”当成签名。SignPath Foundation 远程签名尚未接入；没有私钥、证书、PFX 或 API Token 随包发布。

## 怎么核对下载

在 PowerShell 中进入下载目录，将每个 `.sha256` 文件与对应安装包放在同一目录：

```powershell
Get-FileHash .\RapBear-1.0.1-Windows-x64.msi -Algorithm SHA256
Get-FileHash .\RapBear-Portable-v1.0.1-win-x64.zip -Algorithm SHA256
Get-Content .\RapBear-1.0.1-Windows-x64.msi.sha256
Get-Content .\RapBear-Portable-v1.0.1-win-x64.zip.sha256
```

哈希应与[发布页](https://github.com/chichi233/Raper-B/releases/tag/v1.0.1)上的同名 `.sha256` 文件一致。下载完整性不能补足代码签名或来源认证。

## 名称、源码与截图的实际状态

- **对外名称统一为 RapBear。** MSI 的产品名与厂商标为 `RapBear`，安装快捷方式指向该名称。仓库项目名、显示页和文档也统一使用 RapBear；仓库地址中的历史拼写保持不变，避免破坏已有链接。
- **安装包不是由当前公开仓库的 CI 构建的。** v1.0.1 由维护者在本地编译、封装后手动发布。现有 [Windows build and tests 工作流](../.github/workflows/release.yml)只运行测试，不上传安装包、不提交云签请求、不创建 Release。
- **公开源码与发布包不是完全相同的快照。** 当前公开源码仍含旧界面文案、托盘文案与内部兼容标识，也保留 `hlz` 等旧内部名称；不要据此声称公开源码与发布包逐字一致。MSI 属性和外层版本信息是本次实际从发布文件读取的；不把历史构建报告写成独立复验。
- **13 张截图是原始附件，未修改图像。** 其中 12 张界面图是在窗口仍显示旧名称时拍摄的；部分还显示本机示例路径或演示数据。它们只用于展示界面，不代表统一的最终文案或通用环境。首页收录 8 张原图并按页面分组介绍，其中常规页同时展示浅色与暗色；各图内容与留存见[截图索引](SCREENSHOTS.md)。
- **v1.0.1 的主程序文件属性**中仍可看到历史 ProductName / FileDescription，MSI 属性和开始菜单显示 RapBear。不要把旧兼容名称当作独立安装包或截图的额外发行版。

## 发布核验范围与后续签名路线

本次核对包括：源发布包与将上传文件的字节长度和 SHA-256、MSI 属性、Windows 签名查询、便携 ZIP 的 CRC 和包内路径、主程序属性及 SHA-256，以及公开页面下载附件回读。没有在本轮重新编译、重新签名或重新运行安装/卸载与听写；不能把历史验收等同于对当前上传物的独立功能测试。

后续采用公开构建与 SignPath Foundation 签名时，应先让公开源码与拟发布版本对应，建立可追溯的 CI 构建，再配置 SignPath 项目、签名策略与一次性审批并回读已签名包。具体接入代码或实际签名结果，必须在完成后另行列出。本文不把计划中的证书、时间戳或 Publisher 当作现有状态。

## 反馈

可通过仓库 Issues 报告问题或核对文档。附上版本和最小复现步骤，不要公开发布令牌、私钥、证件材料、录音或未脱敏的听写原文。
