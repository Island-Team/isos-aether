# IsOS 命令参考

按任务查找命令与参数。运行完整部署的步骤见 [CLI 使用指南][doc:isos.commands]。

<a id="doc-isos-cli"></a><a id="cli-current"></a>

## 命令参考

可执行顺序见[首次部署][doc:isos.first-deployment]，准确选项见 `isos --help`／`<子命令> --help`。命令操作选定 home 与管理器。

Apply 要求图池文件当前字节的精确修订。生命周期：

```mermaid
stateDiagram-v2
  [*] --> Idle: serve / 管理器就绪
  Idle --> Running: run / 启动部署工作进程
  Running --> Idle: deployment stop / 保留归属方服务
  Idle --> Shutdown: isos stop / 紧急路径
  Running --> Shutdown: isos stop / 紧急路径
```

`serve` 不启动部署工作进程；`isos stop` 是独立的紧急关闭路径。

### 完整命令索引

`<...>` 表示必填值，`[...]` 表示可选项，`...` 表示可重复。全局 `--profile <name>` 选择配置档；`--deployment <name>` 选择部署（默认 `default`，可由 `ISOS_DEPLOYMENT` 指定）。`pkg` 的别名为 `packages`。

**帮助与补全：** `isos --help`（也可用 `-h`）、`isos help [command]` 和 `isos <command> --help` 提供帮助。`isos --version`、`isos -v`、`isos -V` 输出版本。隐藏选项 `isos --generate-completion <shell>` 输出补全脚本，支持 bash、elvish、fish、powershell、zsh；帮助、版本和补全不会初始化主目录。

<a id="cli-runtime"></a>

### 启动与生命周期

| 调用 | 用途 |
| --- | --- |
| `isos init [--mode dev\|product]` | 初始化主目录和启动模式，不启动进程。 |
| `isos` | 启动或复用管理器，并打开 `ui.default_interface` 指定的客户端（默认 `web`）。 |
| `isos web` | 打开浏览器工作台。 |
| `isos tui` | 打开终端工作台。 |
| `isos open` | 打开本地配置页面。 |
| `isos serve [--ui-live \| --no-ui]` | 前台提供 UI/API；实时 UI 与仅 API 模式互斥。 |
| `isos run [--no-ui]` | 启动部署并保持前台连接；无界面前台启动使用 --no-ui。 |
| `isos start` | 请求已启动的管理器启动启用节点并保持前台连接。 |
| `isos restart` | 请求管理器停止再启动部署，并连接到新运行。 |
| `isos status [--json]` | 显示工作区状态，包括管理器身份及服务；管理器未运行时显示离线状态。 |
| `isos deployment start` | 在无界面模式下启动已应用的图，并在所选所有者确认 Run 后返回。 |
| `isos deployment status` | 通过管理器查询所选部署。 |
| `isos deployment stop` | 通过所属进程停止已 Apply 的部署。 |
| `isos stop [--code-stdin]` | 工作区紧急关闭；可从标准输入读取已配置的停止码。 |
| `isos physical-stop check` | 检查可能仍在运行的进程。 |
| `isos physical-stop stop` | 请求所有者控制关闭，并检查剩余候选进程。 |
| `isos physical-stop recover --run-id <id> --attest-safe` | 为中断的历史 Stop 记录操作员已核查的安全状态；不会发送进程信号，也不会自行证明安全。 |
| `isos doctor` | 检查图、软件包、可执行文件及管理器就绪状态。 |
| `isos logs [source] [--lines <n>] [--level <level>] [--format <format>] [--follow] [--current]` | 读取统一日志。来源默认 all（ISOS_LOG_DEFAULT_SOURCE 可覆盖）；默认 100 行、info、log。级别：trace/debug/info/warn/error；格式：log/jsonl/json。 |
| `isos install <source>` | 从源码目录安装产品。 |
| `isos update` | 列出可用的 IsOS 产品发行版。 |
| `isos upgrade [version]` | 安装经过验证的 IsOS 产品发行版。 |
| `isos auth login` | 建立本地 Island-port 会话。 |
| `isos auth logout` | 撤销并移除本地会话。 |
| `isos auth whoami` | 显示已登录账户。 |
| `isos daemon` | 内部专用的 Unix 套接字管理器 API；通常由 IsOS 启动。 |

