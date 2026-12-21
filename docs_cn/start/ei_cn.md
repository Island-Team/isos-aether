# EI 首次使用

[English][doc:ei.first-use:en] | [IsOS 首次使用][doc:isos.first-use] > EI 首次使用

EI 负责认知和执行状态。在受管部署中，IsOS 使用 Apply 生成的只读配置启动 EI。本页介绍如何准备 EI 并诊断与外部 EOS 端点的连接。独立诊断不授予运行或执行器权限。相关流程见部署教程、[开发检查][doc:contributing]和[编写 SDK][doc:sdk]。

<a id="ei-准备与诊断"></a>

## 受管 Agent 启动

日常使用请[安装已验证的发行包][doc:isos.production]并使用随附的 EI 运行时，开发时可从源码构建。在图中配置模型、Context 和 Bridge 节点，并检查生效设置。按首次部署通过 IsOS 执行 Check、Apply 和 Run。首次运行请使用纯软件演示。对于硬件工作流，在所选配置中设置外部 EOS 端点。

**开发环境解释器。** 在 Linux 上，`./install_dev.sh --python` 默认使用 `PATH` 中的系统 `python3`。可运行 `./install_dev.sh --python --python-path /绝对路径/python` 指定已安装的 CPython 3.10 至 3.14。显式路径优先于原有的 EI_PYTHON 和 EI_PYTHON_VERSION 构建设置。安装脚本先探测 Mission 沙盒，再准备环境，并将已验证的绑定记录在 `ei/.venv/isos-mission-python.json`。重建环境前先停止部署。开发模式下运行 `./isos doctor` 可重复自检。绑定变化时用相同选项重新构建。所选解释器也记录在 `data/isos/system-platform.json` 中，并通过 `./isos doctor` 显示。EI Python 软件包工作进程支持 CPython 3.10 至 3.14，并使用所选 EI 环境。发行包与软件包检查器声明各自的 Python 要求。

**排查 `Mission Python sandbox unavailable`。** 在启动工作台的同一源码目录执行 `./isos doctor`。先核对显示的解释器和标准库路径。出现 `Mission sandbox: OK` 表示隔离进程已成功执行 `display(21)`。探测结果写入标准错误，管理器报告以 JSON 写入标准输出。若自检失败，检查所选解释器、`/usr/bin/bwrap`、用户命名空间和 libseccomp。若显示 `Python binding changed`，先确认部署已停止，再用上面的命令重新绑定并复查。不要通过关闭隔离来绕过错误。

**自检成功，但 Apply 仍报告沙盒不可用。** `./isos doctor` 启动新进程，工作台可能复用更新前启动的 EI 服务。先保存草稿并确认部署已停止，核对工作台使用的源码目录和 EI 进程启动时间。若仍在使用旧代码，正常关闭工作台和对应的空闲 EI 服务，运行 `./isos build` 刷新节点目录，再用 `./isos web` 重新打开工作台。重新加载已保存的图，核对端口后再次 Apply。

**验证仿真。** 自检通过后，核对已保存的 `demo-mujoco` 图、仿真包配置和模型端点。自检不会连接模型或启动仿真。可用 `./isos apply demo-mujoco` 单独验证并准备已保存的图。工作台的 Launch 会先保存和应用当前草稿，随后启动部署。

随附的 EI 运行时从共享目录 `share/isos/config/` 读取出厂配置。请安装完整的已验证发行包，确保该目录包含 `ei.toml` 和 EOS 资源映射 `eos.toml`。

独立 Agent 管线、断连北向 API 与 ready-empty 启动已退役。`ei/bin/ei --mode live` 现在拒绝并引导操作员使用 IsOS。管理器通过私有 EI owner 创建并连接已验证节点；`--managed --health-only` 只是受监督的存活子进程。旧 `ei.toml` 管线设置不再自动启动模型、任务队列或记忆循环，实际 Agent 行为通过图节点配置。

通过 IsOS 状态和日志检查精确 Run 与图修订。使用 `isos deployment stop` 并等待 owner 确认和直接子进程退出。`ei-config` 与 `ei --capabilities` 仍提供配置准备和 reader 检查，不授予执行器权限。凭据保留在私有配置中，不进入图诊断。

**可选技能参考。** 在当前 IsOS 主目录的 `config/skills/<name>/SKILL.md` 放置已审核的[技能文档][doc:sdk.ei.library.memory-stores-recall]。选中的内容可能发送给模型服务并出现在请求预览中，请勿写入凭据或私有数据。演示默认关闭此功能。要启用它，请在已保存图的 [Environment][doc:nodes.ei.cognition.context] 中开启 `skills_enabled`，再执行 Check 和 Apply。Launch 后发送与技能名称匹配的指令，检查首轮请求中的 `Candidate Skills`。模型请求加载后，下一轮才会出现 `Active Skills`。

