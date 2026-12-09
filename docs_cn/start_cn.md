# IsOS 首次使用

[English][doc:isos.first-use:en]

先准备并运行首次部署，再选择所用客户端的指南：[GUI][doc:start.gui]、[CLI][doc:isos.commands]或 [TUI][doc:start.tui]。三个客户端使用相同的部署管理器。

随附的 `demo` 图只需要已安装的 IsOS 程序。安装 MuJoCo 运行时及其 IsOS 软件包后，可打开使用仿真硬件的 `demo-mujoco` 示例。

<a id="first-use"></a><a id="doc-isos-first-deployment"></a>

## 运行软件演示

安装 IsOS 后，在工作台中打开 `demo`。依次执行 Check、Apply，启动部署，查看状态，再停止。在源码目录中，将以下命令中的 `isos` 换成 `./isos`。

```sh
isos graph check demo && isos graph apply demo
isos deployment start
isos status
isos deployment stop
```

用 `run_id` 中的[部署 ID][doc:design.isos.runtime.deployment-id]标识运行，用图修订标识保存的准确图。如果绑定文件缺失，启动会查找与记录修订唯一匹配的文件。旧绑定可以使用唯一已知的 Apply 修订。若无唯一匹配项，请在工作台选择一张图。

## 运行 MuJoCo 演示

按[仿真器设置][doc:isos.first-use.vision-model-robot-graph]准备软件包和模型端点。使用发布版或源码安装软件包后，打开 `demo-mujoco`。保存配置后执行 Check、Apply 和 Run。在工作台中提交目标，通过模型监视器和 Dispatcher 回执检查结果，最后停止部署。等待与完成行为见[机器人上下文与会话][doc:nodes.ei.cognition.context]。

<a id="installation"></a><a id="doc-isos-installation"></a>

## 安装和升级 IsOS

<a id="doc-isos-production"></a>

### 生产模式：已发布产品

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

**`isos update`：** 列出可用版本，不修改文件。

**`isos upgrade [version]`：** 从配置的 GitHub 仓库下载平台包与校验值，经验证后用同一安装脚本暂存。

明确重启现有服务和部署后，才会使用新程序。

<a id="doc-isos-development"></a>

### 开发模式：从源码运行

准备完整源码目录及 Rust Cargo、系统 `python3.12`、uv、Node 22 和 npm 10：

```sh
./install_dev.sh
./isos --version
```

`install_dev.sh` 构建 Rust、同步 EI 依赖、构建 UI 并选择本地开发模式。它写入被忽略的启动／构建输出。已安装包直接使用磁盘上已验证的文件；此脚本不重新构建外部源码包。它不创建系统安装。

<a id="doc-isos-cli"></a><a id="clients"></a><a id="model-controlled-robot-example"></a><a id="doc-isos-first-use-vision-model-robot-graph"></a><a id="doc-isos-first-use-debug-graph-nodes"></a><a id="可变数据目录"></a><a id="configuration"></a>

## 可选设置

IsOS 使用随附默认值即可启动。[IsOS 设置](../config/isos.toml)、[EI 设置](../config/ei.toml)、[EOS 资源](../config/eos.toml)和 [UI 设置](../config/ui.toml)中的注释说明了可覆盖的值以及相对路径的基准。将所需 TOML 复制到本地文件，然后使用其中注明的选择器。源码开发可通过被忽略的可选 `.env` 指定配置文件并覆盖支持的设置。已导出的环境变量优先于 `.env`，所选 TOML 中的值覆盖随附默认值。API 与随附 Web 工作台共用 `127.0.0.1:17000`。参见[默认端口与覆盖][doc:isos.cli.default-ports]和[环境变量示例](../.env.example)。

## 深入使用 IsOS

按任务查找命令、设置、客户端和恢复步骤，见[命令行指南][doc:isos.commands]。模拟器配置见[视觉模型机器人图][doc:isos.first-use.vision-model-robot-graph]；观察端口见[图节点调试][doc:isos.first-use.debug-graph-nodes]。

在首页使用 **发现软件包** 安装其他签名发行版并选择其精确配置。按[软件包操作指南][doc:packages]将 UUID 发行版绑定到图。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project]

**深入阅读：**

- [IsOS 命令行指南][doc:isos.commands]
- [GUI 使用指南][doc:start.gui]
- [TUI 使用指南][doc:start.tui]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：docs_cn</summary>

浏览本目录的文档及下级目录。

- [仓库](../README_cn.md)
- 同级文档：
  - [文档地图](README_cn.md)
  - [API 阅读入口](api_cn.md)
  - [系统架构](architecture_cn.md)
  - [仓库变更记录](changelog_cn.md)
  - [共享契约与源码资源](contract_cn.md)
  - [贡献指南](contributing_cn.md)
  - [代码与文档规范](conventions.v2.0.2_cn.md)
  - [IsOS 统一发布](release_cn.md)
  - [运行时实现规格](specs_cn.md)
  - [测试与基准结果](testing_cn.md)
- 下级目录：
  - [api/](api/)
  - [specs/](specs/)
  - [start/](start/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.isos.runtime.deployment-id]: <specs/core/isos/deployment_cn.md#doc-design-isos-runtime-deployment-id>
[doc:isos.cli.default-ports]: <start/cli/configuration_cn.md#doc-isos-cli-default-ports>
[doc:isos.commands]: <start/cli_cn.md>
[doc:isos.first-use.debug-graph-nodes]: <start/cli/debug_cn.md#doc-isos-first-use-debug-graph-nodes>
[doc:isos.first-use.vision-model-robot-graph]: <start/cli/mujoco_cn.md#doc-isos-first-use-vision-model-robot-graph>
[doc:isos.first-use:en]: <../docs/start.md>
[doc:nodes.ei.cognition.context]: <specs/node/ei/cognition/context_cn.md>
[doc:packages]: <start/cli/packages_cn.md>
[doc:project]: <../README_cn.md>
[doc:sdk.package]: <api/package_cn.md>
[doc:start.gui]: <start/gui_cn.md>
[doc:start.tui]: <start/tui_cn.md>
<!-- doc-links:end -->
