# CLI 配置与本地文件

选择正确的配置文件、运行模式和本地数据目录。

## 安装与配置详情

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

从已安装的管理器切换到源码版前，先停止活动部署，再终止管理器进程。同时运行多个管理器时，为它们分别设置不同的 API 端口和 IsOS 主目录。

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

安装脚本构建 Rust、EI 平台配方和 Web/TUI，将管理器、EOS 程序、EI 文件／wheel／依赖与客户端暂存到 `releases/`，验证 `MANIFEST.sha256` 后原子切换 `current`。Run 无需构建 Python 包。将 `bin/isos` 所在目录加入 `PATH`；明确重启现有服务／部署。根 CMake 仅供开发，不提供产品安装目标。归档导出与发布见[发布指南][doc:release]。

<a id="doc-isos-cli-default-ports"></a>

### 默认端口

| 组件 | 默认环回地址 | 配置位置 |
| --- | --- | --- |
| IsOS HTTP API 和随附 Web 工作台 | `127.0.0.1:17000` | `isos.toml` 的 `[server].http_port`，或 `ISOS_HTTP_PORT` |
| 独立 EI 操作员 WebSocket | `127.0.0.1:17001` | `ei.toml` 的 `[server].host` 和 `[server].port` |
| 独立 EI Live 模式使用的外部 EOS gRPC 端点 | `127.0.0.1:17002` | `ei.toml` 的 `[modes.live.gateway]` 须与外部服务一致 |

TUI 连接 IsOS。受管理的 EI 和 EOS 使用本地 Unix 套接字。软件演示只需要 IsOS 的 TCP 监听器。Fleet 模式为每个外部 EOS 实例配置端点。模型工作流可连接独立模型服务，例如 MuJoCo 演示使用的 `18011` llama 端点。实时 UI 开发需要单独的热重载端口，例如 `ISOSUI_PORT=17003 isos serve --ui-live`。

如需启动第二个管理器，使用独立的 IsOS 主目录，将下列配置写入被忽略的文件（例如 `config/custom/isos.toml`）。在源码目录通过 `ISOS_CONFIG="$PWD/config/custom/isos.toml"` 选择该文件。随附工作台使用同一个 API 端口。若需分开监听，可用 `[server].ui_port` 或 `ISOSUI_PORT` 指定另一个端口。IsOS 监听端口须在 `1024..65535` 范围内。

```toml
[server]
http_port = 17100
```

### 启动选择与通用设置

**选择运行环境：** `install_dev.sh` 成功后在被忽略的 `data/isos/` 下记录源码构建就绪状态。未设置模式时，源码启动器用它选择开发构建。若没有就绪的构建或显式模式，源码启动器使用产品模式。源码启动与安装脚本读取可选的仓库根目录 `.env`，不执行 shell 展开。显式进程变量（包括空值）优先。

```sh
# 准备源码开发构建后，可选的本地 .env 设置：
ISOS_MODE=dev
# 单次命令的显式变量优先于 .env：
ISOS_MODE=product ./isos web
```

安装启动器继承进程环境，不发现工作目录中的 `.env`。显式 `ISOS_MODE` 优先于所选 IsOS TOML 中的 `[launch] mode`。从源码运行时，可用 `ISOS_CONFIG` 选择此文件。`isos init --mode` 仅更新该字段，保留其他设置与注释，不使用独立启动文件。

**选择安装位置：** 直接编辑[可用 IsOS 配置](../../../config/isos.toml)中的 `[install]`。所有默认条目均为注释参考。保留注释即使用内置默认值，仅取消有意覆盖项的注释，无需复制示例。安装脚本暂存产品，不改变源码工作区的启动模式。

```toml
# config/isos.toml
[install]
prefix = "~/.local/isos" # --prefix 优先于 ISOS_INSTALL_ROOT，再读取此值
release_repository = "Island-Team/isos-aether" # ISOS_RELEASE_REPOSITORY 可覆盖
channel = "stable" # ISOS_RELEASE_CHANNEL 可覆盖
# ISOS_INSTALL_CONFIG 选择其他 update/upgrade TOML 文件。
```

**选择客户端：** 在 [ui.toml](../../../config/ui.toml) 中取消所需 `[ui]` 与 `[connection]` 设置的注释。安装客户端读取 `share/isos/config/ui.toml`。`ISOS_CONFIG` 选择共享的绝对路径覆盖；`ISOSUI_CONFIG` 可为客户端设置选择另一文件。

```toml
# config/ui.toml
[ui]
default_interface = "web" # 客户端偏好：web 或 tui
locale = "en" # en 或 cn

[connection]
startup_timeout_ms = 30000 # CLI 启动等待；1000–60000 毫秒
poll_interval_ms = 2000 # TUI 刷新；500–10000 毫秒
```

IsOS 验证设置，在 `/api/isos/v1/system/ui-config` 提供非秘密值。`/isosui-runtime.json` 提供 Web API 地址，包括变化后的 `ISOS_HTTP_PORT`。

<a id="configuration"></a><a id="doc-isos-cli-settings"></a>

## 配置 IsOS

**五份运行时文件：** `config/` 仅包含以下 TOML；安装版在 `share/isos/config/` 保留相同名称。操作默认值为代码提供的注释参考，仅取消有意覆盖的注释；提示与资源声明仍是生效数据。

