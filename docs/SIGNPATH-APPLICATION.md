# SignPath Foundation 申请资料（待提交草案）

更新：2026-12-26。这是仓库公开资料和申请填写的草稿，不是 SignPath 的批准、项目编号或接入凭证。实际提交前核对事实，个人真实姓名、邮箱、同意条款及隐私授权由 GitHub 账号持有者本人完成；不要写进公开仓库。

## 已核对的项目事实

| 项目 | 当前值 |
| --- | --- |
| 项目名 | RaperB（话痨熊） |
| 唯一公开维护者 | [@chichi233](https://github.com/chichi233) |
| 源码仓库 | https://github.com/chichi233/Raper-B |
| 默认分支 | `main` |
| 可见性和许可 | Public；[Apache License 2.0](../LICENSE)，未提供商业双许可 |
| 软件用途 | Windows 本地语音听写，可选连接用户指定的兼容服务做翻译 |
| 技术栈 | Rust、Tauri 2、Windows x64，前端资源内嵌 |
| 持续构建 | `.github/workflows/release.yml`，GitHub 托管 `windows-latest` |
| 主要维护者的维护历史 | 仓库为 2026-12-26 新建的个人维护开源项目；尚无社区规模或长期使用记录 |

## 官方申请页对应信息

- **Project name：** `RaperB (话痨熊)`
- **Repository URL：** `https://github.com/chichi233/Raper-B`
- **Homepage URL：** `https://github.com/chichi233/Raper-B#readme`
- **Download URL：** `https://github.com/chichi233/Raper-B/blob/main/docs/CODE-SIGNING.md`。此公开页说明用途与当前签名状态；没有签名发布时明确写明尚未获得签名，不把 CI 包当正式版。
- **Privacy Policy URL：** `https://github.com/chichi233/Raper-B/blob/main/docs/PRIVACY.md`
- **Wikipedia URL：** 可留空；当前没有百科条目，不编造。
- **Tagline：** `Open-source Windows voice dictation with local inference and optional user-configured translation.`
- **Category：** `Productivity / Accessibility`（按表单可选值选择最接近项；若只有单一类别，选 Productivity）。
- **Description（约 300 字符以内，提交前按字段限制校对）：**

  > RaperB is an Apache-2.0 Windows dictation app written in Rust with Tauri 2. It types editable speech results at the cursor and offers optional translation through a user-configured service. CI builds an MSI and is prepared to hand it to SignPath for Foundation signing. Engines and models are downloaded separately at runtime, not bundled or signed by us.

- **Reputation：** 以提交当日的 GitHub 数据或可核验的用户案例填写；当前仓库 0 星、0 fork、0 个公开 Release，尚无长期使用记录。不要把 CI 成功或签名代码存在当作项目信誉。
- **Maintainer Type：** `Individual`。
- **Build System：** `GitHub Actions`。
- **Primary Discovery Channel：** 如有已发布的介绍渠道，按真实渠道填写；目前无可核验的渠道，可留空或向审核方说明新项目。
- **First name / Last name / Email / Company：** 由维护者本人在表单中填写真实信息；Company 如不适用可留空。这里不保留个人邮箱或代填身份。

## 提交前核对

1. 本人阅读当前 [SignPath Foundation 条件](https://signpath.org/terms.html)及表单里的行为准则。表单要求同意时由本人决定；不能把未阅读或未同意写成已同意。
2. 表单询问收集、签名密钥存储或营销联系时，逐项按自己的意愿选择；不要默认接受非必要营销。需要处理个人资料时，只通过 SignPath 官方表单提交。
3. 核对公开页面写明当前未获签、谁维护、签字审批角色、下载位置、隐私与第三方组件。README 的签名政策是拟采用目标；不得写“已获批准”“SignPath 是我们的签名服务供应商”或“下载即已签名”。
4. 官方条款要求实际维护、公开可核验构建、每次发布人工审批、GitHub 与 SignPath 账号多开多重验证。若审核方进一步核对发布状态或维护历史，应诚实回答并按其答复补足条件，不伪造热度、Release、时间戳或评审。
5. 收到批准邮件后，由本人创建或登录 SignPath、设置 MFA，再按邮件返回的真实身份创建 Project、Origin、Signing Policy 并取回 ID/slug。审批前不创建假的 Secret，也不触发签名轮询。

## 审批后的真实配置顺序

1. 以控制台实际项目设置为准：GitHub 仓库 `chichi233/Raper-B`、默认分支 `main`，发布分支/标签规则要和审批范围一致；策略为需维护者人工审批。Origin 只允许批准的发布触发器。
2. 上传并验证 `.signpath/artifact-configuration-msi.xml` 能识别真实 MSI 中的 `RaperB.exe` 和内层、外层签名步骤。配置若不同，以控制台校验为准，不先宣称已签内层。
3. 只把最小提交权限令牌存为 GitHub Actions Secret `SIGNPATH_API_TOKEN`；仓库 Variables 保存控制台实际给出的 organization ID、project slug、signing policy slug、artifact configuration slug。任何令牌都不写入源码、日志、命令或公网页面。
4. 先执行一次测试流程。在 SignPath 确认确有请求，批准后等待签名返回；下载签好的 MSI 并检查外层、内嵌可执行文件、发布者、可信时间戳和校验和。失败时保存错误特征、修复后重新走验证流程。
5. 真实验签全部通过才以版本标签发正式版，再核对 Release 只有已验签的产物及新校验和。SignPath Foundation 的免费版公开名称并非质量保证或信誉替代品。

## 官方依据

- https://signpath.org/apply.html
- https://signpath.org/terms.html
- SignPath artifact-configuration 文档：https://docs.signpath.io/architecture/artifact-configuration/
