# IsOS 首次使用

安装 IsOS 并运行随附的纯软件演示，验证本地部署生命周期。

<a id="首次使用流程"></a>

安装过程准备管理器及随附程序。演示验证其部署生命周期，无需外部软件包、仿真器或模型服务。GUI、CLI 和 TUI 操作同一管理器。

**安装。** [安装已验证的发行包或从源码构建][doc:isos.installation]。

**首次部署。** 对[随附的图执行 Check 和 Apply][doc:isos.first-deployment]，启动运行、查看状态并执行 Stop。

**GUI。** 在[浏览器工作台][doc:start.gui]编辑和运行图，或检查部署状态。

**CLI。** 通过[命令行][doc:isos.commands]控制部署并查看状态和日志。

**TUI。** 在[交互式终端][doc:start.tui]监视部署并操作运行控件。

[English][doc:isos.first-use:en]

<a id="installation"></a><a id="doc-isos-installation"></a>

## 安装和升级 IsOS

日常使用请安装经过验证的发行包，开发时可从完整源码目录构建。

<a id="doc-isos-production"></a><a id="生产模式已发布产品"></a>

### 安装发行版

从配置的发布仓库下载匹配主机架构的归档及相邻 `.sha256`。在下载目录验证归档，再解包其中的安装器及配套脚本。归档安装需要系统 `python3.12` 和 `sha256sum`。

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

安装脚本检查内部清单和主机架构后才切换 `current`；损坏归档不改变现有安装。接入硬件前，先完成下文的首次部署配置。

发行包也包含[软件包编写 SDK][doc:sdk.package]。使用本地 Rust 工具链，作者可利用随产品交付的 Cargo 依赖离线生成脚手架并构建软件包。

**`isos update`。** 列出可用版本，不修改文件。

**`isos upgrade [version]`。** 从配置的 GitHub 仓库下载平台包与校验值，经验证后用同一安装脚本暂存。

明确重启现有服务和部署后，才会使用新程序。

<a id="doc-isos-development"></a><a id="开发模式从源码运行"></a>

### 从源码构建

准备完整源码目录及 Rust Cargo、系统 `python3.12`、uv、Node 22 和 npm 10：

```sh
./install_dev.sh
./isos --version
```

`install_dev.sh` 构建 Rust、同步 EI 依赖、构建 UI 并选择本地开发模式。它写入被忽略的启动／构建输出。已安装包直接使用磁盘上已验证的文件；此脚本不重新构建外部源码包。它不创建系统安装。

<a id="first-use"></a><a id="doc-isos-first-deployment"></a>

## 运行软件演示

在工作台中打开 `demo`。依次执行 Check、Apply，启动部署，查看状态，再停止。在源码目录中，将以下命令中的 `isos` 换成 `./isos`。

```sh
isos graph check demo && isos graph apply demo
isos deployment start
isos status
isos deployment stop
```

用 `run_id` 中的[部署 ID][doc:design.isos.runtime.deployment-id]标识运行，用图修订标识保存的准确图。如果绑定文件缺失，启动会查找与记录修订唯一匹配的文件。旧绑定可以使用唯一已知的 Apply 修订。若无唯一匹配项，请在工作台选择一张图。

## 可选仿真硬件演示

仿真部署的前提条件、软件包安装与运行步骤见[演示指南][doc:isos.first-use.vision-model-robot-graph]。

<a id="doc-isos-cli"></a><a id="clients"></a><a id="model-controlled-robot-example"></a><a id="doc-isos-first-use-vision-model-robot-graph"></a><a id="doc-isos-first-use-debug-graph-nodes"></a><a id="可变数据目录"></a><a id="configuration"></a>

## 可选设置

