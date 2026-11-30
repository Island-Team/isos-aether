# IsOS 软件包管理器

软件包名称使用发布者／软件包命名空间，例如 `vendor/custom`；`{id, version}` 选择准确发行。这独立于执行归属方和节点位置：包可以在 `ei` 或 `eos` 下声明受支持类型，无需更改包 ID。`lib/custom.so` 等载荷相对路径是包内文件，不是节点路径。参见[标识符作用域][doc:sdk.node.namespaces]与[发行契约][doc:sdk.package.package-release-contract]。

[编写软件包][doc:sdk] · [清单与贡献契约][doc:sdk.package] · [首次使用][doc:isos.first-use] · [English][doc:packages:en]

IsOS 安装并验证精确软件包版本，公开其节点与资源声明，再将选中的贡献准入图。安装不会选择节点、Apply 图、启动工作进程或授权运动。已保存图固定一个精确 `{id,version}`；选中的 EI 或 EOS 运行时还会分别验证实现和路线。本页解释管理器行为与 CLI。软件包作者从 SDK 开始；精确清单字段只在编写契约中定义。

## 验证与选择

管理器选择版本及主机兼容资产，检查元数据、声明长度和 SHA-256 摘要，拒绝不安全归档路径和链接，验证贡献与资源，并在发布存储项和回执前暂存结果。失败会拒绝发布，不会安装部分字节。即使版本已验证，缺少归属方、ABI、能力、资源或路线仍可能使其无法用于选中图。

```mermaid
flowchart LR
  D[发现或选择源码] --> V[验证精确版本与载荷]
  V --> S[发布本地存储和回执]
  S --> G[在图中选择精确引用]
  G --> A[验证归属方并Apply修订]
  A --> R[重新检查输入并Run]
  R --> T[检查与Stop]
```

Apply 检查精确引用、注册类型位置、设置、资源身份与归属方路线声明，并记录选中软件包配置和外部依赖的指纹。Run 与 Restart 在启动验证过的入口前重新检查输入。新版本并排安装，不自动修改图引用或现有工作进程。卸载保护 profile 选择、已应用部署图文件和活动运行中的精确引用。任意未应用图池草稿不在扫描范围内；将其需求登记到 profile 可保留所需版本。

管理器递归解析精确软件包依赖，拒绝循环及版本冲突；当前没有签名注册表信任根或通用离线信任缓存。软件包名、发布者和可执行文件名不会选择特殊运行时解析器。机制和限制见[软件包准入设计][doc:design.isos.pkg]。

<a id="launch-profiles"></a><a id="doc-packages-profiles"></a>

## 启动 profile

启动 profile 从共享存储中为每个软件包 ID 最多选择一个版本。需要不同版本的图使用不同 profile。各 profile 隔离配置、部署状态、日志和套接字；软件包发行版在共享存储中并排保留。同时运行多个 profile 时，需在归属方配置中指定不同的 HTTP/UI 端口；profile 选择不会分配公开端口。[图契约][doc:sdk.node.requirements]定义保存需求与产品版本边界。

```sh
isos -v
isos profile create demo --graph /absolute/demo.nodes.json
isos profile create robot --path /absolute/robot-profile \
  --store /absolute/package-store --graph /absolute/robot.nodes.json
isos profile list
isos profile show demo
isos --profile demo pkg install --graph /absolute/demo.nodes.json
isos --profile demo config validate /absolute/demo.nodes.json
```

命名 profile 默认位于 `${XDG_DATA_HOME:-~/.local/share}/island/isos/profiles/<name>`。自定义 home 和 store 路径必须是绝对路径。默认共享存储沿用用户软件包安装位置。创建 profile 记录图需求并绑定图，不下载软件包、Apply 或启动。 图复制到 `<profile-home>/config/graph-pool/profile.nodes.json`，并绑定到部署 `default`；Apply 使用此图池文件及其 SHA-256 修订。`profile show NAME` 报告 home 和 store 路径。`--profile NAME` 在读取配置及启动子进程前选择 home；不能与显式 `ISOS_HOME` 同用。不指定 `--profile` 时保留现有 home 选择方式。

