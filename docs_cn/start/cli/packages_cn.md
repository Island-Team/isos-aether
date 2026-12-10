# IsOS 软件包管理器

使用 `isos pkg` 查找、安装、配置和更新软件包。先使用 `vendor/camera` 这类包 ID，再选择目录返回的精确版本。同一套命令适用于任意包 ID。使用图、节点集或配置的命令要求所选发行版提供相应贡献。

<details>
<summary>模块关系与标识</summary>

## 模块关系

作者使用 **SDK** 声明软件包贡献，例如节点、数据类型、服务、适配器、节点集和完整图。发行清单描述这些贡献并绑定归档，GitHub 托管发行资产。**软件包中心**批准发行版、提供在线目录并发布签名索引。**IsOS 管理器**验证发行版、安装到本地存储并记录回执。已保存图选择已安装的贡献。在 Check、Apply 和 Run 时，管理器与选定归属方分别准入图和路线。IsOS 归属方管理 UI 工作进程，EI 负责认知和执行流程，EOS 负责设备与命令准入。

| 标识 | 选择对象 |
| --- | --- |
| 软件包 ID，例如 `vendor/camera` | 发布者命名空间中的软件包。精确引用由 ID 和发行版本组成，已登记的开发检出使用 `source`。 |
| 软件包 UUID | 在经过审查的改名中保持稳定的谱系。命名槽使用 ID 和版本，UUID 槽使用 UUID 和版本并保留已验证的中心权限。 |
| 中心来源 ID，例如 `lab` | 本地配置的软件包中心，包含可信签名密钥和授权软件包命名空间。镜像传输原始来源的签名快照。 |
| 节点类型、数据类型和节点路径 | 节点类型声明归属方（`isos`、`ei` 或 `eos`）及其接口。数据类型标识载荷。节点路径选择图中的实例，例如 `eos/primary/hardware/base/mobile-base`。 |
| 服务、资源和节点集 ID | 包内的受管理入口、声明资源和可复用节点组合。包内相对路径选择归档中的文件。 |
| 主目录、profile 和部署 | 主目录存放本地状态。profile 选择主目录以及共享存储中的软件包引用。部署绑定已保存图及其本地软件包配置。 |

[标识符作用域][doc:sdk.node.namespaces] · [软件包契约][doc:sdk.package] · [当前版本与兼容性][doc:versions.current-version-identities] · [English][doc:packages:en]

</details>

## 软件包流程

默认 `demo` 使用内置节点。部署选择外部发行版时，使用下面的流程。