IsOS 使用随附默认值即可启动。[IsOS 设置](../config/isos.toml)、[EI 设置](../config/ei.toml)、[EOS 资源](../config/eos.toml)和 [UI 设置](../config/ui.toml)中的注释说明了可覆盖的值以及相对路径的基准。将所需 TOML 复制到本地文件，然后使用其中注明的选择器。源码开发可通过被忽略的可选 `.env` 指定配置文件并覆盖支持的设置。已导出的环境变量优先于 `.env`，所选 TOML 中的值覆盖随附默认值。API 与随附 Web 工作台共用 `127.0.0.1:17000`。参见[默认端口与覆盖][doc:isos.cli.default-ports]和[环境变量示例](../.env.example)。

<a id="深入使用-isos"></a>

## 客户端与软件包

按任务查找命令、设置、客户端和恢复步骤，见[命令行指南][doc:isos.commands]。模拟器配置见[视觉模型机器人图][doc:isos.first-use.vision-model-robot-graph]；观察端口见[图节点调试][doc:isos.first-use.debug-graph-nodes]。

在首页使用 **发现软件包** 安装其他签名发行版并选择其精确配置。按[软件包操作指南][doc:packages]将 UUID 发行版绑定到图。

<a id="doc-start-gui"></a><a id="gui-使用指南"></a>

## 图形界面

Workbench 是用于准备、运行和观察 IsOS 部署的浏览器客户端。先按[首次运行][doc:isos.first-use]安装 IsOS 并准备演示所需的输入。

1. 启动管理器并等待就绪，然后打开 `/en/isos` 或 `/cn/isos`，在 Home 检查配置及归属方就绪状态。
2. 在 Graph 打开图库文件、配置节点，执行 Check 并保存。未保存修改仍是草稿。精确包与服务设置见[软件包配置][doc:packages.configure-and-compose]。
3. Apply 已保存的图并 Run。
4. 打开 [Monitor][doc:start.gui.monitor] 检查运行结果，然后 Stop。

<a id="doc-start-cli"></a><a id="isos-命令行指南"></a>

## 命令行

通过命令行准备已保存的图、管理部署，并在终端查看状态和日志。