**运行 Mission。** 选用 `demo-mujoco`，配置仿真服务和模型后执行 Check 和 Apply。如果希望机器人追求特定目标，请在当前 IsOS 主目录准备 `config/mission.md`。新建的 Mission 配置为空。随附模板将 Environment 的 `autonomous_turns` 设为 `false`，启动后在对话框发送任务。旧图若省略此设置，默认值为 `true`，Memory 就绪且有新鲜观测时可能自动开始任务。通过[监控][doc:design.isos.ui.webui]查看运行并发送指令。Run 期间，[Mission][doc:node.ei-mission.decision] 可以通过 Memory 替换实时目标。修改 `prompt.md` 后重新 Apply 和 Launch 以更新系统指令。

[Speak][doc:node.ei-bridge.output] 显示对话轮次的字符串输出。运动结果可通过 [Execute][doc:nodes.ei.bridge.command] 与匹配的 Dispatcher 回执检查。[Memory][doc:node.ei-mission.memory] 将当前目标、计划及近期结果提供给后续轮次。完成后运行 `isos deployment stop`，并检查归属方的停止确认。

**任务上下文预算。** 将 Environment 的 `request` 输出接到模型的 `request` 输入，配置确切的模型别名并使用 `model_input/1`。Llama 按配置的上下文窗口检查输入和输出预留。使用模型推理时，保存图所选的命名[私有设置配置][doc:sdk.node.private-settings]，或使用声明的非秘密公开设置，由服务提供方校验模型上下文。Mission 和图传输仍遵守数据类型限制。设置及诊断见[模型节点][doc:nodes.ei.cognition.model]和 [Mission Python 执行][doc:design.ei.mission.decision]。

<a id="ei-命令参考"></a>

## EI 命令

`ei/bin/ei`（安装后为 `ei`）没有子命令。支持 `--etc <directory>`、`--island-config <file>`、`--mode <preset>`、`--state-root <directory>`、`--cache-root <directory>`、`--log-root <directory>`、`--run-root <directory>` 和 `--tmp-root <directory>`，用于选择配置以及持久状态、缓存、诊断、进程生命周期和临时目录。`--log-level DEBUG|INFO|WARNING|ERROR` 覆盖配置中的日志级别；`--use-proxy` 保留环境代理设置。`--no-tui` 为透传选项。IsOS 提供 `--managed`，并在适用时提供 `--health-only`（无流水线或数据流的托管运行时）。`--help` 列出全部选项。

`ei/bin/ei-config`（安装后为 `ei-config`）支持下列操作；每项均接受 `--json`，唯一输出格式为 JSON：

| 调用 | 用途 |
| --- | --- |
| `ei-config describe` | 描述组件版本与所需契约。 |
| `ei-config defaults` | 返回托管值的默认值。 |
| `ei-config profiles` | 描述可用的设置配置档。 |
| `ei-config render`; `ei-config validate` | 从标准输入读取值，渲染配置或验证值。 |
| `ei-config setup` | 从标准输入读取有界托管设置请求并返回设置回复。 |
| `ei-config owner --socket <absolute-path>` | 提供持久的私有所属进程套接字服务。 |

一次性设置操作仅返回数据，不写入文件或启动运行时服务。托管请求与所属进程生命周期遵循 [EI 服务契约][doc:interfaces.server.ei.ei-setup-exchange]。包作者命令 `python -m ei.lib.node inspect <module>`、`python -m ei.lib.node export <module> --output <directory> [--update]` 和 `python -m ei.lib.node worker <module> --node <type-id>` 见 [SDK 编写指南][doc:sdk.ei.authoring.node-authoring]；选择模块会导入受信任的可执行 Python。

## 受管理运行与停止

先在 IsOS 中验证并 Apply 图，再启动管理服务与部署。`isos status --json` 应报告当前运行的 EI 为 `running`；比较其运行身份和图修订。激活示例保留事件 ID，结果不确定时查询同一 ID，不能以新 ID 自动重试。使用 `isos deployment stop`，等待所有者确认当前运行的停止与子进程退出。`isos stop` 是单独的工作区紧急停止操作。停止未确认时保留诊断与运行身份，先检查状态再恢复。

## 基础 HTTP 模型推理

1. 启动外部模型服务，在图中配置推理节点。
2. 验证并 Apply，然后启动部署。
3. 使用当前运行回执发送请求，轮询结果或取消请求。
4. 通过 IsOS 停止部署。

启动外部 llama.cpp HTTP 服务并选择所需模型；使用图像时同时配置图像投影器。在 EI 图的 `cognition/model` 下添加 `ei.cognition.model.infer@v0.2`，通过 `address` 和 `port` 选择服务，`model` 可选填写服务精确别名；省略时发现唯一已加载模型，没有或多个候选均明确失败。仓库演示节点已连接上下文编译器与转换器，但只有显式推理请求才访问服务。仓库不提供具体模型身份或权重。通过 IsOS 校验、Apply 后 Run。预算与模态见[节点设置][doc:nodes.ei.cognition.model]。

使用当前 owner 运行回执调用 [node-input][doc:interfaces.server.ei.model-inference-owner-exchange]。向选定节点提交以下 `data` 值：