1. **查找精确发行版。** [搜索官方中心或查看签名来源](#discover-and-inspect)。
2. **准备软件包。** [审查并批准安装、验证本地归档或构建已登记的检出](#install-link-verify)。
3. **准备图。** [同步精确引用][doc:packages.sync-exact-graph-pins]，再[配置服务并组合图][doc:packages.configure-and-compose]。
4. **部署与维护。** 执行 [Check、Apply、Run 和 Stop][doc:isos.first-deployment]。变更或停用选择时参见[更新与删除](#updates-upgrades-and-removal)。

发布时先[编写和构建](#package-authoring)、[登录](#authentication)，再[验证并发布][doc:packages.qualification-and-publication]。[命令索引](#package-command-map)列出当前 CLI 和计划工作。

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

管理器递归解析精确软件包依赖，拒绝循环及版本冲突。配置的签名 Center 使用操作者固定的公钥和命名空间策略。软件包名、发布者和可执行文件名不会选择特殊运行时解析器。机制和限制见[软件包准入设计][doc:design.isos.pkg]。

<a id="launch-profiles"></a><a id="doc-packages-profiles"></a>

## 启动 profile

启动 profile 从共享存储中为每个软件包 ID 最多选择一个版本。需要不同版本的图使用不同 profile。各 profile 隔离配置、部署状态、日志和套接字；软件包发行版在共享存储中并排保留。同时运行多个 profile 时，需在归属方配置中指定不同的 HTTP/UI 端口；profile 选择不会分配公开端口。[图契约][doc:sdk.node.requirements]定义保存需求与产品版本边界。

对于绑定到 UUID 存储的图，运行 `isos --profile NAME pkg sync --graph FILE`，在 profile 中记录精确的 UUID、版本和回执摘要。此前使用相同 ID 和版本的具名槽位时也要执行此步骤。更换选定归档前须停止该 profile，随后重新 Apply。不同 Center 以不同 UUID 提供相同 ID 和版本时，使用不同 profile。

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

<a id="discover-and-inspect"></a>

## 发现与检查

将 `vendor/camera` 替换为所需包 ID，将 `RELEASE` 替换为搜索返回的精确版本。

```sh
isos pkg search camera --limit 10
isos pkg info vendor/camera --version RELEASE
isos pkg list --json
isos pkg node-sets
```

`pkg search` 和 `pkg info` 在线查询官方软件包中心。若服务器拒绝某个发行版，请按返回的诊断处理。本地 `pkg list` 报告已安装回执。搜索返回 `items` 和 `next_offset`。将非空的 `next_offset` 作为同一查询的 `--offset` 来获取后续结果。每页默认 20 条，最多 50 条。在线发现与本地兼容性不同。安装前阅读平台、来源、契约和归属方需求。本地验证使用构建内置支持映射及选中归属方能力回复，不依赖 GitHub 查询来决定兼容性。

在工作台首页使用 **发现软件包**。打开发行版详情查看平台和依赖。点击 **选择此发行版** 会把精确软件包引用填入手动安装使用的表单。然后点击 **从目录安装** 查看下载批准。

在 **发现软件包** 中<details>
<summary>签名来源、谱系与历史恢复</summary>

选择已启用的签名软件包中心，可浏览其经过验证的本地缓存。索引过期后仍可浏览。安装前，请先点击 **刷新签名索引** 再选择发行版。安装表单及下载批准会显示所选中心。点击 **使用官方在线目录** 可将手动输入的软件包引用切回默认来源。

若需分别保留名称和版本相同的软件包，在签名 Center 安装表单中选择 **按 UUID 安装**，并在批准对话框中核对 Center、UUID 和依赖计划。在 **软件包配置** 中，按 Center 和 UUID 选择已安装的发行版，再使用其 **表单** 或 **TOML** 编辑配置。要运行该发行版，请按[保存图绑定流程][doc:packages.sync-exact-graph-pins]选择该槽位。

**管理签名 Center。** 在 **发现软件包** 中打开 **管理软件包中心**，也可使用 CLI。向管理员获取来源 ID、HTTPS 地址、受信任的 32 字节 Ed25519 十六进制公钥和授权的命名空间。来源 ID 和签名索引版本必须与快照一致。

```sh
isos pkg sources add lab https://packages.example.org --public-key "$LAB_PUBLIC_KEY" --namespace lab
isos pkg sources list
isos pkg index update lab
isos pkg index list lab
```

每个授权命名空间使用一次 `--namespace`。登记来源会保存本地信任策略，刷新时会校验并缓存目录。更新失败、版本回退或内容冲突都会保留上次验证的快照。未选择签名来源时，仍可使用官方在线目录搜索和安装。

运行 `isos pkg index update`，或在界面选择 **刷新所有签名索引**，可刷新所有已启用的来源。批量响应按来源 ID 排序，显示逐来源结果和可读取的已验证缓存。任一来源刷新失败时，CLI 以非零状态退出。未启用任何来源时返回空结果，命令成功。失败来源保留已有的已验证快照，仍可浏览。传入来源 ID 可只刷新指定来源。

使用 `isos pkg sources remove lab`，或在 **管理软件包中心** 中点击 **移除源**。移除后，该来源退出发现和后续获取流程，已验证的缓存、密钥轮换见证和安装回执仍可用于离线操作和恢复。使用相同的信任配置重新添加来源时，签名修订历史继续有效。移除镜像条目前，先解除原始来源对该镜像的引用。

**高级来源配置。** 批量配置或修改已有设置时，编辑 `config/package-centers.toml` 里的 `[[sources]]` 条目。必填字段为 `id`、`url`、`public_key` 和 `namespaces`。可按需设置 `enabled`、`index_schema`、`mirror`、`rotation_proof_file` 和 `refresh_interval_seconds`。CLI 添加时也可指定这些选项。设为 `enabled = false` 后，该条目仍在来源管理中显示，但不参与发现或刷新。

**镜像与离线快照。** 为 HTTPS 镜像新增独立来源条目，并在原始来源条目中保留受信任的密钥及命名空间。运行 `isos pkg index update ORIGIN --via MIRROR` 单次通过镜像刷新，或在原始来源条目中设置 `mirror = "MIRROR"`，供 CLI 和 Web 刷新使用。镜像刷新失败时，IsOS 保留原始来源下上次已验证的索引。刷新使用原始来源的 ID、索引模式、签名密钥、命名空间和修订校验。离线更新时，保存 Center 完整的签名索引 JSON 响应，并运行 `isos pkg index import ORIGIN FILE`。查看或安装时选择原始来源 ID。安装下载的归档或使用本地 `--asset FILE` 时，IsOS 均校验原始清单及归档摘要。

使用 `isos pkg index search <source> [query]` 离线分页查找精确发行版。搜索匹配软件包 ID、发布命名空间、简介、贡献的节点和类型 ID，以及经验证的历史包名。可按归属方（`isos`、`ei`、`eos`）、贡献类型（`node`、`type`、`service`、`adapter`、`graph`）或当前产品主机是否有可选工件进行筛选。筛选先于分页。**发现软件包** 中选定签名中心后，也可使用相同的筛选条件。

```sh
isos pkg index search lab camera --owner eos --contribution node --compatible-only
isos pkg index info lab vendor/camera RELEASE
```

精确详情包含经批准的清单，以及同一签名中心和经验证名称历史下的最近精确发行版。主机可用性检查清单、产品版本与工件选择。软件包预览和 Apply 还会检查依赖与归属方要求。已过期的验证索引和旧版清单仍可浏览。搜索及详情包含来源、签名修订号、生成时间和到期时间。

**签名包名。** 发布签名包名历史与发行证明的来源可以解析经过审查的别名。使用 `--index-schema` 或 `index_schema` 匹配来源的索引模式。管理器验证已配置的密钥、命名空间和保留的修订下限。搜索会匹配有证明的发行版的新旧包名，并显示原始发行版 ID。查看精确发行版时，先直接匹配请求的 ID 和版本，再查找该精确版本的签名包名历史。可从过期但已验证的快照浏览和查看，安装和编写依赖需要未过期的快照。

使用 `isos pkg index lineage SOURCE ID VERSION` 验证精确发行版的发布者签名绑定。命令使用该 Center 配置的密钥，将证明中的 UUID、仓库和清单摘要与缓存中的精确发行版比对。若已安装发行版，还须匹配已验证的 UUID 和发行摘要。该检查会向 Center 获取最新证明。

使用 `isos pkg index transfer SOURCE UUID REVISION` 查询配置的 Center 中一条已审核的发布者转移记录。使用 `--statement FILE` 可离线验证此前获取且仍有效的签名封装。证据记录稳定 UUID、原包名和仓库、继任包名和仓库、批准时间及已接受条款的摘要。查询不会更改已安装发行版或信任来源设置。

**Center 授权交接。** 已在本地归档存储建立的 UUID，可通过 `isos pkg identity transfer UUID PROOF` 预览由当前和继任 Center 密钥共同签名的交接。先启用继任来源并配置其确切公钥，再将预览摘要作为 `--approve-plan SHA256` 传入，以在共享存储中记录交接。可用同一批准重试以确认已完成的交接。 运行 `isos pkg identity authority UUID` 可查看已验证的当前授权方及供下一次交接使用的已接受证明摘要。使用 `isos pkg identity transfer UUID --from-center SOURCE --sequence SEQUENCE` 可在同一次操作中获取已发布证明并预览。已配置的来源通过 HTTPS 提供精确证明，IsOS 仍验证相同的签名和本地授权链。运行 `isos pkg index origin-proof SOURCE UUID SEQUENCE > proof.json` 可保留证明，供离线审核或批准。缓存清单可通过安装清单校验时，`pkg index info SOURCE ID VERSION` 会提供 `receipt_manifest_sha256`。签名格式见[软件包契约][doc:sdk.package]。

已安装回执及已保存图绑定保留原有 Center 和密钥。继任来源可提供清单及资产与承诺一致的历史发行版。仍在配置中受信任的原发行方也可恢复相同的精确发行版。新发行版须由当前授权方提供。通过 `pkg bind-lineage --from-draft` 预览显式图升级，以切换到继任来源的发行版。常规 Sync 保留每个精确保存绑定。备份或恢复归档存储时，应一并保留已记录的授权历史。

**索引密钥轮换。** 保留来源 ID 及命名空间策略，在该来源条目设置继任密钥的 `public_key` 与 `rotation_proof_file`。路径可以是绝对路径，也可以相对于 `config/package-centers.toml`。使用 Center 提供的双签证明链，从本安装最初信任的密钥开始，并保留已接受项的原始内容。全新部署可同时配置当前密钥与完整证明链。通过原始来源或已配置的镜像刷新，也可离线导入继任来源的签名响应。IsOS 保留原修订为下限，直至通过验证的新修订到达。更换密钥后，原签名无法批准新安装。备份时请一并保留缓存、轮换证明和本地见证文件。软件包 UUID 的授权仍须通过各自获批的交接。

索引更新命令与本地刷新 API 共享每个来源的锁。来源可设置 `refresh_interval_seconds`（默认 86400，设为零可关闭自动刷新）。显式刷新仍包含刷新间隔为零的已启用来源。CLI 搜索和精确读取只使用磁盘缓存。本地搜索 API 可通过 `revalidate=true` 启用刷新。有缓存时立即返回旧结果并在后台刷新。无缓存时首次请求等待刷新结果。自动刷新失败后等待五分钟再重试。离线状态包含最近一次已知的成功刷新时间，并报告缓存已存在多久。

### 接纳经过审查的旧发行版

在启用 UUID 发布前发行的软件包可保留原清单及归档。已登记发布者向其 Center 提交精确旧发行版的审查请求。独立审核者核对原发布记录，并通过独立签名证明附加 UUID。当前签名索引和证明必须指向同一份原始清单。

刷新所选 Center，预览精确接纳计划，再使用返回的批准摘要运行同一命令。

```sh
isos pkg index update lab
isos pkg identity adopt vendor/camera 1.2.3 --center lab
isos pkg identity adopt vendor/camera 1.2.3 --center lab --approve-plan APPROVAL
```

离线接纳时，先在配置了同一可信来源的联网机器上保存 Center 的签名索引响应，并用 `isos pkg index historical-proof SOURCE ID VERSION` 保存证明。在离线机器导入索引，随后在预览与批准两步中都传入 `--statement FILE` 和原始归档 `--asset FILE`。批准接纳时索引及证明均须有效。证明到期后仍可离线验证已安装回执。

接纳会将已验证归档复制到 UUID 存储，并保留已有的具名安装。具名安装已有签名来源时，Center 与签名密钥必须一致。确认是同一个已验证发行版后，预览并批准复制已保存配置，再将保存的节点图绑定到 UUID 槽位。恢复已移除的旧发行版槽位时，使用已发布证明和同一精确归档。独立回执格式见[软件包契约][doc:sdk.package]。

### 通过继任 Center 恢复旧发行版

移交经审查的旧发行版前，从已验证的 UUID 槽位导出证据。若本地归档缺失，可使用原始来源的有效签名索引及证明运行 `pkg index historical-proof SOURCE ID VERSION --handoff`。可选的 `--statement FILE` 使用已保存的证明。保留输出的 `binding`，供继任 Center 的登记审核者导入。

```sh
isos pkg identity historical-evidence UUID VERSION > historical-review.json
```

两方 Center 共同签署包含历史审查记录的授权交接。将导出的 `receipt_manifest_sha256` 写入 `releases`，将 `review_sha256` 写入 `historical_reviews`，均以精确发行版本为键。两方先发布交接，再由继任审核者导入绑定。后续交接须保留所有已承诺的审查记录。

使用 `pkg identity transfer` 在现有 IsOS UUID 存储中记录交接。恢复已移除归档时，刷新或导入继任来源的签名索引，然后预览并批准 `pkg identity adopt ID VERSION --center SUCCESSOR`。离线恢复时提供其证明及原归档。现有安装保留其回执。IsOS 比对精确 UUID、清单、资产、载荷及审查记录后，可使用已授权继任来源提供的归档满足原保存图的绑定。Sync 保留保存图字节。安装输入变化后，先 Check 和 Apply，再启动部署。

</details>

<a id="install-link-verify"></a>

## 安装、链接与验证

使用包 ID 安装精确发行版，并按提示批准下载计划。下面的其他命令用于验证或安装已取得的归档。

```sh
isos pkg install vendor/camera --version RELEASE
isos pkg verify /absolute/release.json /absolute/payload.tar.gz
isos pkg install --manifest /absolute/release.json --asset /absolute/payload.tar.gz --allow-unapproved
```

<details>
<summary>使用签名来源或 UUID 槽安装</summary>

目录安装先预览精确资产，请求批准后下载。显式指定 `--center` 时，从该 Center 未过期且通过验证的缓存解析所选发行版及其全部依赖。所有引用都必须是同一快照中的精确版本。非交互安装使用 `--approve-plan` 批准绑定来源的完整计划。来源、公钥、签名快照或依赖计划变化后需要重新批准。

```sh
isos pkg index update lab
isos pkg install vendor/camera@RELEASE --center lab
isos pkg install vendor/camera@RELEASE --center lab --approve-plan <plan-digest>
```

已知 UUID 时，使用 `isos pkg install <uuid>@<version> --center <source>`。IsOS 在选中的快照内按完整 UUID 和精确版本查找，计划显示解析出的包名。命令仅接受完整 UUID，并拒绝歧义。带 UUID 的依赖要求所选发行版的 UUID 与声明一致。从本地清单与归档安装时，请先单独安装缺失的 UUID 依赖，再批准父包。参见[发行版依赖][doc:sdk.package.package-release-contract]。

在签名来源中，索引内精确匹配的 ID 和版本优先于包名重定向。已有签名包名历史时，UUID 和别名仅能选择该历史中有发布证明的发行版。登记前发布的发行版仍可通过其原始 ID 和精确版本选择。例如从 `vendor/camera` 更名为 `vendor/vision` 后，如果历史中包含相应证明，`isos pkg install vendor/vision@RELEASE --center lab` 可以选中原始的 `vendor/camera@RELEASE`。计划和安装回执使用原始发行版 ID。已保存图和依赖引用保留其精确发行版 ID，使用别名不会选中其他版本。

离线安装可通过 `--asset` 提供根软件包的精确归档，并在预览和批准时使用相同选项。IsOS 根据签名清单验证归档。已有匹配且经过验证的归档安装可复用于依赖。具名存储的每个精确 ID 和版本只有一个位置，同一引用的不同清单会引发冲突。通过签名安装的新回执记录其 Center 来源。使用 `pkg update --signed` 查看对应签名中心中的补丁候选。

**UUID 存储。** 从签名 Center 安装时，在预览和批准两步都使用 `--uuid-store`。依赖闭包中的每个发行版都须声明规范的 UUID。IsOS 在首次安装成功后记录 Center ID 和签名密钥，作为该 UUID 跨版本的授权来源。此后，即使选择不同版本，也会拒绝来自其他 Center 或密钥的安装。每个已验证归档存放于 `<store>/.identity-v1/<uuid>/<version>`。包 ID 和版本相同的发行版在 UUID 不同时可以并存。安装回执保留原始 ID 和版本，并记录 Center 来源。清单和载荷继续使用原始包 ID。

```sh
isos pkg install vendor/camera@RELEASE --center lab --uuid-store
isos pkg install vendor/camera@RELEASE --center lab --uuid-store --approve-plan <plan-digest>
isos pkg identity list
isos pkg identity verify <uuid> RELEASE
```

`pkg identity list` 和 `pkg identity verify` 离线读取已验证的 UUID 回执。普通 `pkg list` 报告具名槽位。仅含 ID 和版本的已保存图使用具名槽位。

UUID 存储支持安装带 UUID 的依赖使用历史名称的发行版。所选的签名 Center 必须证明该名称和所声明 UUID 的精确发行版。优先检查索引中 ID 和版本完全匹配的发行版，UUID 冲突时拒绝安装计划。审批前查看父包安装计划中的 `dependency_aliases` 映射。父包的安装回执也记录该映射，因此已绑定的图可以离线验证其规范依赖。保存的节点锁定使用发行版的规范名称。

如果已有签名并通过验证的具名回执记录了同一 UUID，首次安装到 UUID 存储时也须匹配该回执的 Center 和签名密钥。精确发行版的信任依据是签名 Center 对其 UUID 的声明。签名 Center 的包名历史所涵盖的软件包还须提供对应发行版证明。

</details>

`pkg verify` 验证传入的清单/归档组合，不修复已安装存储。Apply 和 Run 分别验证选中的已安装回执及字节。

重复安装同一健康发行版会验证并复用其字节。修复损坏且无引用的发行版时，使用 `isos pkg install vendor/camera --version RELEASE --reinstall`，必须匹配原验证发行元数据与资产摘要。同一 ID/版本下变化的元数据会被拒绝。修复仍要求下载批准及引用保护；`--reinstall` 不能与 `--graph` 或 `--source` 同用。开发版本需要再次显式执行源码安装命令来准备修改后的文件。

开发时可链接显式清单与载荷目录，或从源码检出安装：

```sh
isos pkg link vendor/camera RELEASE /absolute/payload --manifest /absolute/release.json
isos pkg add-path ./package-checkout --allow-source-build
```

链接记录接受的元数据与载荷指纹；修改链接字节后需要显式重新链接。源码安装使用磁盘上的当前目录，包括未提交修改及没有 Git 的目录；提交身份不限制开发构建。Apply 和 Run 复用已准备且验证的字节。只有显式源码安装才构建当前磁盘内容并验证产物；构建失败保留旧候选并拒绝操作。目录包不会静默切换到源码检出。

`pkg add-path` 解析检出路径，执行显式批准的源码构建，并将通过验证的软件包登记到开发用 `source` 槽位。可传入 `--id namespace/name` 拒绝身份不匹配的构建产物。源码变更后重复执行该命令。需要精确数字槽位时，使用 `pkg install --source /absolute/package-checkout --version '<exact-version>' --allow-source-build`。

**源码选择。** `pkg list` 在实际版本旁显示软件包来源标签（`release`、`source` 或 `link`）。开发时先通过上面的显式源码安装命令登记目录，然后在软件包引用及图 requirements 摘要中使用 `"version":"source"`。安装时使用 `--version source` 写入 `source` 版本目录。构建清单保留数字版本；图引用与 `pkg configure` 使用 `@source` 选择已安装的版本目录。绑定缺失会拒绝准备，不回退到目录发行版。

**软件包图注册表。** 检查已安装且验证的软件包，然后将其中一个图导入为新草稿：

```sh
# 替换示例软件包 ID、版本和包内图名称。
isos pkg graphs PACKAGE_ID RELEASE
isos pkg install-graph PACKAGE_ID RELEASE GRAPH_ID --name local-demo
```

管理器先展示合并安装预览并获得批准，准备图的软件包依赖，再创建新的图池文件。已有名称被拒绝，保留本地编辑。随后配置、验证草稿，按首次使用流程 Apply 保存修订并 Run；导入本身不 Apply 或 Run。

**安装批准。** 下载或构建前递归解析精确发行依赖。预览显示软件包操作、总下载字节、安装/峰值额外磁盘上界及可用空间。未知归档上界和源码构建空间显示为未知。检查并批准完整计划；非交互调用通过 `--approve-plan` 提供摘要，计划变化后需重新批准。

<a id="sync-exact-graph-pins"></a><a id="doc-packages-sync-exact-graph-pins"></a>

## 同步图的精确版本

修改图中的精确软件包版本后，在验证和 Apply 前同步这些发行版：

```sh
isos pkg install --graph /absolute/path/to/graph.nodes.json
# 现有等价命令：
isos pkg sync --graph /absolute/path/to/graph.nodes.json
```

`pkg install --graph` 与 `pkg sync --graph` 共用精确版本准备路径；图安装不可与单包安装参数组合。手工编辑图后，先执行 `isos pkg requirements --graph /absolute/path/to/graph.nodes.json` 显式刷新保存汇总。此命令原子更新需求，并拒绝冲突的软件包版本。

<details>
<summary>将发行版绑定到特定谱系</summary>

选择并验证图的软件包后，运行 `isos pkg bind-lineage --graph FILE` 预览完整的软件包谱系和当前文件修订。将返回的修订作为 `--revision SHA256` 传入即可保存绑定。明确替换绑定的发行版或刷新本地源码后，应再次查看预览。此命令使用已验证的身份生成绑定，不安装包，也不修改节点上的包引用。若整个依赖闭包绑定同一个签名 Center，同步会根据固定密钥及绑定来源的批准，从该 Center 的已验证索引恢复缺失包。若依赖来自多个来源，请在同步前显式恢复缺失包。参见[图需求][doc:sdk.node.requirements]。

对于已安装到 UUID 存储的依赖闭包，运行 `isos pkg bind-lineage --graph FILE --uuid-store --center SOURCE` 预览，随后传入 `--revision SHA256` 保存。请先通过所选签名 Center 安装每个精确发行版。保存的固定引用仅使用发行清单中的规范名称。迁移已绑定的命名槽需要原有的已验证闭包，并比对原有 UUID、摘要及已固定的 Center 来源和密钥。

升级已绑定到 UUID 存储的图时，先安装目标发行版，再在单独的草稿中修改软件包引用。运行 `isos pkg bind-lineage --graph FILE --from-draft DRAFT --uuid-store --center SOURCE` 预览。把返回的两个摘要分别作为 `--revision SHA256 --draft-revision SHA256` 传入，以替换保存文件。保留的包名须继续使用同一 UUID。保留的 UUID 须继续使用同一 Center 和密钥，包括通过已审核的包名变更进行升级。Run 前先 Sync 并 Apply 更新后的图。

</details>

Sync 读取图，不修改文件字节或版本引用。它验证已安装发行版，并安装缺失的精确版本；不会解析 `latest` 或升级版本引用。缺失目录包沿用现有精确工件预览与摘要批准，非交互批准使用 `--approve-download '<approval-digest>'`，可重复传入以批准多个精确工件。

显式执行 `pkg install --source /absolute/package-checkout --version '<exact-version>' --allow-source-build` 成功后，会在本地 `config/package-sources.json` 登记软件包级源码绑定，记住为该软件包 ID 构建该检出的授权，包括后续图选择的缺失版本。Sync 只为缺失版本使用该绑定，已有源码安装直接复用已验证文件，不重新构建；不会从其他版本的回执推断检出，也不搜索附近目录。已有源码安装需显式重新安装一次，以登记绑定。选定检出构建当前磁盘内容，且必须产出请求的精确版本；绑定的源码构建失败保留旧候选并拒绝同步，不回退到目录。已安装的已批准目录版本保留其已验证字节，不切换到源码。登记后 sync 无需额外源码构建参数。

本地绑定文件中的 `sources` 将软件包 ID 映射到绝对检出目录，可选的 `lineages` 将相同的 ID 映射到已验证的 UUID。文件缺失表示没有绑定。文件最多包含 256 个源码条目且不超过 1 MiB。IsOS 为选中的源码检查检出目录和构建结果身份。无关软件包的目录缺失不会阻塞 Sync。多软件包 Sync 逐个发布已验证发行包，后续失败时保留已成功安装的独立发行包。

对于有已验证 UUID 的软件包，首次登记绑定其 ID、UUID 和检出目录。同一 ID 的后续构建必须保留该 UUID。同一源码登记表中的其他 ID 无法登记相同的 UUID。对于登记表尚未记录 UUID 时留下的绑定，已有且通过验证的 `source` 回执保留这项保护。要移动同一软件包的检出目录，添加新路径时用 `--rebind-from` 提供 IsOS 记录的旧绝对路径，旧检出目录可以已经移走。独立分支使用独立的 ID 和 UUID。

```sh
isos pkg add-path /absolute/new-checkout --allow-source-build \
  --rebind-from /absolute/previous-checkout
```

`pkg install --source` 支持相同的移动选项。构建、UUID 检查或写入绑定失败时，保留原有源码候选及登记。重新生成会从旧检出目录构建的安装计划。显式安装没有 UUID 的旧版软件包仍可替换仅包含路径的绑定。

同步是显式准备步骤；预览与管理器 Apply 不从网络获取软件包。同步不配置软件包、不 Apply 图，也不启动工作进程。先为新安装的各精确版本导入或编辑配置，再验证已保存图的精确修订并 Apply，然后 Run。

<a id="doc-packages-configure-and-compose"></a>

## 配置与组合

运行 `isos pkg configure ID@RELEASE`，在文本编辑器中打开部署本地的 TOML。服务声明了已验证的安装助手时，缺少所需路径且在交互终端传入 `--service SERVICE` 会提示运行助手。需要逐字段表单时，使用工作台的 **软件包配置**。管理器按同一个已验证配置描述符校验两种方式。

以下命令用于查看、验证或导入配置草稿：

```sh
isos pkg configure vendor/camera@RELEASE
isos pkg config show vendor/camera@RELEASE
isos pkg config validate vendor/camera@RELEASE /absolute/local.toml
# 将此值替换为 config show 返回的当前配置修订。
PACKAGE_CONFIG_REVISION="REPLACE_WITH_CURRENT_REVISION"
isos pkg config import vendor/camera@RELEASE /absolute/local.toml \
  --revision "$PACKAGE_CONFIG_REVISION"
```

拒绝编辑会保留已保存配置；内容不变的保存不会创建修订。`configure --service '<service-instance>'` 可提供该服务已验证的配置助手，其声明与准入由 SDK 定义。配置变化后必须重新 Apply 才能 Run。

运行 `isos pkg config check <pin>` 检查已保存的配置，或在末尾传入 TOML 文件来检查草稿。此显式操作返回与 Web 编辑器中的 **检查** 相同的 JSON 结果。检查被拒绝或执行失败时，命令以非零状态退出。 传入 `--graph-revision <sha256>` 检查已绑定的保存图，也可添加 `--graph <name>` 选择其他保存图。保存输入匹配时，Apply 可以复用已通过的选择检查。

在配置编辑器中打开 **检查历史**，或运行 `isos pkg config history <pin>`。具名安装使用 `namespace/name@version`，UUID 存储使用 `uuid@version`。IsOS 按部署保留最近的显式检查结果，包括在管理器启动前通过 CLI 执行的检查。每条记录包含草稿或选择范围、检查结果以及安装回执摘要。检查程序完成时还可返回经过清理的消息。历史视图从部署日志中最多显示 20 条匹配记录。日志达到 128 KiB 时轮转，保留三份备份。当前的已检查状态取决于已保存的配置和图选择。

图选择的检查通过后，解析后的配置及已验证输入保持一致时，IsOS 可以复用结果。调整 TOML 注释或键顺序后仍可显示 **已检查**。Run 前请对新保存的修订执行 Apply。检查被拒绝或失败后可以重试。

若软件包声明了检查器文件输入，在对应字段中填写绝对路径。Check 读取本地文件，并向软件包检查器提供只读快照。即使已保存的 TOML 修订未变，就地修改文件也可能使状态从 **已检查** 变为 **未检查**。Run 前须通过 Apply 验证新输入。参见[软件包配置契约][doc:sdk.package.configuration]。

<details>
<summary>配置迁移与部署切换</summary>

对于 UUID 存储中的发行版，`pkg configure` 和 `pkg config` 使用 `<uuid>@<version>`。TOML 中的 `[package].id` 仍使用原始清单 ID。配置和经批准的设置输出按已验证 UUID 和精确版本分别保存。已有保存的覆盖配置时，先在部署选用的 profile 中运行 `isos pkg config migrate NAME@VERSION UUID@VERSION`，再将图绑定到 UUID 存储。两个槽位必须包含同一已验证归档。签名授权方须一致，或 UUID 槽位中的旧发行版已通过记录的继任交接恢复。此操作可离线执行，每次处理一个部署中的一个精确引用。

先运行命令预览，再使用返回的 `approval` 作为 `--approve-plan SHA256` 重跑。预览包含部署作用域、输入摘要及目标状态。批准时重新检查回执与配置字节是否匹配，再将源覆盖配置逐字节保存为私有副本。源配置变化后需要重新预览。若目标已包含相同的覆盖配置且批准的输入仍匹配，可以重复使用同一批准。目标已保存不同内容时，命令保留该内容并报告冲突。具名覆盖配置继续可用。若需主动修改配置，请使用带修订检查的导入。

准备好所需覆盖配置后，绑定并同步图。软件包声明了检查器时，检查新的选择，再 Apply 图。迁移只复制覆盖配置。设置流程仍使用已声明的本机路径，通过的 Check 回执仍属于原来的选择。

对于默认主目录中已 Apply 的部署，以新的图库名称保存一份内容相同的图，并将副本绑定到 UUID 存储。保留原有软件包名称和版本。停止部署后，运行 `isos graph cutover NAME` 预览。若已知副本的确切保存修订，可传入 `--revision SHA256`。核对源图、目标图、精确回执摘要和配置修订，再将返回的批准值作为 `--approve-plan SHA256` 重跑。

切换需要两个归档闭包均已验证。目标图绑定后，可离线切换。管理器在一次操作中验证当前部署及归档身份，逐字节准备已保存的覆盖配置，执行目标准入和必需的软件包 Check，再发布目标生成产物并切换图绑定。准备失败时，原部署仍被选中。如果命令报告切换结果不确定，使用相同修订和批准重试以读取选中结果。命令会报告已选中的修订，或完成同一替换项的准备。切换成功后，再单独启动部署。对于具名 profile，此操作同时切换 profile 的共享软件包选择及所有受影响部署。先停止该 profile 的所有部署。为每个当前已 Apply 且使用 profile 软件包的图准备一个 UUID 绑定副本，并为全部已选软件包安装匹配的 UUID 归档。除 `--deployment` 选中的部署外，使用 `--also DEPLOYMENT=GRAPH` 指定其他每个受影响的部署。预览列出各部署的新旧修订。已 Apply 且未使用软件包的图保持原绑定。

激活中断后，profile 进入恢复状态。在原操作完成前，Run、Restart 以及图和软件包的修改均被拒绝。Stop 和状态查询仍可使用。选择待处理计划中的一个目标，使用原有 `--approve-plan` 重试 `graph cutover`。恢复日志已记录完整目标集合，因此可以省略 `--also`。IsOS 验证已准备好的生成产物，并在完成前检查每个激活文件是否仍与原始字节或目标字节匹配。文件在 IsOS 外被修改时，先恢复记录的输入，再重试。

</details>

**组合预览。** 在目标图上预览软件包节点集：

```sh
# 替换软件包、节点集、目标图及值文件；无需覆盖值时省略 --values。
isos pkg preview-set PACKAGE_ID RELEASE NODE_SET_ID /absolute/graph.nodes.json \
  --values /absolute/values.json
```

预览保留已有节点身份；新增身份冲突时加后缀，并改写新增集合内部引用。预览不发布图，也不证明就绪。按 [IsOS 首次使用][doc:isos.first-use]验证、保存、Apply，检查归属方状态与日志后再使用选中节点，最后执行受治理 Stop。

<a id="updates-upgrades-and-removal"></a><a id="updates-upgrades-and-removal"></a>

## 更新、升级与删除

对签名回执，使用 `isos pkg update --signed` 或打开工作台的 **更新**。核对已安装的最高版本、可用的精确补丁，以及选择该已安装槽位的具名配置。此时使用未过期的本地已验证索引。索引过期时先刷新。具名软件包沿用原始来源及密钥，UUID 软件包使用本地记录的当前授权方。扫描在遇到缺失或不符合条件的补丁时停止，最多检查 32 个补丁。

点击 **查看更新** 打开精确下载与依赖预览。CLI 用户可将候选精确引用和 Center 传给 `pkg install`；对于 UUID 槽位，使用完整 UUID 并传入 `--uuid-store`。批准后，发行版与旧版并列安装。如需切换图或具名配置的选择，请单独操作并在 Run 前 Apply。

```sh
isos pkg update
isos pkg upgrade vendor/camera
isos pkg uninstall vendor/camera RELEASE
# 现有等价命令：
isos pkg remove vendor/camera RELEASE
```

卸载从存储移除未引用的精确发行版。已登记 profile 选中、已应用部署或活动运行使用的版本会被拒绝；无法检查引用状态时也拒绝。移除不编辑图，不自动选择其他版本。

运行 `isos pkg identity remove UUID VERSION` 可删除 UUID 存储中的已验证归档。IsOS 检查已登记 profile 的选择、已应用的部署、活动或中断的运行及已安装 UUID 归档的依赖。未声明 UUID 的旧依赖会保护匹配的包名和版本。删除保留该 UUID 已记录的授权及历史清单承诺，供后续安装验证。删除前先 Stop 运行并解除所有引用。

在工作台打开 **已安装**，选择精确发行版并点击 **卸载**。核对包名、版本及 UUID（如有），然后确认。IsOS 在预览和确认时都检查卸载条件。回执发生变化时须重新预览。卸载保留已保存的配置及登记的源码目录。

卸载前解除 profile 依赖：先 Stop 部署及管理器，保存不再含该包节点及适配器引用的图，再运行 `isos --profile NAME pkg install --graph FILE` 同步选择。重新启动前应对已保存图修订重新 Apply，再卸载无用的精确发行版。共用该发行版的其他 profile 也必须解除引用。选择变化会使先前 Apply 失效，不会暗中改变运行中的部署。

更新发现从每个已验证包 ID 的最高已安装稳定版本开始，检查连续已批准补丁版本，在首个不存在补丁或 32 次请求后停止。upgrade 重新检查清单并重新获取精确版本，再执行资产绑定批准与安装，不改写图引用。显式选择新引用、验证并 Apply，检查 Run 和 Stop 后才能删除无引用旧版本。

产品更新独立：`isos update` 查询统一产品已发布版本，`isos upgrade [version]` 安装其中一个。它们不证明任意图或软件包兼容。产品包资格和不可变标签见[发布][doc:release]，已记录版本变更见[变更记录][doc:versions]。

<a id="qualification-and-publication"></a><a id="package-authoring"></a>

## 编写与构建

先在本地开发软件包，再向软件包中心提交一份生成的发行清单。清单标识精确发行版、描述软件包贡献并绑定下载归档。实现、配置模板和资格验证输入保存在软件包源码与归档中。中心接收的字段见[发行清单契约][doc:sdk.package.package-release-contract]。

使用 `isos pkg new ID --language LANGUAGE --output DIRECTORY` 创建脚手架。需要配置检查器时添加 `--with-check`。使用 `isos pkg sdk [TYPE_ID]` 查看官方数据类型，用 `isos pkg bindings DESCRIPTOR --output DIRECTORY` 生成软件包自有绑定。添加 `--check` 可确认已有生成文件与描述符一致。

运行 `isos pkg prepare-checker-runtime --output DIRECTORY`，从本地 CPython 准备 Python 检查器运行时，或传入 `--kit FILE --sha256 DIGEST` 导入已验证的套件。使用未过期的签名索引运行 `isos pkg dep add ID --version RELEASE --center SOURCE`，在脚手架中记录精确且已验证的依赖。

运行 `isos pkg build --source CHECKOUT --output DIRECTORY` 从脚手架构建归档。软件包有专用构建入口时，请按该包的编写指南操作。归档构建和资格验证是两个操作。参见[软件包编写契约][doc:sdk.package]。

<a id="doc-packages-qualification-and-publication"></a>

## 资格检查与发布

1. **声明并构建。** 用 `pkg new` 创建脚手架，或使用自己的构建工具。当前脚手架读取 `isos-package.toml`。自定义构建可自行组织源码目录，并输出符合相同契约的归档和 `release.json`。记录软件包 ID、精确发行版本、GitHub 仓库、许可证、贡献及兼容范围。构建工具在支持时推导发行 URL，并从暂存文件和归档计算摘要。
2. **本地检查。** 使用干净检出、预期图和所需部署 TOML 运行 `pkg check`。IsOS 构建并验证归档、检查引用文件，再验证选中的归属方与服务。按[当前发布规则][doc:versions.current-version-identities]选择下一个未使用的版本。
3. **发布通过检查的发行版。** 登录后，把检查目录交给 `pkg release --checked`。IsOS 请求官方中心预检，准备 GitHub 发行版，验证下载字节并再次执行资格验证，然后提交同一份已检查清单。中心检查发布权限、清单元数据、仓库与发行 URL 的一致性及精确依赖。开发者提交通过后可直接获批，会员提交须经独立审核。
4. **发现已批准的发行版。** 中心将符合条件的已批准发行版加入在线目录和签名索引。用 `pkg search`、`pkg info` 在线查找，或用 `pkg index update SOURCE` 刷新已配置的签名来源。安装时选择精确引用，下载宿主资产并按清单验证。这与刷新软件包仓库列表类似。发布者提交发行版，列表由中心维护。

```sh
isos pkg check --source /absolute/package-checkout --version CANDIDATE_VERSION \
  --output /absolute/empty-check-directory --graph /absolute/candidate.nodes.json \
  --package-config /absolute/local.toml
isos auth login
isos pkg release --checked /absolute/empty-check-directory
```

候选清单声明软件包配置或运行服务时，传入 `--package-config`。当前模式的清单两者都未声明时，省略该选项。

```mermaid
flowchart TD
    A["使用候选图离线运行 pkg check"] --> B["保留已检查的归档与证据"]
    B --> C["pkg release --checked 重放暂存归档"]
    C --> D{"Center 已有精确记录？"}
    D -->|否| E["官方 Center 发布预检"]
    E -->|就绪| F["准备或验证 GitHub 发行资产"]
    E -->|拒绝或不可用| X["在写入 GitHub 前停止"]
    D -->|是| F
    F --> G["验证下载字节并重放归档"]
    G --> H["需要时发布 GitHub 草稿"]
    H --> I["缺少精确记录时向 Center 提交"]
```

带依赖的候选应在运行 Check 前将精确依赖归档安装到选中的软件包存储。使用签名 Center 时，先将精确的依赖闭包安装到 UUID 存储，并为 Check 添加 `--center SOURCE`，以解析该 Center 的名称及已验证历史名称。为检查发布保留检查目录及其中的 `isolated-store`。依赖凭据绑定的内容见[软件包契约][doc:sdk.package.verified-package-admission]。

目录缺少精确记录时，`pkg release --checked` 会在创建或更新 GitHub 发行版前，向官方 Package Center 确认当前登录的发布者能否提交这份清单。首次使用 UUID 时，请先由 Center 登记人员核验归档并登记发布者与仓库。若 Center 报告依赖不可用，请先在该 Center 发布或恢复精确的依赖版本，再重试。Center 会在实际提交时再次验证。预检被拒绝或接口不可用时，命令会在向 GitHub 写入前停止。本地 `pkg check` 仍可离线验证候选版本。

检查 Python EI worker 软件包时，使用选择了精确 EI 候选引用的 Mock EOS 保存图。提交脚手架生成的探测文件，在 worker 行为变化时更新探测。仅当清单要求配置时传入 `--package-config`。可多次传入 `--graph` 以覆盖所有贡献的 worker 类型。[SDK 软件包契约][doc:sdk.package.qualification]定义探测和归属方证据。检查发布仍要求精确归档、成功的 Apply 和托管重放，以及确认 Stop。

验证 EOS 原生软件包时，使用 Mock EOS 图并选择精确原生节点及包引用。通过该软件节点的 `debug_inputs` 准入探测端口，将探测文件与源码一起提交。C++ 脚手架附带计数器探测，期望第一次输入的计数结果为一。

验证 Rust IsOS 外部 UI 软件包时，在 Mock 图中选择精确包引用。提交脚手架附带的探测文件，并将图中的缩放设置调整到与探测一致。对于服务或动作节点，提供端点用例，并在图的 `debug_endpoints` 中准入所声明的端点。用例字段见 [SDK 软件包契约][doc:sdk.package.qualification]。

对于包含多种软件贡献的软件包，可以传入一个包含所有贡献节点组的图，也可以多次传入 `--graph` 使用不同的图。提交各归属方的探测文件并覆盖全部贡献的类型。[SDK 软件包契约][doc:sdk.package.qualification]定义探测隔离和发布所需证据。

如果软件包还包含托管 EOS 硬件，可在同一次 Check 中传入一个共享图，也可分别传入服务图和 Mock 软件图。部署 TOML 只需传入一次。若要验证共享图中从服务相机到 EOS 软件节点的数据投递，请在归档中提供视觉池路由探测。[SDK 软件包契约][doc:sdk.package.qualification]定义必需的预设覆盖和证据。

编写变更时遵守 [SDK 软件包契约][doc:sdk.package.qualification]与[仓库贡献流程][doc:contributing]。

<a id="package-release-design"></a>

### 单一 JSON 编写流程

**目标设计 — 尚未实现。** 作者维护一份软件包 JSON，构建后生成一份提交给中心的 `release.json`，每项元数据只编写一次。源码 JSON 描述软件包 ID、版本、GitHub 仓库、能力以及软件包提供的文件和入口。节点定义、数据类型描述符和配置描述符可以保存在包内独立文件中。构建工具读取这些文件，生成现有中心所需的清单，作者无需手动维护第二份目录元数据。

下例用于说明提案。服务声明了启动目标。配置覆盖 TOML 模板路径，描述符使用默认路径。此处的字段名和默认值均为设计示例。

```json
{
  "id": "vendor/camera",
  "version": "1.2.3",
  "source_url": "https://github.com/vendor/camera",
  "launch": [{"id": "camera", "owner": "eos", "target": "camera-service"}],
  "configuration": {
    "template": "config/camera.toml"
  }
}
```

| 作者声明 | CLI 解析与检查 |
| --- | --- |
| 软件包 ID、版本、GitHub 仓库和发行元数据 | 构建工具可推导时，根据仓库和精确发行标签解析发行与资产 URL，再从实际构建输出生成资产长度和摘要。 |
| 节点、数据类型、图或资源贡献 | 只读取已声明的贡献文件。已启用的贡献省略路径时，使用对应的文档默认值。显式的包内相对路径优先。 |
| 启动职责及服务依赖 | 使用声明的归属方、可执行目标和服务依赖。已声明目标可使用默认暂存位置。CLI 检查归档中是否存在解析出的入口。 |
| 软件包配置 | 可配置软件包可以使用默认的描述符和 TOML 模板路径，也可用相对于包根的路径覆盖。部署专用的值由操作者另行提供。 |

`pkg new` 生成的模板演示默认路径并提供初始配置。软件包只需声明如何构建及暂存文件，即可自行组织源码。默认值仅适用于已经声明的功能。显式路径无效，或声明文件在默认位置缺失时，报告对应声明和路径。CLI 不搜索替代文件，也不自行推断要启动的可执行文件。

发布前，CLI 应从精确构建的候选中展示解析出的软件包 ID、版本、GitHub 链接、贡献类型、启动入口、配置文件及归档摘要。中心继续校验提交元数据和发布者权限。当前中心检查 GitHub URL 的格式与一致性，无需获取仓库或资产。归档验证与受管启动回放由 IsOS 完成。中心仅将已获批准的发行版加入发现结果。

<a id="authentication"></a>

## 发布认证

`isos auth login` 使用 GitHub OAuth Device Flow，请求 `user:email`，并将临时 GitHub 令牌交换为 Island-port 访问与刷新凭据。GitHub 令牌不持久化；Island-port 凭据保存在 IsOS 配置目录仅所有者可读的 `auth.json`。`isos auth whoami` 读取账户，`isos auth logout` 撤销刷新会话并删除本地凭据。发布资格由 Island-port 决定。目录批准完整的开发者提交后，CLI 会报告已发布。已认证的预检和提交使用官方 HTTPS 来源。客户端拒绝登录、会话刷新、登出和发布过程中的 HTTP 重定向。登录不授予仓库写权限，也不替代本地服务端 Host/Origin 准入。

## 故障与恢复

下载、摘要、归档解压或源码构建失败不能选择新图或替换健康候选。修复报告的精确引用、平台、资源、归属方能力或摘要错误，不要修改回执压制错误。

> **提示：** 链接树变化后显式重新链接；配置或选中可执行文件变化后重新 Apply。

> **提示：** 运行或物理 Stop 不确定时，先按首次使用指南检查当前运行及首个就绪／故障事件，通过归属方生命周期解决后再替换。

凭据、真实硬件身份、标定、私有端点、采集和现场证据不得进入公开包与文档。使用通用合成示例与私有部署配置。完整资格命令和输出保存在忽略目录 `data/test/<run-id>/`；发布元数据只包含有界来源与摘要，不包含私有现场证据。

资格重放在 Run 成功后立即保证尝试受治理 Stop，包括写入重放证据期间发生的失败。命令携带精确声明的 Dispatcher 与部件身份。各重放作用域仅回收自己启动的归属方服务（包括尚待完成的启动）；已连接的现有归属方仍由原管理器监督。

<a id="package-command-map"></a>

## 软件包命令索引

| 任务 | `isos pkg` 命令 |
| --- | --- |
| 查找发行版与查看安装 | `search`、`info`、`list` |
| 安装软件包与准备图 | `install`、`sync`、`graphs`、`install-graph` |
| 配置与检查已安装的软件包 | `configure`、`config show`、`config check` |
| 维护安装 | `update`、`upgrade`、`uninstall` |
| 构建、验证与发布 | `new`、`build`、`check`、`release` |

使用 `isos pkg --help` 查看命令，使用 `isos pkg COMMAND --help` 查看参数。

<details>
<summary>完整命令参考与计划工作</summary>

| 流程 | `isos pkg` 命令 | 用途 |
| --- | --- | --- |
| [发现](#discover-and-inspect) | `search`, `info`, `list` | 查询官方目录或查看已安装的命名回执。 |
| [管理可信来源](#discover-and-inspect) | `sources add`, `sources list`, `sources remove`, `index update`, `index import` | 管理本地信任，刷新或导入已验证快照。 |
| [浏览签名发行版](#discover-and-inspect) | `index list`, `index search`, `index info` | 离线浏览已验证缓存。 |
| [检查签名证据](#discover-and-inspect) | `index lineage`, `index transfer`, `index origin-proof`, `index historical-proof` | 验证精确发行版、发布者转移、中心交接或历史审查证据。 |
| [安装与验证](#install-link-verify) | `install`, `verify`, `link`, `add-path` | 批准发行版安装、验证清单和归档、链接已验证文件或登记开发检出。 |
| [管理谱系](#install-link-verify) | `identity list`, `identity verify`, `identity authority`, `identity transfer`, `identity adopt`, `identity historical-evidence`, `identity remove` | 查看或接纳 UUID 槽、转移权限、导出证据或删除精确槽。 |
| [选择软件包](#doc-packages-sync-exact-graph-pins) | `sync`, `requirements`, `bind-lineage` | 准备图的精确引用、刷新需求或保存已验证谱系绑定。 |
| [配置](#doc-packages-configure-and-compose) | `configure`, `config show`, `config validate`, `config check`, `config history`, `config import`, `config migrate` | 编辑、查看、验证、检查、导入或迁移软件包配置，并查看检查记录。 |
| [组合](#doc-packages-configure-and-compose) | `node-sets`, `preview-set`, `graphs`, `install-graph` | 查找可复用节点与完整图、预览节点集或导入图。 |
| [维护](#updates-upgrades-and-removal) | `update`, `upgrade`, `uninstall`, `remove` | 审查更新、安装可用升级或删除精确命名槽。`remove` 是别名。 |
| [编写](#package-authoring) | `new`, `build`, `sdk`, `bindings`, `prepare-checker-runtime`, `dep add` | 生成脚手架并构建软件包、检查或生成绑定、准备检查器运行时或固定依赖。 |
| [验证与发布](#doc-packages-qualification-and-publication) | `check`, `release` | 执行隔离验证并向官方中心提交通过检查的归档。 |

精确参数见 `isos pkg --help` 和 `isos pkg COMMAND --help`。相关命令包括用于[发布](#authentication)的 `isos auth login`、`auth whoami` 和 `auth logout`，用于[选择 profile](#launch-profiles) 的 `isos profile create`、`profile list` 和 `profile show`，以及用于[切换已验证软件包绑定][doc:packages.configure-and-compose]的 `isos graph cutover`。完成软件包准备后，使用[部署命令][doc:isos.first-deployment]验证、Apply、启动、查看并 Stop。

**计划中。** 内置贡献与已验证软件包贡献将共用注册和检查路径，图路线将按已声明能力准入。这些变更会影响软件包和图的检查结果及 Check。路线图尚未为这项工作指定新的软件包子命令。官方中心的签名索引运行及首次检查发布也仍需完成生产环境资格验证。

</details>

<!-- doc-navigation:start -->
<details>
<summary>目录：start/cli</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [IsOS 命令参考](commands_cn.md)
  - [CLI 配置与本地文件](configuration_cn.md)
  - [通过 CLI 调试节点](debug_cn.md)
  - [EI 首次使用](ei_cn.md)
  - [EOS 首次使用](eos_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing]: <../../contributing_cn.md>
[doc:design.isos.pkg]: <../../specs/core/isos/packages_cn.md>
[doc:isos.first-deployment]: <../../start_cn.md#doc-isos-first-deployment>
[doc:isos.first-use]: <../../start_cn.md>
[doc:packages.configure-and-compose]: <packages_cn.md#doc-packages-configure-and-compose>
[doc:packages.qualification-and-publication]: <packages_cn.md#doc-packages-qualification-and-publication>
[doc:packages.sync-exact-graph-pins]: <packages_cn.md#doc-packages-sync-exact-graph-pins>
[doc:packages:en]: <../../../docs/start/cli/packages.md>
[doc:release]: <../../release_cn.md>
[doc:sdk.node.namespaces]: <../../api/node/declaration_cn.md#doc-sdk-node-namespaces>
[doc:sdk.node.requirements]: <../../api/node/saved-instances_cn.md#doc-sdk-node-requirements>
[doc:sdk.package]: <../../api_cn.md#doc-api-packages>
[doc:sdk.package.configuration]: <../../api/package/configuration_cn.md>
[doc:sdk.package.package-release-contract]: <../../api/package/manifest_cn.md#doc-sdk-package-package-release-contract>
[doc:sdk.package.qualification]: <../../api/package/qualification_cn.md>
[doc:sdk.package.verified-package-admission]: <../../api/server/package-admission_cn.md#doc-sdk-package-verified-package-admission>
[doc:versions]: <../../changelog_cn.md>
[doc:versions.current-version-identities]: <../../../README_cn.md#doc-versions-current-version-identities>
<!-- doc-links:end -->
