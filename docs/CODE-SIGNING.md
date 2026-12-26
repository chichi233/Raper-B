# RaperB 下载与文件校验说明

更新日期：2026-12-26。适用于 RaperB v1.0.1 的 GitHub Releases 附件。

## 当前发布状态

- 官方下载只放在 [GitHub Releases](https://github.com/chichi233/Raper-B/releases) 的 `v1.0.1` 条目中。源码仓库只保存源代码与构建配置，不保存大型模型、推理引擎或发行包。
- 本次发布的是现有的 Windows x64 MSI 安装包和既有便携版 ZIP 的原始字节分卷，均为**未签名版本**。MSI 在 Windows 上的 Authenticode 状态为 `NotSigned`；便携版 ZIP 及分卷没有代码签名。
- 项目当前未接入任何云端代码签名服务，没有签名凭据或签名产物。免费签名服务的发布者名称、HSM、时间戳等说明不适用于本次发布。
- 未签名意味着 Windows 无法核对发布者身份，可能在下载或运行时显示 SmartScreen 或“未知发布者”提示。SHA-256 可用于核对下载文件是否与发布值一致；校验和无数字签名一样，都不是安全审计或安全保证。

## v1.0.1 发布文件

| 文件 | 字节数 | SHA-256 |
| --- | ---: | --- |
| `RaperB-1.0.1-Windows-x64.msi` | 4,268,032 | `81a3a96c66b38c4444dbf108f6f268c439c3d909092623fe476b6e90a4038ffb` |
| `RaperB-Portable-v1.0.1-win-x64.zip.part.001` | 1,980,000,000 | `4cd66e168b18df73f59f177f07451e10b89ae41d006baded98ee8ba6c838475a` |
| `RaperB-Portable-v1.0.1-win-x64.zip.part.002` | 1,980,000,000 | `4e8b9bd3a03e0939c8b31e54f6ad1ae87d7f859f0f214adb2604d3e9ecdf6b33` |
| `RaperB-Portable-v1.0.1-win-x64.zip.part.003` | 1,955,721,058 | `1a79d9572f37af11cd6073275f130f4ec4e4f6111f594ca064a08a234f588083` |
| 合并还原后的 `RaperB-Portable-v1.0.1-win-x64.zip`（不作为单独附件上传） | 5,915,721,058 | `53433728b724ee35b162c3bad55b89468c40035c7ec9b3db3afdf839ba532d76` |

GitHub Releases 单个附件上限为 2 GiB，因此便携版原 ZIP 被按顺序切成三卷。分卷是原文件的连续字节，不是三个独立压缩包；三卷都要下载，合并后与原始 ZIP 的 SHA-256 相同。发布条目还附带 `SHA256SUMS.txt`，四个发布文件各有一个同名加 `.sha256` 后缀的校验文件，内容与上表一致。

## Windows 上核对

在下载目录打开 PowerShell，逐个计算哈希并与发布值比较（不区分大小写）：

```powershell
Get-FileHash .\RaperB-1.0.1-Windows-x64.msi -Algorithm SHA256
Get-FileHash .\RaperB-Portable-v1.0.1-win-x64.zip.part.* -Algorithm SHA256
```

确认三卷均无误后，用下面的命令按 `001`、`002`、`003` 的顺序原样合并，再核对还原后的 ZIP：

```powershell
cmd /c copy /b RaperB-Portable-v1.0.1-win-x64.zip.part.001+RaperB-Portable-v1.0.1-win-x64.zip.part.002+RaperB-Portable-v1.0.1-win-x64.zip.part.003 RaperB-Portable-v1.0.1-win-x64.zip
Get-FileHash .\RaperB-Portable-v1.0.1-win-x64.zip -Algorithm SHA256
```

应得到 `53433728b724ee35b162c3bad55b89468c40035c7ec9b3db3afdf839ba532d76`。也可以在支持 `sha256sum -c` 的环境中对 `SHA256SUMS.txt` 校验；其中合并后 ZIP 的哈希在注释里，方便手动核对。

MSI 的签名状态可以用下面的命令查看；`v1.0.1` 当前显示 `NotSigned`：

```powershell
Get-AuthenticodeSignature .\RaperB-1.0.1-Windows-x64.msi | Format-List Status, StatusMessage
```

## 构建与发布方式

`.github/workflows/release.yml` 在 GitHub 托管的 `windows-latest` 上运行测试并构建未签名的 x64 MSI，仅作为临时 CI Artifact 保留 7 天供检查。它不会提交签名请求，也不会在打标签时自动发布或覆盖 GitHub Releases。正式附件由维护者核对字节数和 SHA-256 后附加到 GitHub Releases。

仓库中的 `pack/sign.ps1` 是可选的本机签名助手，只读取调用者环境提供的证书；本项目不附带证书或私钥，本次发布也没有使用它。其他个人或第三方自行重打包的文件不属于上述发布文件。

## 问题反馈

有关构建来源或校验的疑问可通过仓库 Issues 提出。请勿在公开 Issue 中粘贴令牌、私钥、个人证件或未脱敏的录音与听写内容。
