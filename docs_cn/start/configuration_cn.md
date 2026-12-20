# CLI 配置与本地文件

[English][doc:start.cli.configuration:en] | [IsOS 首次使用][doc:isos.first-use] > CLI 配置与本地文件

启动模式决定 IsOS 从哪里读取可执行文件和默认配置。选定的主目录保存部署状态及本地数据。本页介绍已安装发行版和源码目录的路径，并说明如何查看或覆盖这些路径。

<a id="安装与配置详情"></a>

## 启动模式

安装已发布的发行包请参阅[发行版安装指南][doc:isos.production]。下方源码目录路径适用于从源码构建后的开发环境。

```sh
# install_dev.sh 选择当前工作区的程序：
#   IsOS 管理器：target/debug/isos
#   EOS 工作进程：target/debug/aether-*
#   EI 运行时：ei/bin
#   UI 资源：ui/dist/local
# 配置：data/isos/config；ISOS_CONFIG / ISOSUI_CONFIG 可显式覆盖。
# 图和布局：data/graph-pool/；使用 ISOS_HOME 选择独立主目录。
# 数据：从任意工作目录使用工作区 data/；ISOS_HOME 可显式覆盖。
```

修改组件后先重建再重启管理器。重复构建使用 Cargo 增量和 `uv sync`；UI 源码、锁文件、构建脚本、源码提交、工具版本及 API 地址匹配时复用 Web/TUI 输出。UI 输入变化仅重建本地 Web/TUI。`install.sh` 也复用匹配的 npm 依赖和 UI 输出，但仍构建 Rust、EI。其 `--no-build` 暂存已有产品输出，使用前先针对预期源码构建并检查。从源码安装时，使用系统 `protoc` 编译器生成已审阅的 OpenAPI。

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

**从源码安装产品。** 使用相同前提条件，从 `PATH` 或 `${CARGO_HOME:-$HOME/.cargo}/bin/cargo` 查找 Cargo：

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
| 外部 EOS gRPC | `127.0.0.1:17002` | EOS 的 `grpc_port` 和所选 EI 配置的 gateway `grpc_port` |

TUI 连接 IsOS。受管理的 EI 和 EOS 使用本地 Unix 套接字。软件演示只需要 IsOS 的 TCP 监听器。模型工作流可连接独立模型服务，端点值由该工作流配置。实时 UI 开发需要单独的热重载端口，例如 `ISOSUI_PORT=17003 isos serve --ui-live`。

如需启动第二个管理器，使用独立的 IsOS 主目录，将下列配置写入被忽略的文件（例如 `config/custom/isos.toml`）。在源码目录通过 `ISOS_CONFIG="$PWD/config/custom/isos.toml"` 选择该文件。随附工作台使用同一个 API 端口。若需分开监听，可用 `[server].ui_port` 或 `ISOSUI_PORT` 指定另一个端口。IsOS 监听端口须在 `1024..65535` 范围内。

```toml
[server]
http_port = 17100
```

### 启动选择与通用设置

**选择运行环境。** `install_dev.sh` 成功构建所有组件后，在被忽略的 `data/isos/` 下记录源码构建就绪状态。未设置模式时，源码启动器用它选择开发构建。若没有就绪的构建或显式模式，源码启动器使用产品模式。源码启动与安装脚本读取可选的仓库根目录 `.env`，不执行 shell 展开。显式进程变量（包括空值）优先。

```sh
# 准备源码开发构建后，可选的本地 .env 设置：
ISOS_MODE=dev
# 单次命令的显式变量优先于 .env：
ISOS_MODE=product ./isos web
```

安装启动器继承进程环境，不发现工作目录中的 `.env`。显式 `ISOS_MODE` 优先于所选 IsOS TOML 中的 `[launch] mode`。从源码运行时，可用 `ISOS_CONFIG` 选择此文件。`isos init --mode` 仅更新该字段，保留其他设置与注释，不使用独立启动文件。

**选择安装位置。** 参照[管理器默认配置][doc:design.isos.runtime.config-layout]，仅在 `data/isos/config/isos.toml` 中写入所需的 `[install]` 覆盖项。安装器暂存产品并保留源码检出的启动模式。安装路径依次采用 `--prefix`、`ISOS_INSTALL_ROOT` 和 `install.prefix`。更新产品时可通过 `ISOS_RELEASE_REPOSITORY` 和 `ISOS_RELEASE_CHANNEL` 覆盖对应设置。

**选择客户端。** 参照[客户端默认配置][doc:design.isos.ui.webui.defaults]，在当前配置目录写入所需的 `[ui]` 和 `[connection]` 覆盖项。安装版客户端回退到 `share/isos/config/ui.toml`。用绝对路径 `ISOSUI_CONFIG` 为客户端选择文件。若未设置，客户端可从 `ISOS_CONFIG` 选中的共享文件读取 `[ui]` 和 `[connection]`。Web 客户端从 `/isosui-runtime.json` 读取 API 地址，包括变更后的 `ISOS_HTTP_PORT`。

