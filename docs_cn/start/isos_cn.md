# IsOS 首次使用

[English][doc:isos.first-use:en]

从[仓库 README][doc:project]开始：安装 → 打开 IsOS → 配置设备 → Apply → Run。

<a id="installation"></a><a id="doc-isos-installation"></a>

## 安装和升级 IsOS

<a id="doc-isos-production"></a>

### 生产模式：已发布产品

从配置的发布仓库下载匹配主机架构的归档及相邻 `.sha256`。使用匹配源码工作区的根安装脚本；归档安装需要系统 `python3.12` 和 `sha256sum`。

```sh
# 在下载目录运行，替换成实际校验文件名。
CHECKSUM_FILE="REPLACE_WITH_DOWNLOADED_ARCHIVE.tar.gz.sha256"
sha256sum -c "$CHECKSUM_FILE"
./install.sh --bundle /absolute/archive.tar.gz --prefix "$HOME/.local/isos"
export PATH="$HOME/.local/isos/bin:$PATH"
isos  # 或：isos web / isos tui
```

安装脚本检查内部清单和主机架构后才切换 `current`；损坏归档不改变现有安装。接入硬件前，先完成下文的首次部署配置。

**`isos update`：** 列出可用版本，不修改文件。

**`isos upgrade [version]`：** 从配置的 GitHub 仓库下载平台包与校验值，经验证后用同一安装脚本暂存。

明确重启现有服务和部署后，才会使用新程序。

<a id="doc-isos-development"></a>

### 开发模式：从源码运行

准备完整源码目录及 Rust Cargo、系统 `python3.12`、uv、Node 22 和 npm 10：

```sh
./install_dev.sh
./isos  # 后续：./isos <command> [arguments]；./isos.sh 等价。
```

`install_dev.sh` 构建 Rust、同步 EI 依赖、构建 UI 并选择本地开发模式。它写入被忽略的启动／构建输出。已安装包直接使用磁盘上已验证的文件；此脚本不重新构建外部源码包。它不创建系统安装。

```sh
# install_dev.sh 选择当前工作区的程序：
#   IsOS 管理器：target/debug/isos
#   EOS 工作进程：target/debug/aether-*
#   EI 运行时：ei/bin
#   UI 资源：ui/dist/local
# 配置：工作区文件；ISOS_CONFIG / ISOSUI_CONFIG 可显式覆盖。
# 数据：从任意工作目录使用工作区 data/；ISOS_HOME 可显式覆盖。
```

修改组件后先重建再重启管理器。重复构建使用 Cargo 增量和 `uv sync`；UI 源码、锁文件、构建脚本、源码提交、工具版本及 API 地址匹配时复用 Web/TUI 输出。UI 输入变化仅重建本地 Web/TUI。`install.sh` 也复用匹配的 npm 依赖和 UI 输出，但仍构建 Rust、EI。其 `--no-build` 暂存已有产品输出，使用前先针对预期源码构建并检查。

> **提示：** IPC 不可用或 HTTP 对应另一管理器？先停止对方部署，再终止其状态 PID；也可选择未占用的 `ISOS_HTTP_PORT`／`ISOSUI_PORT`。

```sh
# 在源码目录外检查；先停止活动部署，再终止状态中的 PID。
(cd /tmp && ~/.local/isos/bin/isos status --json)
MANAGER_PID="REPLACE_WITH_STATUS_PID" # 从 status 输出复制数字 PID。
kill -TERM "$MANAGER_PID"
# 回到源码目录：
./isos.sh web
./isos.sh status --json
./isos.sh logs all --level debug --lines 200
```

持久事件：`data/log/isos.jsonl`。

**从源码安装产品：** 使用相同前提条件，从 `PATH` 或 `${CARGO_HOME:-$HOME/.cargo}/bin/cargo` 查找 Cargo：

```sh
./install.sh --prefix "$HOME/.local/isos"
# 等价委托：isos install /absolute/source-checkout
```

安装脚本构建 Rust、EI 平台配方和 Web/TUI，将管理器、EOS 程序、EI 文件／wheel／依赖与客户端暂存到 `releases/`，验证 `MANIFEST.sha256` 后原子切换 `current`。Run 无需构建 Python 包。将 `bin/isos` 所在目录加入 `PATH`；明确重启现有服务／部署。根 CMake 仅供开发，不提供产品安装目标。

### 启动选择与通用设置

**选择运行环境：** 默认是产品模式。`install_dev.sh` 成功后仅将 `ISOS_MODE=dev` 写入被忽略的仓库根目录 `.env`；其余设置继续使用受版本管理的 TOML 默认值。源码 `isos.sh`、`install.sh` 与 `install_dev.sh` 加载此文件，不执行 shell 展开。显式进程变量（包括空值）优先。

```sh
# 准备源码开发构建后，可选的本地 .env 设置：
ISOS_MODE=dev
# 单次命令的显式变量优先于 .env：
ISOS_MODE=product ./isos web
```

安装启动器继承进程环境，不发现工作目录中的 `.env`。未提供模式覆盖时，所选 home 的 `config/isos.toml` 中 `[launch] mode` 选择运行模式。`isos init --mode` 仅更新该字段，保留其他设置与注释，不使用独立启动文件。

**选择安装位置：** 直接编辑[可用 IsOS 配置](../../config/isos.toml)中的 `[install]`。所有默认条目均为注释参考。保留注释即使用内置默认值，仅取消有意覆盖项的注释，无需复制示例。安装脚本暂存产品，不改变源码工作区的启动模式。