| 文件 | 所有者与用途 |
| --- | --- |
| [isos.toml](../../../config/isos.toml) | 管理器、安装／更新与启动选择 |
| [ui.toml](../../../config/ui.toml) | Web/TUI 偏好与连接设置 |
| [ei.toml](../../../config/ei.toml) | EI 操作设置、模型绑定与模式 |
| [prompt.toml](../../../config/prompt.toml) | 作者定义的提示模板与预算 |
| [eos.toml](../../../config/eos.toml) | EI/SDK 客户端使用的 EOS 契约／资源根；执行器设置仍归已验证图／软件包 |

构建清单保留在所属包，版本元数据位于 `contract/version-support.toml`。

**开发覆盖：** 除非机器需要不同值，否则保留默认设置。持久设置放入本地 TOML；源码开发的变量覆盖可使用被忽略的 `.env`。[`.env.example`](../../../.env.example)展示模式、端口和语言示例。不要在 `.env` 中重复全部 TOML 值。优先级是显式进程环境 → 源码 `.env` → 已取消注释的 TOML 覆盖 → 内置默认值。

**私有覆盖：** 私有设置放入被忽略的 `config/custom/` 或检出目录外，并以 `ISOS_CONFIG` 选择绝对路径文件。缺失字段使用内置默认值。`ISOS_INSTALL_CONFIG` 与 `ISOSUI_CONFIG` 优先于各自消费者的共享选择器；字段环境变量优先，安装器 `--prefix` 拥有最高前缀优先级。选择器要求存在的绝对路径文件；畸形来源和未知节被拒绝。每个消费者验证共享文件中自己拥有的节。

退役的本地启动／安装／UI 文件已先归档再移除。`ISOS_INSTALL_CONFIG` 与 `ISOSUI_CONFIG` 仍可显式选择标准五份文件外的私有文件。不要把凭据、私有端点或机器路径写入受版本管理的可移植文件。源码包包含注释参考和作者定义的提示／资源数据，排除被忽略的私有覆盖。私有图草稿继续忽略，两份共享演示图保持可移植。EOS 设置仍归节点／软件包配置。[EI 首次使用][doc:ei.first-use]拥有 EI 覆盖与凭据说明。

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

**日志目录与保留：** 默认 `logging.replace = true` 将生产者文件对直接写入 `data/log/`。禁用替换时创建 `data/log/<UTC-launch-time>/`，并将 `data/log/latest` 指向该文件夹。新管理器启动统一协调一次；owner 重新附着、活动或未知运行以及普通 CLI 读取保持已选目录。独立 owner 工具安全追加。按实例运行的 EOS owner 使用 `eos-<instance>.log`，独立 EOS 使用 `eos.log`，EI 使用 `ei.log`。持久命令日志和回执不属于诊断日志，不受替换策略影响。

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

Apply 报 `generated_invalid_default` 时，将 EI 出厂设置路径改为源码目录下的 `config`，重建 IsOS 并重启管理器。

配置错误会指出文件、行号或字段。启动前修正 TOML 或覆盖它的环境变量。如果 `ISOS_CONFIG` 指向不存在的文件，创建该文件或取消该变量。

**排查设置失败：** 在另一终端启动 `isos serve`，然后运行：

```sh
isos doctor
curl -fsS http://127.0.0.1:17000/api/isos/v1/graph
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

## 推理示例

在本地复制 [`demo-mujoco`](../../../config/graph-pool/demo-mujoco.nodes.json) 并配置模拟器。若需目标推理，添加已声明的[推理节点][doc:nodes.eos.inference]，绑定到兼容的相机输出或[池资源][doc:sdk.eos.pools]。参照[提供方配置][doc:design.eos.providers]创建本地文件，并在启动管理器前设置 `EOS_PROVIDERS_CONFIG`。将端点与凭据保存在本地设置中。检查并 Apply 保存图，再 Run 并检查相机和提供方的健康状态。更改提供方配置后重新 Apply。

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

迁移中断后，检查并移除 `.migration-pending` 再重试。启动所有者并核实迁移后的记录与路径，再清理旧文件。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [IsOS 命令行指南][doc:isos.commands]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：start/cli</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [IsOS 命令参考](commands_cn.md)
  - [通过 CLI 调试节点](debug_cn.md)
  - [EI 首次使用](ei_cn.md)
  - [EOS 首次使用](eos_cn.md)
  - [MuJoCo 视觉模型演示](mujoco_cn.md)
  - [IsOS 软件包管理器](packages_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.eos.providers]: <../../specs/core/eos/providers_cn.md>
[doc:ei.first-use]: <ei_cn.md>
[doc:isos.commands]: <../cli_cn.md>
[doc:nodes.eos.inference]: <../../specs/node/eos/inference_cn.md>
[doc:packages.profiles]: <packages_cn.md#doc-packages-profiles>
[doc:project]: <../../../README_cn.md>
[doc:release]: <../../release_cn.md>
[doc:sdk.eos.pools]: <../../specs/core/eos/pool-sdk_cn.md>
[doc:sdk.foundation]: <../../api/node/foundation_cn.md>
[doc:testing]: <../../testing_cn.md>
<!-- doc-links:end -->