安装将当前 IsOS 版本与图需求比较，并验证各包声明的兼容性。`-v`、`-V` 和 `--version` 报告产品版本；帮助和版本命令不初始化 home。profile 为当前产品程序选择软件包；需要其他兼容 IsOS 程序时显式执行[产品升级](#updates-upgrades-and-removal)。

安装后按[首次使用][doc:isos.first-use]配置软件包、验证、Apply 已保存修订，再 Run。同一 profile 的所有已应用部署必须使用一致的软件包版本。只能在停止时更改选择，更改后需重新 Apply。profile 的目录和执行只接受选中版本。`pkg list` 仍是共享存储清单，可显示其他已安装版本；出现在清单中并不表示选中。安装失败保留先前选择，但已完成的独立下载可保留在缓存中。

## 发现与检查

示例 ID 仅为说明，请替换为真实已验证版本。`latest` 是发现便利功能，不是已保存图引用。

```sh
isos pkg search camera
isos pkg info vendor/camera --version 1.0.0
isos pkg list --json
isos pkg node-sets
```

search 和 info 查询目录；本地 list 报告已安装回执。在线发现与本地兼容性不同。安装前阅读平台、来源、契约和归属方需求。本地验证使用构建内置支持映射及选中归属方能力回复，不依赖 GitHub 查询来决定兼容性。

## 安装、链接与验证

目录安装预览精确资产，并要求规定的资产绑定同意。脚本批准必须使用该预览返回的摘要；其他摘要不能批准不同字节。

```sh
isos pkg install vendor/camera --version 1.0.0
isos pkg verify /absolute/release.json /absolute/payload.tar.gz
isos pkg install --manifest /absolute/release.json --asset /absolute/payload.tar.gz --allow-unapproved
```

`pkg verify` 验证传入的清单/归档组合，不修复已安装存储。Apply 和 Run 分别验证选中的已安装回执及字节。

重复安装同一健康发行版会验证并复用其字节。修复损坏且无引用的发行版时，使用 `isos pkg install vendor/camera --version 1.0.0 --reinstall`，必须匹配原验证发行元数据与资产摘要。同一 ID/版本下变化的元数据会被拒绝。修复仍要求下载批准及引用保护；`--reinstall` 不能与 `--graph` 或 `--source` 同用。开发版本需要再次显式执行源码安装命令来准备修改后的文件。

开发时可链接显式清单与载荷目录，或从源码检出安装：

```sh
isos pkg link vendor/camera 1.0.0 /absolute/payload --manifest /absolute/release.json
isos pkg install --source /absolute/package-checkout --version source --allow-source-build
```

链接记录接受的元数据与载荷指纹；修改链接字节后需要显式重新链接。源码安装使用磁盘上的当前目录，包括未提交修改及没有 Git 的目录；提交身份不限制开发构建。Apply 和 Run 复用已准备且验证的字节。只有显式源码安装才构建当前磁盘内容并验证产物；构建失败保留旧候选并拒绝操作。目录包不会静默切换到源码检出。

**源码选择：** `pkg list` 在实际版本旁显示软件包来源标签（`release`、`source` 或 `link`）。开发时先通过上面的显式源码安装命令登记目录，然后在软件包引用及图 requirements 摘要中使用 `"version":"source"`。此选择使用磁盘上已安装且验证的文件，产物仍保留数字版本。绑定缺失会拒绝准备，不回退到目录发行版。

**软件包图注册表：** 检查已安装且验证的软件包，然后将其中一个图导入为新草稿：

```sh
# 替换示例软件包 ID、版本和包内图名称。
isos pkg graphs vendor/camera 1.0.0
isos pkg install-graph vendor/camera 1.0.0 demo --name camera-demo
```

管理器先展示合并安装预览并获得批准，准备图的软件包依赖，再创建新的图池文件。已有名称被拒绝，保留本地编辑。随后配置、验证草稿，按首次使用流程 Apply 保存修订并 Run；导入本身不 Apply 或 Run。

**安装批准：** 下载或构建前递归解析精确发行依赖。预览显示软件包操作、总下载字节、安装/峰值额外磁盘上界及可用空间。未知归档上界和源码构建空间显示为未知。检查并批准完整计划；非交互调用通过 `--approve-plan` 提供摘要，计划变化后需重新批准。

<a id="sync-exact-graph-pins"></a><a id="doc-packages-sync-exact-graph-pins"></a>

## 同步图的精确版本

修改图中的精确软件包版本后，在验证和 Apply 前同步这些发行版：

```sh
isos pkg install --graph /absolute/path/to/graph.nodes.json
# 现有等价命令：
isos pkg sync --graph /absolute/path/to/graph.nodes.json
```

`pkg install --graph` 与 `pkg sync --graph` 共用精确版本准备路径；图安装不可与单包安装参数组合。手工编辑图后，先执行 `isos pkg requirements --graph /absolute/path/to/graph.nodes.json` 显式刷新保存汇总。此命令原子更新需求，并拒绝冲突的软件包版本。

Sync 读取图，不修改文件字节或版本引用。它验证已安装发行版，并安装缺失的精确版本；不会解析 `latest` 或升级版本引用。缺失目录包沿用现有精确工件预览与摘要批准，非交互批准使用 `--approve-download '<approval-digest>'`，可重复传入以批准多个精确工件。

显式执行 `pkg install --source /absolute/package-checkout --version '<exact-version>' --allow-source-build` 成功后，会在本地 `config/package-sources.json` 登记软件包级源码绑定，记住为该软件包 ID 构建该检出的授权，包括后续图选择的缺失版本。Sync 只为缺失版本使用该绑定，已有源码安装直接复用已验证文件，不重新构建；不会从其他版本的回执推断检出，也不搜索附近目录。已有源码安装需显式重新安装一次，以登记绑定。选定检出构建当前磁盘内容，且必须产出请求的精确版本；绑定的源码构建失败保留旧候选并拒绝同步，不回退到目录。已安装的已批准目录版本保留其已验证字节，不切换到源码。登记后 sync 无需额外源码构建参数。

本地绑定文件只有 `sources` 对象，将软件包 ID 映射到绝对检出目录。文件缺失表示没有绑定；最多 256 个绑定、1 MiB。只在选中某个绑定时检查检出目录是否存在和构建结果身份；未选中的失效目录不影响同步。显式源码安装可以替换同一软件包 ID 的绑定。多软件包同步逐个发布已验证发行包；后续失败不回滚已成功安装的独立发行包，也不修改图或活动运行。

同步是显式准备步骤；预览与管理器 Apply 不从网络获取软件包。同步不配置软件包、不 Apply 图，也不启动工作进程。先为新安装的各精确版本导入或编辑配置，再验证已保存图的精确修订并 Apply，然后 Run。

<a id="doc-packages-configure-and-compose"></a>

## 配置与组合

部署本地软件包 TOML 位于已验证载荷外，并按精确引用隔离。已验证描述符定义允许值与服务。可使用编辑助手或带修订检查的导入：

```sh
isos pkg configure vendor/camera@1.0.0
isos pkg config show vendor/camera@1.0.0
isos pkg config validate vendor/camera@1.0.0 /absolute/local.toml
# 将此值替换为 config show 返回的当前配置修订。
PACKAGE_CONFIG_REVISION="REPLACE_WITH_CURRENT_REVISION"
isos pkg config import vendor/camera@1.0.0 /absolute/local.toml \
  --revision "$PACKAGE_CONFIG_REVISION"
```

拒绝编辑会保留已保存配置；内容不变的保存不会创建修订。`configure --service '<service-instance>'` 可提供该服务已验证的配置助手，其声明与准入由 SDK 定义。配置变化后必须重新 Apply 才能 Run。

**组合预览：** 在目标图上预览软件包节点集：

```sh
# 替换软件包、节点集、目标图及值文件；无需覆盖值时省略 --values。
isos pkg preview-set vendor/camera 1.0.0 camera-set /absolute/graph.nodes.json \
  --values /absolute/values.json
```

预览保留已有节点身份；新增身份冲突时加后缀，并改写新增集合内部引用。预览不发布图，也不证明就绪。按 [IsOS 首次使用][doc:isos.first-use]验证、保存、Apply，检查归属方状态与日志后再使用选中节点，最后执行受治理 Stop。

<a id="updates-upgrades-and-removal"></a>

## 更新、升级与删除

```sh
isos pkg update
isos pkg upgrade vendor/camera
isos pkg uninstall vendor/camera 1.0.0
# 现有等价命令：
isos pkg remove vendor/camera 1.0.0
```

卸载从存储移除未引用的精确发行版。已登记 profile 选中、已应用部署或活动运行使用的版本会被拒绝；无法检查引用状态时也拒绝。移除不编辑图，不自动选择其他版本。

卸载前解除 profile 依赖：先 Stop 部署及管理器，保存不再含该包节点及适配器引用的图，再运行 `isos --profile NAME pkg install --graph FILE` 同步选择。重新启动前应对已保存图修订重新 Apply，再卸载无用的精确发行版。共用该发行版的其他 profile 也必须解除引用。选择变化会使先前 Apply 失效，不会暗中改变运行中的部署。

更新发现从每个已验证包 ID 的最高已安装稳定版本开始，检查连续已批准补丁版本，在首个不存在补丁或 32 次请求后停止。upgrade 重新检查清单并重新获取精确版本，再执行资产绑定批准与安装，不改写图引用。显式选择新引用、验证并 Apply，检查 Run 和 Stop 后才能删除无引用旧版本。

产品更新独立：`isos update` 查询统一产品已发布版本，`isos upgrade [version]` 安装其中一个。它们不证明任意图或软件包兼容。产品安装与升级见[首次使用][doc:isos.first-use]；已记录版本变更见[变更记录][doc:versions]。

<a id="qualification-and-publication"></a><a id="doc-packages-qualification-and-publication"></a>

## 资格检查与发布

当前 checked-release 实现只接受规范 `0.2.x` 包版本。选择包仓库连续 `v0.2.x` 的下一补丁（从 `0.2.0` 开始），并证明精确目录版本未被使用；下例使用首个候选 `0.2.0`；已有包需替换为允许的下一补丁。此限制属于检查发布流程，独立于产品版本和一般清单示例。作者使用预期图和部署本地配置，在隔离输出目录中检查候选：

```sh
isos pkg check --source /absolute/package-checkout --version 0.2.0 \
  --output /absolute/empty-check-directory --graph /absolute/candidate.nodes.json \
  --package-config /absolute/local.toml
isos pkg release --checked /absolute/empty-check-directory
```

schema `0.2.1` 检查要求 `--package-config`，且图必须覆盖每个已声明运行服务；旧 schema 检查拒绝该选项。schema `0.2.2` 仅在清单声明 `package_config` 时要求 `--package-config`，否则拒绝该选项。其检查发布仍使用现有面向服务的托管重放，不能满足重放的候选会被拒绝。

资格要求由[软件包契约][doc:sdk.package.verified-package-admission]定义。

纯 EI／原生 v1 扩展包可通过受支持归属方接口安装、链接和运行，但当前没有受支持的检查发布重放。各必需重放可重复 `--graph`；源码构建输出契约由 SDK 定义。资格要求精确构建、接口和归属方准入、成功托管重放、日志及确认 Stop。部分重放或本地安装不构成资格。`release --checked` 使用已记录的检查资产，不重建不同字节。已发布源码标签与资产不可变。

底层 `pkg upload '<manifest>' '<asset>'` 与 `pkg publish --manifest '<file>'` 仅保留用于旧 `0.1.0` 清单兼容；它们拒绝`0.2.0`、`0.2.1`、`0.2.2` 清单，后者必须使用合格的 `pkg release --checked`，不能替代候选资格或发布审查。编写变更时遵守 [SDK 软件包契约][doc:sdk.package]与[仓库贡献流程][doc:contributing]。

<a id="authentication"></a>

## 发布认证

`isos auth login` 使用 GitHub OAuth Device Flow，请求 `user:email`，并将临时 GitHub 令牌交换为 Island-port 访问与刷新凭据。GitHub 令牌不持久化；Island-port 凭据保存在 IsOS 配置目录仅所有者可读的 `auth.json`。`isos auth whoami` 读取账户，`isos auth logout` 撤销刷新会话并删除本地凭据。发布资格由 Island-port 决定。登录不授予仓库写权限，也不替代本地服务端 Host/Origin 准入。

## 故障与恢复

下载、摘要、归档解压或源码构建失败不能选择新图或替换健康候选。修复报告的精确引用、平台、资源、归属方能力或摘要错误，不要修改回执压制错误。

> **提示：** 链接树变化后显式重新链接；配置或选中可执行文件变化后重新 Apply。

> **提示：** 运行或物理 Stop 不确定时，先按首次使用指南检查当前运行及首个就绪／故障事件，通过归属方生命周期解决后再替换。

凭据、真实硬件身份、标定、私有端点、采集和现场证据不得进入公开包与文档。使用通用合成示例与私有部署配置。完整资格命令和输出保存在忽略目录 `data/test/<run-id>/`；发布元数据只包含有界来源与摘要，不包含私有现场证据。

资格重放在 Run 成功后立即保证尝试受治理 Stop，包括写入重放证据期间发生的失败。命令携带精确声明的 Dispatcher 与部件身份。各重放作用域仅回收自己启动的归属方服务（包括尚待完成的启动）；已连接的现有归属方仍由原管理器监督。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [文档地图][doc:docs]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：docs_cn</summary>

浏览本目录的文档及下级目录。

- [仓库](../README_cn.md)
- 同级文档：
  - [文档地图](README_cn.md)
  - [系统架构](architecture_cn.md)
  - [仓库变更记录](changelog_cn.md)
  - [共享契约与源码资源](contract_cn.md)
  - [贡献指南](contributing_cn.md)
  - [代码与文档规范](conventions.v2.0.1_cn.md)
  - [测试与基准结果](testing_cn.md)
- 下级目录：
  - [api/](api/README_cn.md)
  - [core/](core/README_cn.md)
  - [node/](node/README_cn.md)
  - [start/](start/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing]: <contributing_cn.md>
[doc:design.isos.pkg]: <core/isos/pkg_cn.md>
[doc:docs]: <README_cn.md>
[doc:isos.first-use]: <start/isos_cn.md>
[doc:packages:en]: <../docs/package.md>
[doc:project]: <../README_cn.md>
[doc:sdk]: <api/sdk_cn.md>
[doc:sdk.node.namespaces]: <api/sdk/node_cn.md#doc-sdk-node-namespaces>
[doc:sdk.node.requirements]: <api/sdk/node_cn.md#doc-sdk-node-requirements>
[doc:sdk.package]: <api/sdk/package_cn.md>
[doc:sdk.package.package-release-contract]: <api/sdk/package_cn.md#doc-sdk-package-package-release-contract>
[doc:sdk.package.verified-package-admission]: <api/sdk/package_cn.md#doc-sdk-package-verified-package-admission>
[doc:versions]: <changelog_cn.md>
<!-- doc-links:end -->
