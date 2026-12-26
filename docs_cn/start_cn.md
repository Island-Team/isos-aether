# IsOS 首次使用

[English][doc:isos.first-use:en] | [IsOS][doc:project] > IsOS 首次使用

随附的纯软件演示涵盖[部署生命周期][doc:project.deployment-lifecycle]的两个阶段。先通过构建、应用和启动完成初始化，再在运行阶段查看演示并确认 Stop。

<a id="首次使用流程"></a>

演示使用随附程序与默认设置，无需外部软件包、仿真器或模型服务。GUI、CLI 和 TUI 操作同一管理器。

**构建。** 日常使用请[安装已验证的发行包][doc:isos.production]，开发时可[从源码构建][doc:isos.development]。

**应用和启动。** [应用随附的图][doc:isos.first-deployment]，再启动已应用的修订。

**运行。** 按同一操作指南查看运行状态并确认 Stop。

其他节点图的用途和限制见[图池使用说明][doc:start.graph-pool]。

**GUI。** 在[浏览器工作台][doc:start.gui]编辑和运行图，或检查部署状态。

**CLI。** 通过[命令行][doc:isos.commands]控制部署并查看状态和日志。

**TUI。** 在[交互式终端][doc:start.tui]监视部署并操作运行控件。

<a id="installation"></a><a id="doc-isos-installation"></a>

## 安装和升级 IsOS

日常使用请安装经过验证的发行包，开发时可从完整源码目录构建。

<a id="doc-isos-production"></a><a id="生产模式已发布产品"></a>

### 安装发行版