<a id="cli-graphs"></a>

### 配置档、图与诊断

| 调用 | 用途 |
| --- | --- |
| `isos profile create <name> [--path <absolute-home>] [--store <absolute-store>] [--graph <file>]` | 创建隔离主目录，可绑定已保存的图。 |
| `isos profile list` | 列出已有 profile。 |
| `isos profile show <name>` | 显示指定 profile 的主目录与存储位置。 |
| `isos graph new <name> [--template demo\|demo-mujoco]` | 在图池中以新名称创建文件。默认模板为 `demo`。 |
| `isos graph check <name>` | 验证已保存的图并为本部署记录其确切修订。 |
| `isos graph apply <name>` | 应用通过检查的修订。编辑文件后需重新检查。 |
| `isos graph cutover <name> [--revision <sha256>] [--also <deployment=graph>]… [--approve-plan <sha256>]` | 为已停止的部署预览或启用同一发行版的 UUID 绑定。具名 profile 使用 `--also` 指定其他每个受影响的部署。 |
| `isos config init [--template demo\|demo-mujoco] [--output <path>]` | 初始化图；默认 demo，保留现有文件。 |
| `isos config show` | 输出已绑定的图。 |
| `isos config validate <file>` | 检查图准入条件并输出警告。 |
| `isos config apply <file> --revision <sha256>` | 用必需的 SHA-256 修订值应用池内已保存的图文件。 |
| `isos demo activate <event-id>` | 用调用者指定的事件 ID 提交一次激活。 |
| `isos demo result <event-id>` | 查询该事件的结果。 |
| `isos demo monitor` | 读取当前模拟机械臂观测。 |
| `isos node list [--owner isos\|ei\|eos] [--json]` | 列出节点，可按所有者筛选。 |
| `isos node info <node> [--json]` | 检查已保存的实例、声明的端口及可用的运行时信息。[读懂节点检查结果][doc:sdk.node.inspection] |
| `isos node echo <node> <port> [--once \| --count <n>] [--timeout <seconds>] [--rate <hz>]` | 读取被动输出快照；快捷命令选项相同。数量须为正；超时默认 30 秒（1–3600），频率默认 5 Hz（1–20）。 |
| `isos echo <node> <port> [options]` | node echo 的快捷入口，复用相同读取路径与选项。 |
| `isos node pub <node> <port> --file <json-file-or->` | 发布一条已准入的调试输入；- 表示标准输入。限制与授权见下方调试指南。 |
| `isos pub <node> <port> --file <json-file-or->` | node pub 的快捷入口，复用相同准入与单次发送规则。 |
| `isos node call <node> <endpoint> --id <id> --file <json-file-or-> [--deadline-ms <ms>]` | 执行一次有界服务请求并返回关联结果。 |
| `isos node action send <node> <endpoint> --id <id> --file <json-file-or->` | 提交类型化目标并返回当前状态。 |
| `isos node action status <node> <endpoint> --id <id>` | 获取目标状态、结果和已声明的反馈。 |
| `isos node action cancel <node> <endpoint> --id <id>` | 请求合作式取消，并用 status 确认最终状态。 |

端点操作可以同时指定 `--run-id` 和 `--revision`。跨进程或跨部署重启使用已保存的目标时，从 send 回执复制这两个值。

<a id="doc-isos-cli-packages"></a>

### 包命令

在远程目录中查找发行版，在本地存储中查看已安装包。已有图时，在验证图前准备其所需软件包。请将示例路径替换为所选主目录中的已保存图。