<a id="configuration"></a><a id="doc-isos-cli-settings"></a>

## 配置 IsOS

**五份运行时文件。** 运行时从 `config/` 读取四个 TOML 文件和一个 Markdown 提示词文件。安装版在 `share/isos/config/` 保留相同名称。操作默认值为代码提供的注释参考，仅取消有意覆盖的注释；提示与资源声明仍是生效数据。

| 文件 | 所有者与用途 |
| --- | --- |
| [isos.toml][doc:design.isos.runtime.config-layout] | 管理器、安装／更新与启动选择 |
| [ui.toml][doc:design.isos.ui.webui.defaults] | Web/TUI 偏好与连接设置 |
| [ei.toml][doc:sdk.ei.library.settings] | EI 操作设置、模型绑定与模式 |
| [prompt.md][doc:design.ei.cognition.context] | Environment 指令、消息顺序、模型模板与预算。修改后重新 Apply 并启动。 |
| [eos.toml][doc:sdk.eos.library.resource-map] | EI/SDK 客户端使用的 EOS 契约／资源根；执行器设置仍归已验证图／软件包 |

构建清单保留在所属包，版本元数据位于 `contract/version-support.toml`。

**开发覆盖。** 除非机器需要不同值，否则保留默认设置。持久设置放入本地 TOML；源码开发的变量覆盖可使用被忽略的 `.env`。[`.env.example`](../../.env.example)展示模式、端口和语言示例。不要在 `.env` 中重复全部 TOML 值。优先级是显式进程环境 → 源码 `.env` → 已取消注释的 TOML 覆盖 → 内置默认值。

**私有覆盖。** 私有设置放入被忽略的 `config/custom/` 或检出目录外，并以 `ISOS_CONFIG` 选择绝对路径文件。缺失字段使用内置默认值。`ISOS_INSTALL_CONFIG` 与 `ISOSUI_CONFIG` 优先于各自消费者的共享选择器；字段环境变量优先，安装器 `--prefix` 拥有最高前缀优先级。选择器要求存在的绝对路径文件；畸形来源和未知节被拒绝。每个消费者验证共享文件中自己拥有的节。

退役的本地启动／安装／UI 文件已先归档再移除。`ISOS_INSTALL_CONFIG` 与 `ISOSUI_CONFIG` 仍可显式选择标准五份文件外的私有文件。不要把凭据、私有端点或机器路径写入受版本管理的可移植文件。源码包包含注释参考和作者定义的提示／资源数据，排除被忽略的私有覆盖。保存的图和 Workbench 布局 JSON 在工作区唯一的 `data/graph-pool/` 目录内一同由 Git 跟踪。将节点私有值保留在[私有设置配置契约][doc:sdk.node.private-settings]所述的忽略本地命名文件中。EOS 设置仍归节点／软件包配置。[EI 首次使用][doc:ei.first-use]拥有 EI 覆盖与凭据说明。

**保存持久设置。** 大多数设置无需条目。在参考文件中取消对应表与键的注释，或选择仅包含差异的私有文件。例如：

```toml
# 仅此有意覆盖生效，其余设置全部使用内置值。
[logging]
replace = false # Keep one folder per manager launch.
```

移除覆盖即可恢复默认值。完整日志配置、边界与保留策略见[日志设计][doc:design.isos.logger]。

**分开归属方配置。** 在当前配置目录内，EI 设置位于 `ei.toml`，部署绑定位于 `deployments/`。可编辑图及 Workbench 布局位于选定的图池中。原先位于 `deployments/<name>.nodes.json` 的图文件会保留在原处。若要使用这些文件，先按当前格式准备图，保存到图库，再按其精确修订执行 Apply。EOS 设置来自图节点，Apply 渲染已验证投影，`eos.toml` 声明资源而不覆盖节点或 Dispatcher 策略。Apply 验证 EI 程序／设置字节，并仅提供隔离投影。

**选择本地覆盖。** 使用绝对路径。IsOS 从选定的配置目录读取管理器和界面配置，缺少文件时使用包内默认值。在开发模式下，`./isos` 以启动器所在源码目录中的 `crates/isos-server` 为基准解析管理器 `[paths]` 中的相对路径。

```sh
# 运行前替换这些路径；同一管理器全程使用相同环境。
export ISOS_CONFIG=/absolute/path/to/isos.toml
export ISOSUI_CONFIG=/absolute/path/to/ui.toml
# 可选：两个 EI 程序共用的解释器。
# export EI_PYTHON=/absolute/path/to/python
```

**选择存储。** 使用同一个主目录存放配置、状态和诊断数据。工作区配置目录为 `data/isos/config/`。安装版用户配置目录默认为 `${XDG_DATA_HOME:-~/.local/share}/island/isos/config/`。图池是随主目录选择的独立目录。