从配置的发布仓库下载匹配 Ubuntu 版本、主机架构和所选 CPython 3.10 至 3.14 版本的归档及相邻 `.sha256`。默认使用 [IsOS GitHub Releases](https://github.com/Island-Team/isos-aether/releases)。在下载目录验证归档，再解包其中的安装器及配套脚本。归档安装需要匹配的 CPython 解释器和 `sha256sum`。Mission 与软件包 Check 沙盒还要求支持 `--disable-userns` 且无 setuid 位的 `/usr/bin/bwrap`。

```sh
# 将文件名替换为实际下载的归档。
ARCHIVE="$PWD/REPLACE_WITH_DOWNLOADED_ARCHIVE.tar.gz"
INSTALLER_DIR=$(mktemp -d)
sha256sum -c "${ARCHIVE##*/}.sha256" &&
  tar -xzf "$ARCHIVE" -C "$INSTALLER_DIR" share/isos/install.sh share/isos/scripts &&
  bash "$INSTALLER_DIR/share/isos/install.sh" --bundle "$ARCHIVE" --prefix "$HOME/.local/isos"
export PATH="$HOME/.local/isos/bin:$PATH"
isos --version
```

安装脚本检查内部清单、主机架构、Ubuntu 配置和 Python 次版本后才切换 `current`。可使用 `--python-path /绝对路径/python` 指定其他已安装的解释器。IsOS 将系统配置和解释器路径保存至 `current/SYSTEM-PLATFORM.json`，并通过 `isos doctor` 显示。损坏或不兼容的归档不改变现有安装。发行包文件名包含 `linux-ARCH-ubuntu-VERSION-python-MINOR`；历史格式 `linux-ARCH` 表示 Ubuntu 24.04 与 Python 3.12。接入硬件前，先完成下文的首次部署配置。

发行包也包含[软件包编写 SDK][doc:sdk.package]。使用本地 Rust 工具链，作者可利用随产品交付的 Cargo 依赖离线生成脚手架并构建软件包。

**`isos update`。** 列出可用版本，不修改文件。

**`isos upgrade [version]`。** 从配置的 GitHub 仓库下载匹配的系统和 Python 发行包与校验值，经验证后用同一安装脚本暂存。

切换到采用图格式 0.2.2 的版本前，使用原 IsOS manager 确认所有活动部署均已 Stop。若新 manager 启动时发现旧格式的活动运行记录，请用原 manager 完成 Stop。

明确重启现有服务和部署后，才会使用新程序。

<a id="doc-isos-development"></a><a id="开发模式从源码运行"></a>

### 从源码构建

准备完整源码目录及 Rust Cargo、CPython 3.10 至 3.14、`protoc`、uv、Node 22 系列的 22.15 或更高版本，以及 npm 10。系统构建配置支持 x86_64 和 aarch64 架构上的 Ubuntu 22.04 至 26.10。macOS 预留为占位配置。Mission 与软件包 Check 沙盒要求由 root 管理、无 setuid 位且支持 `--disable-userns` 的 `/usr/bin/bwrap`；Ubuntu 22.04 原有的 bubblewrap 软件包需要升级。 沙盒不可用时开发构建发出警告并继续，在系统配置中记录沙盒状态。Mission 和软件包 Check 仍在运行时强制执行沙盒要求。 开发模式的 `isos doctor` 报告 Mission 沙盒探测失败后继续执行系统诊断。源码开发将配置保存至 `data/isos/system-platform.json`。 后续开发构建复用该解释器，除非通过 `--python-path`、`EI_PYTHON` 或 `EI_PYTHON_VERSION` 显式选择其他解释器。在目标 Ubuntu 环境执行 `./install.sh --python-path /绝对路径/python --bundle-output /绝对路径/归档.tar.gz` 可构建发行包。发行工作流在 Ubuntu 22.04、24.04 和 26.04 的两种架构上验证五个 Python 次版本。

```sh
./install_dev.sh
./isos --version
```

默认情况下，`install_dev.sh` 构建 Rust 工作区及 Web 和 TUI 客户端，准备 EI 的 Python 环境，并从所选配置目录中已登记的源码目录重新构建已安装的 `@source` 包。随后按下文步骤 Apply 并启动部署。

| 选项 | 作用 |
| --- | --- |
| `--ui` | 构建 Web 和 TUI 客户端。 |
| `--rust` | 编译 Rust 工作区及嵌入的客户端契约。 |
| `--python` | 准备 EI 环境并构建其原生库。 |
| `--python-path PATH` | 用绝对路径选择已有的 [EI 开发解释器][doc:ei.first-use]。仅重建 EI 时与 `--python` 一起使用，不能与 `--build-only` 组合。 |
| `--packages` | 使用已有的本地 IsOS 构建重新构建已安装的 `@source` 包。 |
| `--build-only` | 使用已准备好的 npm 和 uv 依赖构建。可与组件选项组合，重新构建所选组件。 |

组合组件选项可选择多个组件。所有组件均构建成功后，脚本才将源码目录标记为可用于本地开发。运行 `./install_dev.sh --help` 查看选项。

**修改源码后。** 开发模式下，`./isos build` 只检查图的软件包并构建节点库。运行 `./isos build --all` 可先准备 EI，并通过缓存更新 Rust 工作区、本地 Web 和 TUI。输入及构建产物均未改变时会复用已有构建。重新加载浏览器标签页即可查看 Web 更改。如果管理器二进制文件有更新，请在确认停止部署后重启管理器。此命令不会重建已登记的 `@source` 软件包。

使用 `ISOS_PROFILE=NAME ./install_dev.sh --packages` 重新构建指定配置档案中的源码包。使用前请显式登记源码目录，并在替换包文件前完成 Stop。重新构建后，运行 `isos build`，再应用已保存的图。 [源码包安装][doc:packages]

<a id="first-use"></a><a id="doc-isos-first-deployment"></a><a id="运行软件演示"></a>

## Apply 并启动软件演示

安装提供程序和随附的 `demo` 图。`isos build` 登记节点配置。Apply 检查并准备图，再由 Launch 启动该修订。在源码目录中，将命令中的 `isos` 换成 `./isos`。

```sh
# 构建节点库，应用并启动图。
isos build &&
  isos apply demo &&
  isos launch

# 查看运行状态并停止部署。
isos status
isos deployment stop
```

在工作台中打开 `demo` 并选择 Launch。工作台会先通过 Apply 保存并验证当前草稿，然后启动部署。CLI 和工作台共用管理器操作。启动确认就绪后，在 Monitor 中查看运行状态，使用 Stop 结束部署。

用 `run_id` 中的[部署 ID][doc:design.isos.runtime.deployment-id]标识运行，用图修订标识保存的准确图。如果绑定文件缺失，启动会查找与记录修订唯一匹配的文件。若无唯一匹配项，请在工作台选择一张图。

<a id="doc-isos-cli"></a><a id="clients"></a><a id="model-controlled-robot-example"></a><a id="doc-isos-first-use-vision-model-robot-graph"></a><a id="doc-isos-first-use-debug-graph-nodes"></a><a id="可变数据目录"></a><a id="configuration"></a>

## 可选设置

IsOS 使用随附默认值启动。各文件的用途与覆盖选择器见[配置指南][doc:start.cli.configuration]。在源码检出中，已导出的设置优先于可选且被忽略的 `.env`，其次为所选 TOML 和随附默认值。API 与随附 Workbench 共用 `127.0.0.1:17000`。支持的变量见[环境变量示例](../.env.example)。

<a id="深入使用-isos"></a>

## 客户端与软件包

按任务查找命令、设置、客户端和恢复步骤，见[命令行指南][doc:isos.commands]。观察端口见[图节点调试][doc:isos.first-use.debug-graph-nodes]。

在**部署**面板使用 **发现软件包** 安装其他签名发行版并选择其精确配置。按[软件包操作指南][doc:packages]将 UUID 发行版绑定到图。

<a id="doc-start-gui"></a><a id="gui-使用指南"></a>

## 图形界面

Workbench 是用于准备、运行和观察 IsOS 部署的浏览器客户端。安装 IsOS 后，随附的演示可使用默认设置运行。

1. 启动管理器并等待就绪，然后打开 `/en/isos` 或 `/cn/isos`，按 **Tab** 并选择**部署**检查配置及归属方就绪状态。单击窗口外部返回节点图。
2. 按 **Tab** 打开控制层，在侧栏打开图库文件，通过节点库添加节点。选中节点后，先查看信息，再在下方编辑设置，修改在 Apply 前保持为草稿。使用主平面、记忆平面和池平面组织较大的图。[画布平面][doc:design.isos.ui.webui]说明过孔如何显示跨平面连线。精确包与服务设置见[软件包配置][doc:packages.configure-and-compose]。
3. 选择 Launch。若 Apply 报错，修复标记的字段后再次选择 Launch。
4. 打开 [Monitor](#监控运行) 检查运行结果，然后 Stop。

<a id="doc-start-gui-monitor"></a>

### 监控运行

Run 后打开 Monitor，查看当前部署的日志。如果图提供相机或模型输出，可在 Monitor 中选择已配置的相机或查看模型输出。结束时使用部署的 Stop 控件。面板和虚拟相机操作见[工作台指南][doc:design.isos.ui.webui]。

图包含 EI 记忆节点时，可从**窗口**列表打开**使命**，在运行中或 Stop 后查看已保存的计划、动作及结果。

在 `demo-mujoco` 中，Monitor 自动将[两个文本节点][doc:node.isos-ui.text]组合为对话面板。按 Enter 将消息发送至 Environment，按 Shift+Enter 换行。模型回复经文本桥送达。只连接一个方向时，面板只显示对应功能。

<a id="doc-start-cli"></a><a id="isos-命令行指南"></a>

## 命令行

通过命令行准备已保存的图、管理部署，并在终端查看状态和日志。

**运行图。** 先应用图，再启动及停止部署。 [运行已保存的图](#运行已保存的图)

**命令。** 查找管理器、图和软件包的命令选项。 [命令参考][doc:isos.cli]

**配置。** 选择主目录、启动模式和覆盖项。 [配置与本地状态][doc:isos.cli.settings]

**软件包。** 安装、绑定并配置精确发行版。 软件包操作

**调试。** 检查运行中的端口和归属方已准入的操作。 [调试图节点][doc:isos.first-use.debug-graph-nodes]

<a id="cli-guided"></a>

受管状态与日志通过 `run_id` 提供[部署标识][doc:design.isos.runtime.deployment-id]。

<a id="引导式命令"></a>

### 运行已保存的图

运行 `isos` 启动 IsOS 管理器并打开配置的客户端（默认 Web）。首次启动时，EI 和 EOS 保持停止状态。使用 `isos status` 查看所选部署，也可以查看尚未初始化的主目录。

```bash
# 查找命令。
isos --help
isos graph --help
isos deployment --help

# 在选定主目录准备已保存的图。
isos graph new first-run
isos apply first-run

# 启动已应用的修订，等待就绪后返回命令行。
isos launch
isos status
isos logs --current
isos deployment stop
```

图名在选定主目录的图池内解析。创建时遇到同名图，显示现有路径并拒绝覆盖。

Check 成功后，按主目录、部署和图记录已保存文件的完整摘要。本地 HTTP API 运行时，`isos apply` 将通过 Check 的图名与修订提交到工作台 Apply 使用的同一本地 API。本地 HTTP API 未运行时，CLI 在本地调用同一 Apply 操作。缺少检查记录、文件已修改或依赖被拒绝都会阻止 Apply。

`isos launch` 按需启动管理器，提交与工作台相同且受修订约束的 Run 请求，并报告运行 ID 和归属方就绪状态。使用 `isos status` 查看活动运行。

需要浏览器监控时，先运行 `isos`，再运行 `isos launch`。仅从终端启动部署时，管理器只提供 API。要切换到 Web 模式，先停止部署和管理器，再运行 `isos`。

**输出格式。** 图命令标明部署、图池文件和已保存的修订。部署启动命令报告运行 ID 及已确认 Run 的所有者。使用 `isos status --json` 获取结构化状态，使用 `isos logs --current --format jsonl` 按行读取日志记录。部署停止命令返回包含终态的 JSON 回执；未确认的 Stop 以非零状态退出。

<a id="cli-clients"></a>

### Web 与终端客户端

通过 [GUI](#doc-start-gui) 使用 Workbench，或通过 [TUI](#doc-start-tui) 使用终端客户端。CLI 可直接操作部署并检查诊断。

**操作追踪。** 将诊断记录中的操作关联 ID 复制到当前日志 API 或 Web 的关联筛选。[Foundation 身份][doc:sdk.foundation] 包含索引祖先关系，选择规范父身份会包含后代记录。保留所选 Run 与来源筛选；匹配追踪永远不能替代实际 EOS 命令回执。

**日志与恢复。** 打开当前运行日志或使用 `isos logs --current`，从首次就绪或失败事件开始。重试前对照同一运行的状态和回执。命令超时表示结果不确定；Stop 点击需等待 IsOS 返回结果。使用 `isos doctor` 排查本地准备失败。[日志选择][doc:interfaces.server.isos.logcursors]及 [Stop 结果][doc:interfaces.server.isos.dependent-stop-contract]定义精确规则。

<a id="doc-start-tui"></a><a id="tui-使用指南"></a>

## 终端界面

**状态。** TUI 尚未完成，目前支持基本监控和运行控制。交互式图和软件包配置请使用工作台。

终端客户端显示部署及归属方状态。执行 `isos tui` 打开客户端。构建后的客户端也接受 `--origin` 和 `--locale en|cn`。通过 [CLI](#doc-start-cli) 检查并 Apply 图。

<a id="doc-start-tui-controls"></a>

### 运行与监控按键

**导航。** 按 `1`–`5` 切换 Home、EOS、EI、日志和只读文本监控，按 `f` 刷新。

**Run 和 Stop。** 连续按两次 `r` 运行，按两次 `s` 停止。按 `x` 取消确认。

**退出。** 按 `q` 退出客户端，管理器继续运行。

## 组件设置

- [EI 首次使用][doc:ei.first-use]
- [EOS 首次使用][doc:eos.first-use]

<!-- doc-links:start -->
[doc:design.isos.runtime.deployment-id]: <specs/core/isos/deployment_cn.md#doc-design-isos-runtime-deployment-id>
[doc:design.isos.ui.webui]: <specs/core/isos/workbench_cn.md>
[doc:ei.first-use]: <start/ei_cn.md>
[doc:eos.first-use]: <start/eos_cn.md>
[doc:interfaces.server.isos.dependent-stop-contract]: <api/server/isos_cn.md#doc-interfaces-server-isos-dependent-stop-contract>
[doc:interfaces.server.isos.logcursors]: <api/server/isos_cn.md#doc-interfaces-server-isos-logcursors>
[doc:isos.cli]: <start/commands_cn.md#doc-isos-cli>
[doc:isos.cli.settings]: <start/configuration_cn.md#doc-isos-cli-settings>
[doc:isos.commands]: <#命令行>
[doc:isos.development]: <#从源码构建>
[doc:isos.first-deployment]: <#apply-并启动软件演示>
[doc:isos.first-use.debug-graph-nodes]: <start/debug_cn.md#doc-isos-first-use-debug-graph-nodes>
[doc:isos.first-use:en]: <../docs/start.md>
[doc:isos.production]: <#安装发行版>
[doc:node.isos-ui.text]: <specs/node/isos/ui/text_cn.md>
[doc:packages]: <start/packages_cn.md>
[doc:packages.configure-and-compose]: <start/packages_cn.md#doc-packages-configure-and-compose>
[doc:project]: <../README_cn.md>
[doc:project.deployment-lifecycle]: <../README_cn.md#doc-project-deployment-lifecycle>
[doc:sdk.foundation]: <api/node/foundation_cn.md>
[doc:sdk.package]: <api_cn.md#doc-api-packages>
[doc:start.cli.configuration]: <start/configuration_cn.md>
[doc:start.graph-pool]: <../data/graph-pool/README_cn.md>
[doc:start.gui]: <#图形界面>
[doc:start.tui]: <#终端界面>
<!-- doc-links:end -->