```bash
# 发现与检查
isos pkg search camera
isos pkg list --json

# 准备已保存图需要的精确版本
GRAPH="/absolute/path/to/demo.nodes.json"
isos pkg install --graph "$GRAPH"
```

检查依赖计划及所需批准。若包声明了设置，请按已安装的精确版本编辑本部署的 TOML。安装模拟器源码版本后，可使用以下命令。

```bash
isos pkg configure island/mujoco-sim@source
isos pkg config show island/mujoco-sim@source
```

TOML 字段由已安装包的描述符提供。保存后重新验证并应用图。导入已编辑文件见[软件包配置][doc:packages.configure-and-compose]。

| 调用 | 用途 |
| --- | --- |
| `isos pkg search [query]` | 按名称或关键词搜索远程目录。 |
| `isos pkg info <id> [--version <version>]` | 查看目录中一个发行版的元数据，默认 latest。 |
| `isos pkg list [--json]` | 列出共享本地存储的收据，包括其他已安装版本。 |
| `isos pkg node-sets` | 列出已安装发行版提供的节点集。 |
| `isos pkg index update <source> [--via <mirror>]` | 通过已配置的传输来源或显式指定的镜像刷新已验证的原始来源缓存。 |
| `isos pkg index import <source> <file>` | 验证磁盘中的签名索引响应并离线更新原始来源缓存。 |
| `isos pkg index search <source> [query]` | 浏览一个签名 Center 缓存的精确发行版。 |
| `isos pkg index info <source> <id> <version>` | 查看缓存的精确发行版，第 2 版来源支持有证明的别名。 |
| `isos pkg index lineage <source> <id> <version>` | 使用选定 Center 和缓存验证精确发行版的签名谱系声明。 |
| `isos pkg index transfer <source> <uuid> <revision> [--statement <file>]` | 使用配置的 Center 密钥验证一条精确的发布者转移记录。 |
| `isos pkg install <id> --version <version> --center <source> [--approve-plan <digest>]` | 从已验证的签名 Center 选择精确版本及完整依赖。 |
| `isos pkg install <id>@<version> --center <source> --uuid-store [--approve-plan <digest>]` | 按 UUID 和版本安装签名发行版及其依赖。 |
| `isos pkg identity list` | 列出 UUID 存储中的已验证回执。 |
| `isos pkg identity verify <uuid> <version>` | 校验并输出精确 UUID 和版本对应的回执。 |
| `isos pkg identity adopt <id> <version> --center <source> [--statement <file>] [--asset <file>] [--approve-plan <sha256>]` | 预览或批准将经审查的精确旧发行版接纳到 UUID 存储。 |
| `isos pkg identity authority <uuid>` | 查看已验证的 UUID 授权链头和当前 Center。 |
| `isos pkg index historical-proof <source> <id> <version> [--statement <file>] [--handoff]` | 验证精确审查证明，并可导出绑定及交接摘要。 |
| `isos pkg identity historical-evidence <uuid> <version>` | 离线导出已安装旧归档的交接证据。 |
| `isos pkg index origin-proof <source> <uuid> <sequence>` | 获取并验证精确的公开交接证明，输出为 JSON。 |
| `isos pkg identity transfer <uuid> <proof> [--approve-plan <sha256>]` | 使用本地证明预览或记录双签名授权交接。 |
| `isos pkg identity transfer <uuid> --from-center <source> --sequence <sequence> [--approve-plan <sha256>]` | 从配置的 Center 获取精确证明，并预览或批准同一交接。 |
| `isos pkg identity remove <uuid> <version>` | 删除未引用的 UUID 归档并保留签名 Center 绑定。 |
| `isos pkg bind-lineage --graph <file> [--uuid-store --center <source>] [--revision <sha256>]` | 预览已验证的软件包绑定，可选择签名的 UUID 依赖闭包。提供精确的保存修订时写入绑定。 |
| `isos pkg bind-lineage --graph <file> --from-draft <draft> --uuid-store --center <source> [--revision <sha256> --draft-revision <sha256>]` | 从单独的草稿预览 UUID 图升级。提供两个精确修订以替换保存图。 |
| `isos pkg config check <pin> [<file>] [--graph-revision <sha256>]` | 检查已保存或草稿配置。提供精确的图修订时检查该部署范围的配置。 |
| `isos pkg config history <pin>` | 以 JSON 输出当前部署中精确具名或 UUID 槽位最近的显式检查结果。 |
| `isos pkg new <id> --language <rust/python/cpp>` | 生成包含相应归属方 SDK 目标的软件包模板。 |
| `isos pkg build --source <dir> --output <dir>` | 构建目标并导出可验证的发行布局。 |
| `isos pkg prepare-checker-runtime [--python <path>] [--output <dir>]` | 在使用 glibc 的 Linux 上，用受信任的本地 CPython 3.12 准备软件包检查器运行环境。 |
| `isos pkg prepare-checker-runtime --kit <archive> --sha256 <digest> [--output <dir>]` | 在 Linux x86_64 或 aarch64 上离线导入由摘要锁定的检查器运行时套件。 |
| `isos pkg dep add <id-or-uuid> --version <version> --center <source>` | 在源码清单中记录经过签名验证的精确依赖。 |
| `isos pkg bindings <descriptor> --output <dir> [--check]` | 为受支持的封闭 JSON 记录生成或比对软件包自有的 Rust、Python 和 C++ 绑定。 |
| `isos pkg requirements --graph <file>` | 编辑包引用后，更新指定已保存图中的需求摘要。 |
| `isos pkg sync [--graph <file>] [--approve-download <digest>]... [--approve-plan <digest>]` | 准备图中指定的精确版本；省略文件时使用部署已绑定的图。 |
| `isos pkg add-path <checkout> --allow-source-build [--rebind-from <previous-absolute-path>]` | 构建并登记私有源码槽，或显式移动有谱系绑定的检出目录。 |
| `isos pkg install [<id>] [install-options]` | 按共享安装选项验证并安装所选软件包。 |
| `isos pkg install --graph <file> [--approve-download <digest>]... [--approve-plan <digest>]` | 对此图文件复用 pkg sync 的精确版本准备流程。 |
| `isos pkg update` | 刷新本地已安装包的可升级列表。 |
| `isos pkg upgrade [id] [--approve-download <digest>]` | 通过包安装器安装上次更新列表选定的发行版；下载批准需要指定 ID。 |
| `isos pkg configure <pin> [--service <instance>]` | 编辑本部署中一个已安装版本的 TOML，并按原修订保存。 |
| `isos pkg config show <pin>` | 输出该版本当前的包 TOML。 |
| `isos pkg config validate <pin> <file>` | 按已安装描述符检查 TOML 文件。 |
| `isos pkg config import <pin> <file> --revision <revision>` | 仅在预期修订仍匹配时保存通过验证的 TOML。 |
| `isos pkg config migrate <name@version> <uuid@version> [--approve-plan <sha256>]` | 预览并批准将已保存的覆盖配置复制到同一已验证发行版的 UUID 槽位。 |
| `isos pkg link <id> <version> <path> [--manifest <file>]` | 注册本地载荷目录并记录指纹。 |
| `isos pkg verify <manifest> <asset>` | 验证指定清单与归档是否匹配。 |
| `isos pkg graphs <id> <version>` | 列出已安装发行版提供的完整图。 |
| `isos pkg install-graph <id> <version> <graph-id> --name <name> [--approve-plan <digest>]` | 准备依赖并保存新的具名图草稿。 |
| `isos pkg preview-set <id> <version> <set-id> <graph> [--values <file>]` | 输出节点集组合预览，不保存或 Apply。 |
| `isos pkg check --source <path> --version <version> --output <directory> [--graph <file>]... [--package-config <file>] [--center <source>]` | 构建并验证隔离候选；仍需运行时回放才能完成资格验证。 |
| `isos pkg release --checked <directory>` | 从已通过资格验证的检查目录发布对应资产。 |
| `isos pkg uninstall <id> <version>` | 检查引用后移除精确发行版。 |
| `isos pkg remove <id> <version>` | pkg uninstall 的别名，执行相同引用检查。 |