```toml
# config/isos.toml
[install]
prefix = "~/.local/isos" # --prefix 优先于 ISOS_INSTALL_ROOT，再读取此值
release_repository = "Island-Team/isos-aether" # ISOS_RELEASE_REPOSITORY 可覆盖
channel = "stable" # ISOS_RELEASE_CHANNEL 可覆盖
# ISOS_INSTALL_CONFIG 选择其他 update/upgrade TOML 文件。
```

**选择客户端：** 在 [ui.toml](../../config/ui.toml) 中取消所需 `[ui]` 与 `[connection]` 设置的注释。安装客户端读取 `share/isos/config/ui.toml`。`ISOS_CONFIG` 选择共享的绝对路径覆盖；`ISOSUI_CONFIG` 可为客户端设置选择另一文件。

```toml
# config/isos.toml
[ui]
default_interface = "web" # web 或 tui：裸命令 isos 打开的界面
locale = "en" # en 或 cn

[connection]
startup_timeout_ms = 30000 # CLI 启动等待；1000–60000 毫秒
poll_interval_ms = 2000 # TUI 刷新；500–10000 毫秒
```

IsOS 验证设置，在 `/api/isos/v1/system/ui-config` 提供非秘密值。`/isosui-runtime.json` 提供 Web API 地址，包括变化后的 `ISOS_HTTP_PORT`。

<a id="configuration"></a>

## 配置 IsOS

**五份运行时文件：** `config/` 仅包含以下 TOML；安装版在 `share/isos/config/` 保留相同名称。操作默认值为代码提供的注释参考，仅取消有意覆盖的注释；提示与资源声明仍是生效数据。

| 文件 | 所有者与用途 |
| --- | --- |
| [isos.toml](../../config/isos.toml) | 管理器、安装／更新与启动选择 |
| [ui.toml](../../config/ui.toml) | Web/TUI 偏好与连接设置 |
| [ei.toml](../../config/ei.toml) | EI 操作设置、模型绑定与模式 |
| [prompt.toml](../../config/prompt.toml) | 作者定义的提示模板与预算 |
| [eos.toml](../../config/eos.toml) | EI/SDK 客户端使用的 EOS 契约／资源根；执行器设置仍归已验证图／软件包 |

构建清单保留在所属包，版本元数据位于 `contract/version-support.toml`。

**开发覆盖：** 除非机器需要不同值，否则保留默认设置。仅源码开发需要的变更放入被忽略的 `.env`；[`.env.example`](../../.env.example)展示模式、端口和语言示例。不要在 `.env` 中重复全部 TOML 值。优先级是显式进程环境 → 源码 `.env` → 已取消注释的 TOML 覆盖 → 内置默认值。

**私有覆盖：** 私有设置放入被忽略的 `config/custom/` 或检出目录外，并以 `ISOS_CONFIG` 选择绝对路径文件。缺失字段使用内置默认值。`ISOS_INSTALL_CONFIG` 与 `ISOSUI_CONFIG` 优先于各自消费者的共享选择器；字段环境变量优先，安装器 `--prefix` 拥有最高前缀优先级。选择器要求存在的绝对路径文件；畸形来源和未知节被拒绝。每个消费者验证共享文件中自己拥有的节。

退役的本地启动／安装／UI 文件已先归档再移除。`ISOS_INSTALL_CONFIG` 与 `ISOSUI_CONFIG` 仍可显式选择标准五份文件外的私有文件。不要把凭据、私有端点或机器路径写入受版本管理的可移植文件。源码包包含注释参考和作者定义的提示／资源数据，排除被忽略的私有覆盖。私有图草稿继续忽略，共享 demo／布局保持可移植。EOS 设置仍归节点／软件包配置。[EI 首次使用][doc:ei.first-use]拥有 EI 覆盖与凭据说明。

**保存持久设置：** 大多数设置无需条目。在参考文件中取消对应表与键的注释，或选择仅包含差异的私有文件。例如：

```toml
# 仅此有意覆盖生效，其余设置全部使用内置值。
[logging]
replace = false # Keep one folder per manager launch.
level = "info"
detail = "standard"
flow_interval_ms = 1000
```

完整设置列表、单位、边界及示例归参考文件。重新注释或移除覆盖即可恢复默认值；不要把全部记录的默认值复制到 `.env` 或私有 TOML。

**日志目录与保留：** 默认 `logging.replace = true` 将生产者文件对直接写入 `data/log/`。禁用替换时创建 `data/log/<UTC-launch-time>/`，并将 `data/log/latest` 指向该文件夹。新管理器启动统一协调一次；owner 重新附着、活动或未知运行以及普通 CLI 读取保持已选目录。独立 owner 工具安全追加。多 EOS owner 使用 `eos-<instance>.log`，独立 EOS 使用 `eos.log`，EI 使用 `ei.log`。持久命令日志和回执不属于诊断日志，不受替换策略影响。

| `[logging]` 设置 | 默认值 | 边界与含义 |
| --- | --- | --- |
| `level`、`detail`、`flow_interval_ms` | `info`、`standard`、`1000` | 严重性、细节及逐流间隔遵循[共享策略][doc:sdk.foundation]。 |
| `replace` | `true` | 布尔值，选择扁平替换或按启动时间分目录。 |
| `max_bytes`、`backups` | `8388608`、`5` | 单文件轮转阈值 65536–100000000 字节；保留 1–10 个轮转文件。 |
| `keep_launches` | `20` | 保留 1–1000 次归档启动，包含当前归档文件夹。 |
| `max_total_bytes` | `1073741824` | 受管归档总量 65536–1099511627776 字节；不清理当前启动。 |
| `default_source` | `all` | CLI 来源选择，不是写入过滤。 |

