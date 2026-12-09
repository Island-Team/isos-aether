# IsOS 命令行指南

[English][doc:isos.commands:en]

**选择任务**

- [运行已保存的图](#cli-guided)
- [命令参考][doc:isos.cli]
- [配置与本地状态][doc:isos.cli.settings]
- [软件包操作][doc:packages]
- [准备 MuJoCo 演示][doc:isos.first-use.vision-model-robot-graph]
- [调试图节点][doc:isos.first-use.debug-graph-nodes]

<a id="cli-guided"></a>

受管状态与日志通过 `run_id` 提供[部署标识][doc:design.isos.runtime.deployment-id]。

## 引导式命令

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

<a id="clients"></a>

## Web 与终端客户端

通过 [GUI][doc:start.gui] 使用 Workbench，或通过 [TUI][doc:start.tui] 使用终端客户端。CLI 可直接操作部署并检查诊断。

**操作追踪：** 将诊断记录中的操作关联 ID 复制到当前日志 API 或 Web 的关联筛选。新的 [foundation 身份][doc:sdk.foundation] 包含索引祖先关系，选择规范父身份会包含后代记录，旧身份仍精确匹配。保留所选 Run 与来源筛选；匹配追踪永远不能替代实际 EOS 命令回执。

**日志与恢复：** 打开当前运行日志或使用 `isos logs --current`，从首次就绪或失败事件开始。重试前对照同一运行的状态和回执。命令超时表示结果不确定；Stop 点击需等待 IsOS 返回结果。使用 `isos doctor` 排查本地准备失败。[日志选择][doc:interfaces.server.isos.logcursors]及 [Stop 结果][doc:interfaces.server.isos.dependent-stop-contract]定义精确规则。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [IsOS 首次使用][doc:isos.first-use]

**深入阅读：**

- [IsOS 软件包管理器][doc:packages]
- [EI 首次使用][doc:ei.first-use]
- [EOS 首次使用][doc:eos.first-use]
- [IsOS 命令参考][doc:start.cli.commands]
- [CLI 配置与本地文件][doc:start.cli.configuration]
- [MuJoCo 视觉模型演示][doc:start.cli.mujoco]
- [通过 CLI 调试节点][doc:start.cli.debug]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：start</summary>

浏览本目录的文档及下级目录。

- [上级目录](../README_cn.md)
- 同级文档：
  - [GUI 使用指南](gui_cn.md)
  - [TUI 使用指南](tui_cn.md)
- 下级目录：
  - [cli/](cli/)
  - [gui/](gui/)
  - [tui/](tui/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.isos.runtime.deployment-id]: <../specs/core/isos/deployment_cn.md#doc-design-isos-runtime-deployment-id>
[doc:ei.first-use]: <cli/ei_cn.md>
[doc:eos.first-use]: <cli/eos_cn.md>
[doc:interfaces.server.isos.dependent-stop-contract]: <../api/server/isos_cn.md#doc-interfaces-server-isos-dependent-stop-contract>
[doc:interfaces.server.isos.logcursors]: <../api/server/isos_cn.md#doc-interfaces-server-isos-logcursors>
[doc:isos.cli]: <cli/commands_cn.md#doc-isos-cli>
[doc:isos.cli.settings]: <cli/configuration_cn.md#doc-isos-cli-settings>
[doc:isos.commands:en]: <../../docs/start/cli.md>
[doc:isos.first-use]: <../start_cn.md>
[doc:isos.first-use.debug-graph-nodes]: <cli/debug_cn.md#doc-isos-first-use-debug-graph-nodes>
[doc:isos.first-use.vision-model-robot-graph]: <cli/mujoco_cn.md#doc-isos-first-use-vision-model-robot-graph>
[doc:packages]: <cli/packages_cn.md>
[doc:project]: <../../README_cn.md>
[doc:sdk.foundation]: <../api/node/foundation_cn.md>
[doc:start.cli.commands]: <cli/commands_cn.md>
[doc:start.cli.configuration]: <cli/configuration_cn.md>
[doc:start.cli.debug]: <cli/debug_cn.md>
[doc:start.cli.mujoco]: <cli/mujoco_cn.md>
[doc:start.gui]: <gui_cn.md>
[doc:start.tui]: <tui_cn.md>
<!-- doc-links:end -->