**安装选项。** 单包安装器共享 `--version`（默认 `latest`）、`--manifest`、`--asset`、`--allow-unapproved`、`--reinstall`、可重复的 `--approve-download` 和 `--approve-plan`。请使用实际预览中的批准摘要。

`pkg install` 还支持按图准备、本地构建及签名 Center 安装。使用已配置的签名来源时，传入 `--center <source>` 和精确软件包引用。按图准备使用 `--graph`，可带批准摘要。本地构建使用 `--source`，必须指定 `--allow-source-build`。用 `--reinstall` 修复时需要精确发行版。技能、后端和服务安装器会拒绝按图准备及本地构建。版本选择、参数互斥与批准规则见[包操作指南][doc:packages]。

<a id="cli-extensions"></a>

### 技能、后端与服务

| 调用 | 用途 |
| --- | --- |
| `isos skills list [--json]` | 列出此类别的已配置节点。 |
| `isos skills info <node>` | 查看此类别的指定节点。 |
| `isos skills status <node> [--json]` | 读取指定节点的状态。 |
| `isos skills install [<id>] [install-options]` | 以此类别选择条件请求安装包。 |
| `isos skills remove <id> <version>` | 检查已安装包的类别，再卸载精确版本。 |
| `isos backends list [--json]` | 列出此类别的已配置节点。 |
| `isos backends info <node>` | 查看此类别的指定节点。 |
| `isos backends status <node> [--json]` | 读取指定节点的状态。 |
| `isos backends install [<id>] [install-options]` | 以此类别选择条件请求安装包。 |
| `isos backends remove <id> <version>` | 检查已安装包的类别，再卸载精确版本。 |
| `isos services list` | 列出已配置服务。 |
| `isos services validate` | 验证已配置的服务规格。 |
| `isos services status [id]` | 读取指定服务或全部已配置服务的状态。 |
| `isos services start <id>` | 通过管理器启动指定服务。 |
| `isos services stop <id>` | 通过管理器停止指定服务。 |
| `isos services restart <id>` | 通过管理器重启指定服务。 |
| `isos services logs <id> [--lines <n>]` | 读取指定服务日志，默认 100 行。 |
| `isos services adapter models <repo> <alias>` | 输出 models 提供方适配器的托管命令。 |
| `isos services install [<id>] [install-options]` | 以此类别选择条件请求安装包。 |
| `isos services remove <id> <version>` | 检查已安装包的类别，再卸载精确版本。 |

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [IsOS 命令行指南][doc:isos.commands]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：start/cli</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [CLI 配置与本地文件](configuration_cn.md)
  - [通过 CLI 调试节点](debug_cn.md)
  - [EI 首次使用](ei_cn.md)
  - [EOS 首次使用](eos_cn.md)
  - [MuJoCo 视觉模型演示](mujoco_cn.md)
  - [IsOS 软件包管理器](packages_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:isos.commands]: <../cli_cn.md>
[doc:isos.first-deployment]: <../../start_cn.md#doc-isos-first-deployment>
[doc:packages]: <packages_cn.md>
[doc:packages.configure-and-compose]: <packages_cn.md#doc-packages-configure-and-compose>
[doc:project]: <../../../README_cn.md>
[doc:sdk.node.inspection]: <../../api/node/registry-and-inspection_cn.md#doc-sdk-node-inspection>
<!-- doc-links:end -->