```json
{
  "port": "request",
  "payload": {
    "request_id": "infer-1",
    "messages": [{"role": "user", "content": "What is 17 + 8 - 6?"}]
  }
}
```

用同一请求标识轮询至终态；取消时将 `poll` 改为 `cancel`：

```json
{
  "port": "poll",
  "payload": {
    "request_id": "infer-1"
  }
}
```

请求必须显式提供，服务不会自动连接规划器。通过 IsOS Stop 停止部署。源码实时验证命令见[贡献指南][doc:contributing.verify-the-changed-boundary]。

Linux 上所有者还创建私有 `.bridge` 同级 socket 用于 EI–EOS 输入。保持父目录私有，并让选定所有者使用相同 UID。生命周期命令仍使用所有者 socket。传输超时后，先检查同一运行及事件身份，再进行恢复；所有者交换限制未完成客户端占用，且不会重放结果不确定的请求。上限及旧版所有者回退见 [CPU 桥接支持与兼容性][doc:sdk.infra]。

<a id="doc-ei-first-use-part-context-and-semantic-actions"></a>

## 部件上下文与语义动作

使用[上下文测试夹具](../../tests/fixtures/graph/mock-control.nodes.json)中的上下文链；激活及监控路线也在同一张图内。验证和 Apply 前，配置部件/来源标识、推理端点和转换器的精确绑定。通过当前私有 owner node-input 边界向部件节点 `status` 提交新鲜的 `part_status@v0.1`，向编译器 `goal` 提交操作者 `text_message@v0.1`。向 `compile` 提交新的 `{request_id}`；请求同时送往推理并为转换器建立围栏。使用同一标识轮询推理直至结束。有效完成的语义动作仅产生一份原语提案，可在 owner 输出中检查。该上下文分支不向 EOS 提交动作，也不驱动 MuJoCo 硬件；夹具另有独立激活分支。通过 IsOS Stop；重启后需重新提交上下文和显式请求。详见上下文与[转换][doc:node.ei-cognition.output]的格式、限制和拒绝行为。

连接 EI 本地 SDK 事件端口时，选择匹配的载荷／协议／载体声明，并通过 IsOS 校验；已声明通用发布能力的端点不需要节点组合路由条目。输出向全部已连接输入广播，多个生产者共享目标输入的 FIFO 队列。Apply 前配置每个实例的 `settings.execution` 队列预算及发布超时，详见[执行设置][doc:sdk.ei.authoring.graph-connections-and-execution-settings]。慢消费者施加反压。修改设置或连接后重新 Apply，再 Run 并确认 Stop。跨核心及软件包 worker 边界保留已记录的路由限制。

单文件节点编写、生成 schema 和可运行示例见 EI SDK 编写实践。

[机器人图设计][doc:design.isos.robot]介绍如何连接上下文、推理、命令转换与 EOS Dispatcher。

<!-- doc-links:start -->
[doc:contributing]: <../contributing_cn.md>
[doc:contributing.verify-the-changed-boundary]: <../contributing_cn.md#doc-contributing-verify-the-changed-boundary>
[doc:design.ei.mission.decision]: <../specs/core/ei/decision_cn.md>
[doc:design.isos.robot]: <../specs/core/isos/robot_cn.md>
[doc:design.isos.ui.webui]: <../specs/core/isos/workbench_cn.md>
[doc:ei.first-use:en]: <../../docs/start/ei.md>
[doc:interfaces.server.ei.ei-setup-exchange]: <../api/server/ei_cn.md#doc-interfaces-server-ei-ei-setup-exchange>
[doc:interfaces.server.ei.model-inference-owner-exchange]: <../api/server/ei_cn.md#doc-interfaces-server-ei-model-inference-owner-exchange>
[doc:isos.first-use]: <../start_cn.md>
[doc:isos.production]: <../start_cn.md#doc-isos-production>
[doc:node.ei-bridge.output]: <../specs/node/eos/hardware/speech_cn.md>
[doc:node.ei-cognition.output]: <../specs/node/ei/cognition/output_cn.md>
[doc:node.ei-mission.decision]: <../specs/node/ei/mission/decision_cn.md>
[doc:node.ei-mission.memory]: <../specs/node/ei/mission/memory_cn.md>
[doc:nodes.ei.bridge.command]: <../specs/node/ei/mission/command_cn.md>
[doc:nodes.ei.cognition.context]: <../specs/node/ei/cognition/context_cn.md>
[doc:nodes.ei.cognition.model]: <../specs/node/ei/cognition/model_cn.md>
[doc:sdk]: <../api/node/authoring_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../specs/core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.ei.authoring.node-authoring]: <../specs/core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-node-authoring>
[doc:sdk.ei.library.memory-stores-recall]: <../specs/core/ei/library_cn.md#doc-sdk-ei-library-memory-stores-recall>
[doc:sdk.infra]: <../api/node/infra_cn.md>
[doc:sdk.node.private-settings]: <../api/node/declaration_cn.md#doc-sdk-node-private-settings>
<!-- doc-links:end -->