对应环境覆盖为 `ISOS_LOG_LEVEL`、`ISOS_LOG_DETAIL`、`ISOS_LOG_FLOW_INTERVAL_MS`、`ISOS_LOG_REPLACE`、`ISOS_LOG_MAX_BYTES`、`ISOS_LOG_BACKUPS`、`ISOS_LOG_KEEP_LAUNCHES`、`ISOS_LOG_MAX_TOTAL_BYTES` 和 `ISOS_LOG_DEFAULT_SOURCE`。IsOS 向子进程传递具体 `ISOS_LOG_DIR` 和生产者文件名。显式注入的绝对 `ISOS_LOG_DIR` 选择调用者管理的现有会话，不触发替换或另建归档。存储文本不含颜色控制码；`isos logs` 在终端为严重性着色并遵循 `NO_COLOR`。

**分开归属方配置：** EI 设置位于 `config/ei.toml`；`config/deployments/` 中生成的部署图是被忽略的本地状态。EOS 设置来自图节点，Apply 渲染已验证投影，`eos.toml` 声明资源而不覆盖节点或 Dispatcher 策略。Apply 验证 EI 程序／设置字节，并仅提供隔离投影。

**选择本地覆盖：** 使用绝对路径；安装版默认使用包内配置。相对 TOML 路径遵循仓库配置布局；旧 `~/.config/isos/active.env` 不再读取。

```sh
# 运行前替换这些路径；同一管理器全程使用相同环境。
export ISOS_CONFIG=/absolute/path/to/isos.toml
export ISOSUI_CONFIG=/absolute/path/to/isosui.toml
# 可选：两个 EI 程序共用的解释器。
# export EI_PYTHON=/absolute/path/to/python
```