**运行图。** 先对保存的修订执行 Check 和 Apply，再启动及停止部署。 [运行已保存的图](#cli-guided)

**命令。** 查找管理器、图和软件包的命令选项。 [命令参考][doc:isos.cli]

**配置。** 选择主目录、启动模式和覆盖项。 [配置与本地状态][doc:isos.cli.settings]

**软件包。** 安装、绑定并配置精确发行版。 [软件包操作][doc:packages]

**仿真。** 准备模拟器、机器人资源和模型服务。 [准备 MuJoCo 演示][doc:isos.first-use.vision-model-robot-graph]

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
isos graph check first-run
isos graph apply first-run

# 启动已应用的修订，等待就绪后返回命令行。
isos deployment start
isos status
isos logs --current
isos deployment stop
```

图名在选定主目录的图池内解析。创建时遇到同名图，显示现有路径并拒绝覆盖。检查成功后，按主目录、部署和图记录已保存文件的完整摘要。Apply 通过管理器的修订检查接口提交该摘要。缺少检查记录、文件已修改或依赖被拒绝都会阻止 Apply。启动部署时按需启动管理器，并报告运行 ID 和所有者就绪状态。使用 `isos status` 查看活动运行。需要浏览器监控时，Apply 后先运行 `isos`，再运行 `isos deployment start`。仅从终端启动部署时，管理器只提供 API。要切换到 Web 模式，先停止部署和管理器，再运行 `isos`。

**输出格式。** 图命令标明部署、图池文件和已保存的修订。部署启动命令报告运行 ID 及已确认 Run 的所有者。使用 `isos status --json` 获取结构化状态，使用 `isos logs --current --format jsonl` 按行读取日志记录。部署停止命令返回包含终态的 JSON 回执；未确认的 Stop 以非零状态退出。

<a id="cli-clients"></a>

### Web 与终端客户端

通过 [GUI][doc:start.gui] 使用 Workbench，或通过 [TUI][doc:start.tui] 使用终端客户端。CLI 可直接操作部署并检查诊断。

**操作追踪。** 将诊断记录中的操作关联 ID 复制到当前日志 API 或 Web 的关联筛选。新的 [foundation 身份][doc:sdk.foundation] 包含索引祖先关系，选择规范父身份会包含后代记录，旧身份仍精确匹配。保留所选 Run 与来源筛选；匹配追踪永远不能替代实际 EOS 命令回执。

**日志与恢复。** 打开当前运行日志或使用 `isos logs --current`，从首次就绪或失败事件开始。重试前对照同一运行的状态和回执。命令超时表示结果不确定；Stop 点击需等待 IsOS 返回结果。使用 `isos doctor` 排查本地准备失败。[日志选择][doc:interfaces.server.isos.logcursors]及 [Stop 结果][doc:interfaces.server.isos.dependent-stop-contract]定义精确规则。

<a id="doc-start-tui"></a><a id="tui-使用指南"></a>

## 终端界面

TUI 是用于在终端查看 IsOS 部署及其归属方状态的客户端。先按[首次运行][doc:isos.first-use]准备部署，然后执行 `isos tui` 打开客户端。通过 [CLI][doc:isos.commands] 检查及 Apply 图，再使用[运行与监控按键][doc:start.tui.controls]查看状态或运行和停止部署。

<!-- doc-navigation:start -->
<details>
<summary>目录：docs_cn</summary>

浏览本目录的文档及下级目录。

- [仓库](../README_cn.md)
- 同级文档：
  - [文档地图](README_cn.md)
  - [API](api_cn.md)
  - [系统架构](architecture_cn.md)
  - [仓库变更记录](changelog_cn.md)
  - [贡献指南](contributing_cn.md)
  - [代码与文档规范](conventions.v2.0.3_cn.md)
  - [IsOS 统一发布](release_cn.md)
  - [运行时实现规格](specs_cn.md)
- 下级目录：
  - [api/](api/)
  - [specs/](specs/)
  - [start/](start/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.isos.runtime.deployment-id]: <specs/core/isos/deployment_cn.md#doc-design-isos-runtime-deployment-id>
[doc:interfaces.server.isos.dependent-stop-contract]: <api/server/isos_cn.md#doc-interfaces-server-isos-dependent-stop-contract>
[doc:interfaces.server.isos.logcursors]: <api/server/isos_cn.md#doc-interfaces-server-isos-logcursors>
[doc:isos.cli]: <start/cli/commands_cn.md#doc-isos-cli>
[doc:isos.cli.default-ports]: <start/cli/configuration_cn.md#doc-isos-cli-default-ports>
[doc:isos.cli.settings]: <start/cli/configuration_cn.md#doc-isos-cli-settings>
[doc:isos.commands]: <start_cn.md#doc-start-cli>
[doc:isos.first-deployment]: <start_cn.md#doc-isos-first-deployment>
[doc:isos.first-use]: <start_cn.md>
[doc:isos.first-use.debug-graph-nodes]: <start/cli/debug_cn.md#doc-isos-first-use-debug-graph-nodes>
[doc:isos.first-use.vision-model-robot-graph]: <start/cli/mujoco_cn.md#doc-isos-first-use-vision-model-robot-graph>
[doc:isos.first-use:en]: <../docs/start.md>
[doc:isos.installation]: <start_cn.md#doc-isos-installation>
[doc:packages]: <start/cli/packages_cn.md>
[doc:packages.configure-and-compose]: <start/cli/packages_cn.md#doc-packages-configure-and-compose>
[doc:sdk.foundation]: <api/node/foundation_cn.md>
[doc:sdk.package]: <api_cn.md#doc-api-packages>
[doc:start.gui]: <start_cn.md#doc-start-gui>
[doc:start.gui.monitor]: <start/gui/monitor_cn.md>
[doc:start.tui]: <start_cn.md#doc-start-tui>
[doc:start.tui.controls]: <start/tui/controls_cn.md>
<!-- doc-links:end -->