```sh
export ISOS_HOME=/absolute/path/to/isolated-isos-home # 便携式主目录
# config/；data/<owner>/；data/isos/run/
# 图和布局：data/graph-pool/
# IsOS 记录／日志：data/isos/state/、data/isos/log/
# EOS 日志／socket：data/eos/state/journal/、data/eos/run/
# EI 状态：data/ei/state/

# 未设置 ISOS_HOME 时，用户模式使用：
# ${XDG_DATA_HOME:-~/.local/share}/island/isos/config
# ${XDG_DATA_HOME:-~/.local/share}/island/<owner>
# 图和布局：${XDG_DATA_HOME:-~/.local/share}/island/graph-pool/
# ${XDG_RUNTIME_DIR:-/run/user/<uid>}/island/isos
# 系统模式：ISLAND_MODE=system 选择 /etc/island/isos、
# /var/lib/island/<owner> 和 /run/island/<owner>。
# 图和布局：/var/lib/island/graph-pool/
```

初始化会将旧 `<config-root>/graph-pool/` 目录中的已识别图文件和 Workbench 布局文件迁移到选定图池。图和布局的字节保持不变，因此修订值也不变。同名文件发生冲突时，初始化会被拒绝；无关文件保留原处。

Apply 报 `generated_invalid_default` 时，将 EI 出厂设置路径改为源码目录下的 `config`，重建 IsOS 并重启管理器。

配置错误会指出文件、行号或字段。启动前修正 TOML 或覆盖它的环境变量。如果 `ISOS_CONFIG` 指向不存在的文件，创建该文件或取消该变量。

**排查设置失败。** 在另一终端启动 `isos serve`，然后运行：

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

**隔离软件包版本。** profile 为每包选择一个版本，新 profile 具有独立的软件包存储；目录和卸载见 [profile 操作][doc:packages.profiles]。

```sh
isos --version # 也可使用 -v 或 -V；显示产品版本。
isos profile create demo --graph /absolute/demo.nodes.json
isos --profile demo pkg install --graph /absolute/demo.nodes.json
# 验证、Apply 与 Run 均保留 --profile demo。
```

## 推理示例

对于已配置相机的图，添加[EOS 视觉服务节点][doc:node.eos-inference.vision]，绑定到兼容的相机输出或[池资源][doc:sdk.eos.pools]。参照[提供方配置][doc:design.eos.providers]创建本地文件，并在启动管理器前设置 `EOS_PROVIDERS_CONFIG`。将端点与凭据保存在本地设置中。检查并 Apply 保存图，再 Run 并检查相机和提供方的健康状态。更改提供方配置后重新 Apply。

如需视觉语言补全，请配置外部模型服务并选择 [EI 模型节点][doc:nodes.ei.cognition.model]。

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

仅在需要时创建目录。名为 `cache` 的目录必须可重新生成；保存的图、归属方记忆和用户文件不能放在其中。源码开发中的测试运行按[证据保留流程][doc:contributing.evidence-retention]处理。

<!-- doc-links:start -->
[doc:contributing.evidence-retention]: <../contributing_cn.md#doc-contributing-evidence-retention>
[doc:design.ei.cognition.context]: <../specs/core/ei/context_cn.md>
[doc:design.eos.providers]: <../specs/core/eos/providers_cn.md>
[doc:design.isos.logger]: <../specs/core/isos/logs_cn.md>
[doc:design.isos.runtime.config-layout]: <../specs/core/isos/deployment_cn.md#doc-design-isos-runtime-config-layout>
[doc:design.isos.ui.webui.defaults]: <../specs/core/isos/workbench_cn.md#doc-design-isos-ui-defaults>
[doc:ei.first-use]: <ei_cn.md>
[doc:isos.first-use]: <../start_cn.md>
[doc:isos.production]: <../start_cn.md#doc-isos-production>
[doc:node.eos-inference.vision]: <../specs/node/eos/inference/vision_cn.md>
[doc:nodes.ei.cognition.model]: <../specs/node/ei/cognition/model_cn.md>
[doc:packages.profiles]: <packages_cn.md#doc-packages-profiles>
[doc:release]: <../release_cn.md>
[doc:sdk.ei.library.settings]: <../specs/core/ei/library_cn.md#doc-sdk-ei-library-settings>
[doc:sdk.eos.library.resource-map]: <../specs/core/eos/library_cn.md#doc-sdk-eos-library-resource-map>
[doc:sdk.eos.pools]: <../specs/core/eos/pool-sdk_cn.md>
[doc:sdk.node.private-settings]: <../api/node/declaration_cn.md#doc-sdk-node-private-settings>
[doc:start.cli.configuration:en]: <../../docs/start/configuration.md>
<!-- doc-links:end -->