**选择存储：** 配置、状态与诊断使用同一主目录。清理和迁移由[数据布局](#可变数据目录)维护。

```sh
export ISOS_HOME=/absolute/path/to/isolated-isos-home # 便携式主目录
# config/；data/<owner>/；data/isos/run/
# IsOS 记录／日志：data/isos/state/、data/isos/log/
# EOS 日志／socket：data/eos/state/journal/、data/eos/run/
# EI 状态：data/ei/state/

# 未设置 ISOS_HOME 时，用户模式使用：
# ~/.config/isos；${XDG_DATA_HOME:-~/.local/share}/island/<owner>
# ${XDG_RUNTIME_DIR:-/run/user/<uid>}/island/isos
# 系统模式：ISLAND_MODE=system 选择 /etc/island/isos、
# /var/lib/island/<owner> 和 /run/island/<owner>。
```

> **提示：** Apply 在 `defaults` 阶段报 `generated_invalid_default` 表示 EI 出厂设置路径错误。源码工作区应解析到 `config`；修正路径、重建 IsOS 并重启管理器。

> **提示：** 配置错误指出文件／行或字段。修正 TOML 或覆盖环境变量；缺少 `ISOS_CONFIG` 文件时创建文件或取消变量。无效覆盖在启动前失败。

**排查设置失败：** 在另一终端启动 `isos serve`，然后运行：

```sh
isos doctor
curl -fsS http://127.0.0.1:16000/api/isos/v1/graph
isos logs all --level debug --lines 200
# IsOS 事件：data/log/isos.jsonl
# EI 事件：data/log/ei.jsonl
# 两者级别均为 trace/debug/info/warn/error。
# 命令失败包含命令及有界错误代码；
# 缺少 IsOS core 时也记录安全校验原因。
```

**隔离软件包版本：** profile 在共享存储上为每包选择一个版本；目录和卸载见 [profile 操作][doc:packages.profiles]。

```sh
isos --version # 也可使用 -v 或 -V；显示产品版本。
isos profile create demo --graph /absolute/demo.nodes.json
isos --profile demo pkg install --graph /absolute/demo.nodes.json
# 验证、Apply 与 Run 均保留 --profile demo。
```

<a id="first-use"></a><a id="doc-isos-first-deployment"></a>

## 验证、Apply 与运行

验证默认演示前先准备[机器人示例](#model-controlled-robot-example)。无软件包首次运行可在独立新 home 使用 `isos config init --template mock`。切换模板不会覆盖已有图文件。

```sh
export ISOS_HOME=/absolute/path/to/isolated-isos-home
isos config init
# 验证前先安装并配置MuJoCo 源码包，见后文机器人设置。
isos config validate "$ISOS_HOME/config/graph-pool/demo.nodes.json"
DEMO_REVISION="$(sha256sum "$ISOS_HOME/config/graph-pool/demo.nodes.json" | cut -d ' ' -f 1)"
isos config apply "$ISOS_HOME/config/graph-pool/demo.nodes.json" --revision "$DEMO_REVISION"
isos serve
```

在另一个终端使用相同环境。`serve` 保持前台运行。`isos start` 报告 owner 就绪后，打开 Monitor，输入目标，点击 **Send goal** 后点击 **Start**。检查会话状态与相机，结束时执行 `isos deployment stop`。

```sh
isos start
isos status --json
# 在 Monitor 中 Send goal 后 Start，检查结果后再停止。
isos deployment stop
isos status --json
```

此隔离主目录使用所选安装的可执行文件和默认配置；源码环境先执行上面的 `install_dev.sh`，并使用 `./isos` 代替 `isos`。已启动管理器需要相同的目录、端口与覆盖值。

## 推理示例

选择[相机／提供方示例](../../examples/inference.nodes.json)或[使用池的版本](../../examples/pooled-inference.nodes.json)。按[软件包指南][doc:packages]安装并配置精确相机包，再按[提供方配置][doc:design.eos.providers]创建私有文件。在启动管理器及其 EOS 所有者前导出 EOS_PROVIDERS_CONFIG，端点与凭据不进入图。

将选定示例复制到 home 图池，验证并 Apply 精确修订，然后 Run。检查相机及提供方健康，结束时部署 Stop。提供方配置变化需要重新 Apply。[推理节点][doc:nodes.eos.inference]定义支持能力，[池资源][doc:sdk.eos.pools]定义额外资源绑定。

<a id="doc-isos-cli"></a>

## IsOS 命令行

可执行顺序见[首次部署](#first-use)，准确选项见 `isos --help`／`<子命令> --help`。命令操作选定 home 与管理器。

| 任务 | 命令 | 所属说明 |
| --- | --- | --- |
| 查看产品版本 | `isos -v`、`isos --version` | [版本身份][doc:versions.current-version-identities] |
| 选择隔离 profile | `isos profile create <name> --graph <file>`、`isos --profile <name> pkg install --graph <file>` | [启动 profile][doc:packages.profiles] |
| 准备主目录 | `isos config init [--template demo\|mock]`、`isos config validate`、`isos config apply <pool-file> --revision <sha256>` | [配置](#first-use)和[图 API][doc:interfaces.server.isos.graph-api-v1] |
| 打开控制平面 | `isos`、`isos web`、`isos tui`、`isos serve`、`isos serve --no-ui` | [服务启动][doc:design.isos.runtime] |
| 运行部署 | `isos run`、`isos run --no-ui`、`isos start`、`isos status --json`、`isos deployment stop` | [服务与所有者生命周期][doc:design.isos.runtime]和[运行时 API][doc:interfaces.server.isos.runtime-api-v1] |
| 测试无软件包演示 | `isos demo activate <event-id>`、`isos demo result <event-id>`、`isos demo monitor` | [浏览器事件契约][doc:interfaces.server.isos] |
| 查看证据 | `isos logs --current`、`isos doctor` | [日志][doc:design.isos.logger]和[配置](#first-use) |
| 管理软件包 | `isos pkg install`、`isos pkg link`、`isos pkg update`、`isos pkg upgrade` | [软件包][doc:design.isos.pkg]和[软件包契约][doc:sdk.package] |
| 更新产品 | `isos update`、`isos upgrade` | [安装与升级][doc:isos.installation] |
| 紧急关闭 | `isos stop` | [依赖停止][doc:interfaces.server.isos.dependent-stop-contract] |

Apply 要求图池文件当前字节的精确修订。生命周期：

```mermaid
stateDiagram-v2
  [*] --> Idle: serve / 控制平面与空闲 EI + EOS
  Idle --> Running: run / 启动部署工作进程
  Running --> Idle: deployment stop / 保留归属方服务
  Idle --> Shutdown: isos stop / 紧急路径
  Running --> Shutdown: isos stop / 紧急路径
```

`serve` 不启动部署工作进程；`isos stop` 是独立的紧急关闭路径。

### 完整命令索引

此索引覆盖当前解析器中的所有命令，包括内部入口。`<...>` 表示必填值，`[...]` 表示可选项，`...` 表示可重复，分号分隔不同调用。全局 `--profile <name>` 选择配置档；`--deployment <name>` 选择部署（默认 `default`，可由 `ISOS_DEPLOYMENT` 指定）。`pkg` 的别名为 `packages`。

**帮助与补全：** `isos` 不带命令时初始化并打开配置的工作台；`isos --help`（也可用 `-h`）、`isos help [command]` 和 `isos <command> --help` 提供帮助。`isos --version`、`isos -v`、`isos -V` 输出版本。隐藏选项 `isos --generate-completion <shell>` 输出补全脚本，支持 bash、elvish、fish、powershell、zsh；帮助、版本和补全不会初始化主目录。

**启动与生命周期:**

| 调用 | 用途 |
| --- | --- |
| `isos init [--mode dev\|product]` | 初始化主目录和启动模式，不启动进程。 |
| `isos web`; `isos tui`; `isos open` | 打开浏览器或终端工作台，或本地配置页面。 |
| `isos serve [--ui-live \| --no-ui]` | 前台提供 UI/API；实时 UI 与仅 API 模式互斥。 |
| `isos run [--no-ui]`; `isos start`; `isos restart` | 运行、启动已启用节点，或停止后重新启动已保存的部署。 |
| `isos status [--json]`; `isos deployment status` | 检查部署状态；后者仅查询已 Apply 的部署。 |
| `isos deployment stop` | 通过所属进程停止已 Apply 的部署。 |
| `isos stop [--code-stdin]` | 工作区紧急关闭；可从标准输入读取已配置的停止码。 |
| `isos physical-stop check`; `isos physical-stop stop` | 检查候选进程，或请求所属进程控制的关闭并检查剩余候选。 |
| `isos physical-stop recover --run-id <id> --attest-safe` | 为中断的历史 Stop 记录操作员已核查的安全状态；不会发送进程信号，也不会自行证明安全。 |
| `isos doctor`; `isos logs [source] [--lines <n>] [--level <level>] [--format <format>] [--follow] [--current]` | 检查就绪状态或读取统一日志。来源默认 all（ISOS_LOG_DEFAULT_SOURCE 可覆盖）；默认 100 行、info、log。级别：trace/debug/info/warn/error；格式：log/jsonl/json。 |
| `isos install <source>`; `isos update`; `isos upgrade [version]` | 从源码检出目录安装、列出产品发行版，或安装已验证的产品发行版。 |
| `isos auth login`; `isos auth logout`; `isos auth whoami` | 登录、撤销并移除本地会话，或查看 Island-port 账户。 |
| `isos daemon` | 内部专用的 Unix 套接字管理器 API；通常由 IsOS 启动。 |

**配置档、图与诊断:**

| 调用 | 用途 |
| --- | --- |
| `isos profile create <name> [--path <absolute-home>] [--store <absolute-store>] [--graph <file>]`; `isos profile list`; `isos profile show <name>` | 创建隔离启动目标、列出配置档，或查看指定配置档。 |
| `isos config init [--template demo\|mock] [--output <path>]` | 初始化图；默认 demo，保留现有文件。 |
| `isos config show`; `isos config validate <file>`; `isos config apply <file> [--revision <sha256>]` | 查看、验证或 Apply 已保存的图；使用精确 SHA-256 进行修订校验。 |
| `isos demo activate <event-id>`; `isos demo result <event-id>`; `isos demo monitor` | 提交演示激活、查询同一事件，或读取机械臂观测。 |
| `isos node list [--owner isos\|ei\|eos] [--json]`; `isos node info <node> [--json]` | 通过所选服务器查看图节点与所属进程可用性。 |
| `isos node echo <node> <port> [--once \| --count <n>] [--timeout <seconds>] [--rate <hz>]`; `isos echo <node> <port> [options]` | 读取被动输出快照；快捷命令选项相同。数量须为正；超时默认 30 秒（1–3600），频率默认 5 Hz（1–20）。 |
| `isos node pub <node> <port> --file <json-file-or->`; `isos pub <node> <port> --file <json-file-or->` | 发布一条已准入的调试输入；- 表示标准输入。限制与授权见下方调试指南。 |

**包命令:**

| 调用 | 用途 |
| --- | --- |
| `isos pkg search [query]`; `isos pkg info <id> [--version <version>]`; `isos pkg list [--json]`; `isos pkg node-sets` | 发现包并查看已安装收据或节点集；info 默认 latest。 |
| `isos pkg requirements --graph <file>`; `isos pkg sync [--graph <file>] [--approve-download <digest>]... [--approve-plan <digest>]` | 更新已保存的需求，或准备精确版本；sync 省略图时使用部署绑定。 |
| `isos pkg install [<id>] [install-options]`; `isos pkg install --graph <file> [--approve-download <digest>]... [--approve-plan <digest>]` | 安装单个包或图的全部精确需求；共享安装选项见下文。 |
| `isos pkg update`; `isos pkg upgrade [id] [--approve-download <digest>]` | 发现已安装包的升级，或安装升级；下载批准需要指定 ID。 |
| `isos pkg configure <pin> [--service <instance>]`; `isos pkg config show <pin>`; `isos pkg config validate <pin> <file>`; `isos pkg config import <pin> <file> --revision <revision>` | 编辑、查看、验证或按修订校验导入部署本地包配置。 |
| `isos pkg link <id> <version> <path> [--manifest <file>]`; `isos pkg verify <manifest> <asset>` | 链接显式载荷，或验证清单与归档组合。 |
| `isos pkg graphs <id> <version>`; `isos pkg install-graph <id> <version> <graph-id> --name <name> [--approve-plan <digest>]` | 列出包内图，或准备依赖后导入新草稿，不执行 Apply 或 Run。 |
| `isos pkg preview-set <id> <version> <set-id> <graph> [--values <file>]` | 输出节点集组合预览，不保存或 Apply。 |
| `isos pkg check --source <path> --version <version> --output <directory> [--graph <file>]... [--package-config <file>]` | 构建并验证隔离候选；仍需运行时回放才能完成资格验证。 |
| `isos pkg release --checked <directory>`; `isos pkg upload <manifest> <asset>`; `isos pkg publish --manifest <file>` | 发布合格资产、上传 GitHub 草稿发行版供审查，或向 Island-port 提交已上传清单。 |
| `isos pkg uninstall <id> <version>`; `isos pkg remove <id> <version>` | 检查引用后移除精确发行版；remove 为别名。 |

**技能、后端与服务:**

| 调用 | 用途 |
| --- | --- |
| `isos skills list [--json]`; `isos skills info <node>`; `isos skills status <node> [--json]`; `isos skills install [<id>] [install-options]`; `isos skills remove <id> <version>` | 查看技能节点，安装或移除技能包。 |
| `isos backends list [--json]`; `isos backends info <node>`; `isos backends status <node> [--json]`; `isos backends install [<id>] [install-options]`; `isos backends remove <id> <version>` | 查看后端节点，安装或移除后端包。 |
| `isos services list`; `isos services validate`; `isos services status [id]` | 列出已配置服务、验证全部规格，或查看状态。 |
| `isos services start <id>`; `isos services stop <id>`; `isos services restart <id>`; `isos services logs <id> [--lines <n>]` | 控制单个服务或读取日志（默认 100 行）。 |
| `isos services adapter models <repo> <alias>` | 输出 models 提供方适配器的托管命令。 |
| `isos services install [<id>] [install-options]`; `isos services remove <id> <version>` | 通过共享包流程安装或移除服务包。 |

**共享安装选项：** `pkg install`、`skills install`、`backends install` 和 `services install` 使用同一组选项：`--version <version>`（默认 `latest`）、`--manifest <file>`、`--asset <file>`、`--source <path>`、`--allow-source-build`、`--allow-unapproved`、`--reinstall`、可重复的 `--approve-download <digest>`、`--approve-plan <digest>` 以及 `--graph <file>`。图模式不能与单包 ID、version、manifest、asset、source、allow-source-build、allow-unapproved 或 reinstall 组合；reinstall 与 source 互斥。批准摘要必须来自实际预览。精确版本、配置、引用保护与发布资格遵循[包操作指南][doc:packages]和[包契约][doc:sdk.package]；命令可用不代表节点具备运行时能力。

<a id="clients"></a>

## Web 与终端客户端

**Web：** 服务就绪后打开 /en/isos 或 /cn/isos。在 Home 查看配置及所有者就绪，在 Graph 打开池文件、配置节点、检查、保存并 Apply，然后 Run。未保存修改仍是草稿。精确包与服务设置见[软件包配置][doc:packages.configure-and-compose]。

**终端：** 运行 `isos tui`；构建客户端也接受 --origin 和 --locale en|cn。按 1–4 切换 Home、EOS、EI 和日志，f 刷新。连续按两次 r 运行、两次 s 停止，x 取消确认，q 退出客户端。退出不会停止管理器。

**Monitor：** Run 后打开 Monitor，选择配置相机，查看模型输出及当前运行日志，结束时使用可见的部署 Stop。虚拟相机控制、图编辑及面板行为仅由[客户端指南][doc:design.isos.ui.webui]定义。图绑定见[内置 UI 参考][doc:nodes.isos.ui.monitor]。

**操作追踪：** 将诊断记录中的操作关联 ID 复制到当前日志 API 或 Web 的关联筛选。新的 [foundation 身份][doc:sdk.foundation] 包含索引祖先关系，选择规范父身份会包含后代记录，旧身份仍精确匹配。保留所选 Run 与来源筛选；匹配追踪永远不能替代实际 EOS 命令回执。

**日志与恢复：** 打开当前运行日志或使用 `isos logs --current`，从首次就绪或失败事件开始。重试前对照同一运行的状态和回执。命令超时表示结果不确定；Stop 点击需等待 IsOS 返回结果。使用 `isos doctor` 排查本地准备失败。[日志选择][doc:interfaces.server.isos.logcursors]及 [Stop 结果][doc:interfaces.server.isos.dependent-stop-contract]定义精确规则。

## 可变数据目录

IsOS、EOS 和 EI 各自拥有独立的可变数据目录。源码和便携安装使用 `data/<owner>/`，其中 `<owner>` 为 `isos`、`eos` 或 `ei`。系统安装使用 `/var/lib/island/<owner>/`，共享诊断位于 `/var/lib/island/log/`，并将开机期间有效的套接字和锁放在 `/run/island/<owner>/`。`etc/` 下的配置和 `share/` 下的发行资源不属于可变数据。

| 目录 | 内容 | 运维操作 |
| --- | --- | --- |
| `state/` | 官方持久记录和归属方记忆 | 备份；不要当作缓存清理。 |
| `user/` | 官方记录之外的用户提供或创建的文件 | 备份；仅由用户决定删除。 |
| `attachments/` | 附属于记录或运行的文件 | 与关联记录一起保存。 |
| `cache/` | 可重新生成的下载和派生数据 | 仅在归属方停止后清理。 |
| `../log/` | owner 目录旁的共享诊断根目录 | 按日志保留策略处理。 |
| `tmp/` | 短期工作文件 | 归属方停止后可清理。 |
| `run/` | 实时套接字、锁和进程文件 | 归属方启动时清理过期条目。 |

仅在需要时创建目录。名为 `cache` 的目录必须可重新生成；保存的图、归属方记忆和用户文件不能放在其中。仓库测试证据保存在被忽略的 `data/test/<run-id>/`；开发工具缓存保存在 `data/cache/tools/`。按[证据清理流程][doc:testing]退役过时日志与测试运行，保留已保存状态和私有配置。

**旧数据目录迁移：** 先停止所有归属方并备份，在安装根目录选择一条命令：

**`var/lib/<owner>/` 或旧 `ISOS_HOME/data/`：** `python3 scripts/migrate_var_data.py .` → 角色目录

**旧 XDG 默认布局：** `python3 scripts/migrate_var_data.py --xdg "$XDG_DATA_HOME"`，使用实际根目录（通常 `~/.local/share`）；`<根>/isos/` → `<根>/island/isos/`，托管 EI 状态 → `<根>/island/ei/`

**标准系统根目录：** 确认 `/var/lib/island/<owner>/` 和 `/var/log/island/<owner>/` 后，以写入权限执行 `python3 scripts/migrate_var_data.py --system /`。归属方文件 → 角色目录；日志 → `log/`。

工具检查符号链接／特殊文件，经临时目标复制持久文件，验证 SHA-256 后公布。重试接受相同内容；目标不同则停止。旧文件保留。不复制缓存、socket 或临时文件；旧便携 `var/log/` 留在原处。系统迁移不改 `/var/cache/island` 和 `/run/island`。自定义根目录需按相同映射人工审核复制。

> **提示：** 中断可能留下 `.migration-pending`，检查并删除后重试。启动归属方，验证保存记录、用户文件和新路径，再清理旧文件。

<a id="model-controlled-robot-example"></a><a id="doc-isos-first-use-vision-model-robot-graph"></a>

## 视觉模型机器人图

标准[演示图](../../config/graph-pool/demo.nodes.json)遵循[机器人设计][doc:design.isos.robot]：

```mermaid
flowchart LR
  Inputs[全身状态 + 选定智能体视觉池 + 保留文本] --> Context[ei.cognition.context.robot@v0.2]
  Context --> Model[ei.cognition.model.llama@v0.2]
  Model --> Dispatch[ei.bridge.command.dispatch@v0.2]
  Dispatch --> Ingress[eos.interface.ingress.command@v0.2]
```

CLI 初始化、缺文件草稿及**载入当前节点演示**使用此图；无软件包 mock 图另行提供。

**安装仿真器源码：** 演示需要 `island/mujoco-sim`。先按软件包的前提要求准备本地[源码工作区](https://github.com/Island-Team/isos-mujoco-sim)，再安装到演示使用的同一 IsOS 主目录或 profile：

```sh
isos pkg install --source /absolute/path/to/isos-mujoco-sim --version source --allow-source-build
```

审查并批准展示的依赖／构建计划。保存的演示在每个 MuJoCo 节点和适配器引用中使用 `version:"source"`，并在 `requirements.packages` 中使用 `source`；管理器将其解析为已验证的数字版本源码构建，不改写保存图。按照[软件包配置][doc:packages.configure-and-compose]设置已安装 RoboCasa 服务的资源、Python 解释器、机器人与任务。提交的演示使用 `PandaOmron`；硬件清单摘要必须与配置的机器人匹配。

**为其他机器人组合图：** 使用软件包 `tools/robot_graph.py` 发现硬件，然后：

```sh
ei/.venv/bin/python scripts/robot_graph.py FRAGMENT.json --model-port 18011 --output GRAPH.nodes.json
# 已登记源码目录的发现结果若带数字引用，
# 将每个 MuJoCo 节点／适配器包版本设为 source，再刷新：
isos pkg requirements --graph GRAPH.nodes.json
```

审查并保存到选定 home 图池，验证并 Apply 精确修订。

**llama 推理：** 外部视觉 llama.cpp 地址／端口及可选模型别名。默认直接模式 `enable_thinking=false`；仅在提供方支持时改为 `true`。推理输出从不作为执行器命令。

**相机：** 默认 1280×720，可调整分辨率、采集频率和 JPEG 质量。智能体视图分池保留；单个选定视图经有身份栅栏的二进制 JPEG 通道送入模型。

**模型相机选择：** 重绑图像接口资源，或组合时用 `--model-camera DEVICE_ID`。仅独立自由相机连接 UI Monitor。

**边界／调优：** 源 payload、池／资源、模型图像／请求限制超限拒绝，不静默缩小。组合器保留设置；在配置面板调优、Apply 并重新 Run。

Run 已验证／Apply 的图并等待实际归属方／硬件就绪。在 Monitor 或文本节点中，**发送目标**保留意图，**开始**启动有限会话。检查会话状态与命令；这些不验证任务成功。

**停止控制：** 取消会话并关闭已触及 Dispatcher 的准入；需新 Run 后才能重启该控制器。

**停止部署：** Monitor 工具栏在全屏仍可用；返回完整物理 Stop 结果。

**`iteration_limit`：** 配置动作预算耗尽，需再次显式 Start。

**完成 EOS 回执：** 适配器命令已完成，不代表目标成功。

> **提示：** 没有有效运动？对照会话状态、模型回答和关联 EOS 回执，检查 `control_id`、载荷单位和缩放。合法的小幅手臂增量可能难以察觉，也不会关闭夹爪。禁用思考可减少推理工作，不能保证动作选择正确。

**更新已保存演示：** Git 同时跟踪 `config/graph-pool/demo.nodes.json` 和位置文件 `config/graph-pool/web-ui-demo.json`。

无记住的图库选择时，Graph 打开所选 home 的磁盘 `demo`。**载入当前节点演示**重读两份磁盘文件；**保存文件**按各自修订写回。

拉取共享文件并重新打开；图／布局变化无需重建管理器或浏览器。提交两份文件，加载前解决冲突。格式错误／冲突文件报错，不替换成编译模板。

独立 `ISOS_HOME` 拥有自己的图池，需明确复制两份共享文件。仅 demo 缺失时编译图提供草稿；`isos config init` 保留已有文件。

保存后审查硬件／软件包设置，刷新包配置，验证并 Apply 精确新修订。

已有登记源码目录时：

> **提示：** 包故障时 Graph 保留只读画布，视图可见时每 5 秒重试目录读取。如果仅安装了数字版本源码构建，而此演示选择 `source`，请用下方同步命令构建显式源码槽。通过 `isos pkg configure island/mujoco-sim@source` 配置该槽；配置属于所选版本。重建 EOS 后也要重启空闲所属进程，再 Apply 和 Run。

```sh
isos pkg sync --graph /absolute/path/to/demo.nodes.json
```

即使版本相同，旧清单也可能缺少当前端口。源码升级后重建开发程序，重启管理器**及空闲归属方**，再验证并 Apply 保存修订。存活归属方可能保留旧程序；这些操作不启动仿真。

> **提示：** 对照保存配置与当前描述符。RoboCasa 要求显式 `robot` 与发现结果匹配（提交演示为 `PandaOmron`）；新增必填字段不继承描述符默认值。按修订导入修复配置，刷新目录选项后重新 Apply。

测量反馈相对目标及支持限制见[上下文参考][doc:nodes.ei.cognition.context.bounded-target-execution]。

<a id="doc-isos-first-use-debug-graph-nodes"></a>

## 调试图节点

使用 isos serve --no-ui 启动 IsOS 服务器，再通过正常工作台/运行时控制 Apply 并 Run 所需图。诊断使用该服务器，不自行启动 worker。检查节点及已声明输出端口：

```sh
isos node list --owner ei
isos node list --json
isos node info ei/bridge/input/debug --json
isos node echo ei/bridge/input/debug activation --once --timeout 10
isos echo eos/primary/hardware/mock/arm_observer observation --count 5 --rate 5
```

`echo` 以 JSON Lines 输出变化的最新发布，媒体用摘要，跳过样本会报告。保留与可用性见[调试契约][doc:interfaces.server.isos.post-apiisosv1nodesdebug]。

```sh
# 读取一个变化样本；--count N 是互斥的替代方式。
# 有限读取未达到请求的样本数量时失败。
isos node echo ei/bridge/input/debug activation --once --timeout 10
# --timeout：整体轮询秒数；默认 30，范围 1–3600。
# 进行中的归属方请求最多可等待 12 秒 HTTP 超时。
# --rate：轮询 Hz；默认 5，范围 1–20。
```

Ctrl-C 仅分离，不停止部署。归属方失败、Stop 或 run/revision 变化结束读取。

**测试隔离输入：** 将已注册端口加入软件节点的 [debug_inputs][doc:sdk.node.debug-input-admission]，再保存、Apply 和 Run。示例使用 `ei/bridge/input/debug` 处的 `ei.bridge.input.trigger@v0.2`，输出不连接硬件。将以下新事件保存为 `payload.json`：

```json
{
  "event_id": "debug-1",
  "kind": "activate"
}
```

```sh
isos node pub ei/bridge/input/debug activation --file payload.json
cat payload.json | isos pub ei/bridge/input/debug activation --file -
```

每条命令发送一个消息；这两个示例是不同调用方式。发布不自动重试，成功只表示输入接纳，不表示任务或执行器完成。直接硬件/Dispatcher 发布及未声明调试输入会拒绝。测试后恢复空/省略的调试允许列表，并再次 Apply/Run。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project]

**深入阅读：**

- [EI 首次使用][doc:ei.first-use]
- [EOS 首次使用][doc:eos.first-use]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：start</summary>

浏览本目录的文档及下级目录。

- [上级目录](../README_cn.md)
- 同级文档：
  - [EI 首次使用](ei_cn.md)
  - [EOS 首次使用](eos_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.eos.providers]: <../core/eos/providers_cn.md>
[doc:design.isos.logger]: <../core/isos/logger_cn.md>
[doc:design.isos.pkg]: <../core/isos/pkg_cn.md>
[doc:design.isos.robot]: <../core/isos/robot_cn.md>
[doc:design.isos.runtime]: <../core/isos/runtime_cn.md>
[doc:design.isos.ui.webui]: <../core/isos/ui/webui_cn.md>
[doc:ei.first-use]: <ei_cn.md>
[doc:eos.first-use]: <eos_cn.md>
[doc:interfaces.server.isos]: <../api/server/isos_cn.md>
[doc:interfaces.server.isos.dependent-stop-contract]: <../api/server/isos_cn.md#doc-interfaces-server-isos-dependent-stop-contract>
[doc:interfaces.server.isos.graph-api-v1]: <../api/server/isos_cn.md#doc-interfaces-server-isos-graph-api-v1>
[doc:interfaces.server.isos.logcursors]: <../api/server/isos_cn.md#doc-interfaces-server-isos-logcursors>
[doc:interfaces.server.isos.post-apiisosv1nodesdebug]: <../api/server/isos_cn.md#doc-interfaces-server-isos-post-apiisosv1nodesdebug>
[doc:interfaces.server.isos.runtime-api-v1]: <../api/server/isos_cn.md#doc-interfaces-server-isos-runtime-api-v1>
[doc:isos.first-use:en]: <../../docs/start/isos.md>
[doc:isos.installation]: <isos_cn.md#doc-isos-installation>
[doc:nodes.ei.cognition.context.bounded-target-execution]: <../node/ei/cognition/context_cn.md#doc-nodes-ei-cognition-context-bounded-target-execution>
[doc:nodes.eos.inference]: <../node/eos/inference_cn.md>
[doc:nodes.isos.ui.monitor]: <../node/isos/ui/monitor_cn.md>
[doc:packages]: <../package_cn.md>
[doc:packages.configure-and-compose]: <../package_cn.md#doc-packages-configure-and-compose>
[doc:packages.profiles]: <../package_cn.md#doc-packages-profiles>
[doc:project]: <../../README_cn.md>
[doc:sdk.eos.pools]: <../api/sdk/eos/pools_cn.md>
[doc:sdk.foundation]: <../api/sdk/foundation_cn.md>
[doc:sdk.node.debug-input-admission]: <../api/sdk/node_cn.md#doc-sdk-node-debug-input-admission>
[doc:sdk.package]: <../api/sdk/package_cn.md>
[doc:testing]: <../testing_cn.md>
[doc:versions.current-version-identities]: <../changelog_cn.md#doc-versions-current-version-identities>
<!-- doc-links:end -->
