# RaperB 下载与文件校验说明

更新日期：2026-12-26。适用于 RaperB v1.0.1 的 GitHub Releases 附件。

## 当前发布状态

- 官方下载只放在 [GitHub Releases](https://github.com/chichi233/Raper-B/releases/tag/v1.0.1) 的 `v1.0.1` 条目中。源码仓库只保存源代码与构建配置，不保存大型模型、推理引擎或发行包。
- 本次只发布现有的 Windows x64 MSI 安装包及对应的校验文件，均为**未签名版本**。MSI 在 Windows 上的 Authenticode 状态为 `NotSigned`。
- 当前不发布便携版，也不提供分卷压缩包。安装包首次使用时，由应用内入口按需下载推理引擎和模型。
- 项目当前没有接入云端代码签名服务，没有签名凭据或签名产物。免费签名服务的发布者名称、HSM、时间戳等说明不适用于本次发布。
- 未签名意味着 Windows 核对不到发布者身份，可能在下载或运行时显示 SmartScreen 或“未知发布者”提示。SHA-256 用于核对下载文件是否与发布值一致；校验和与数字签名不同，都不是安全审计或安全保证。

## v1.0.1 发布文件

发布页只有以下两份附件：一个安装包，以及一个只包含安装包 SHA-256 的校验文件。

| 文件 | 字节数 | 用途 / SHA-256 |
| --- | ---: | --- |
| `RaperB-1.0.1-Windows-x64.msi` | 4,268,032 | Windows x64 安装包；SHA-256：`81a3a96c66b38c4444dbf108f6f268c439c3d909092623fe476b6e90a4038ffb` |
| `RaperB-1.0.1-Windows-x64.msi.sha256` | 95 | 纯文本校验文件，内容为本表上一行的哈希值和安装包文件名。 |

## Windows 上核对

在下载目录打开 PowerShell，计算安装包的 SHA-256（不区分大小写）：

```powershell
Get-FileHash .\RaperB-1.0.1-Windows-x64.msi -Algorithm SHA256
```

`Hash` 应等于 `81a3a96c66b38c4444dbf108f6f268c439c3d909092623fe476b6e90a4038ffb`，并与发布页附带的 `.sha256` 文件内容一致。安装包的签名状态可以用下面的命令查看；`v1.0.1` 当前显示 `NotSigned`：

```powershell
Get-AuthenticodeSignature .\RaperB-1.0.1-Windows-x64.msi | Format-List Status, StatusMessage
```

## 构建与发布方式

`.github/workflows/release.yml` 在 GitHub 托管的 `windows-latest` 上运行测试并构建未签名的 x64 MSI，仅作为临时 CI Artifact 保留 7 天供检查。它不会提交签名请求，也不会在打标签时自动发布或覆盖 GitHub Releases。正式附件由维护者核对字节数和 SHA-256 后附加到 GitHub Releases。

仓库中的 `pack/sign.ps1` 是可选的本机签名助手，只读取调用者环境提供的证书；本项目不附带证书或私钥，本次发布也没有使用它。其他个人或第三方自行重打包的文件不属于上述发布文件。

## 问题反馈

有关构建来源或校验的疑问可通过仓库 Issues 提出。请勿在公开 Issue 中粘贴令牌、私钥、个人证件或未脱敏的录音与听写内容。
