# EI 首次使用

[English][doc:ei.first-use:en] | [IsOS 首次使用][doc:isos.first-use] > EI 首次使用

EI 负责认知和执行状态。在受管部署中，IsOS 使用 Apply 生成的只读配置启动 EI。本页介绍如何准备 EI 并诊断与外部 EOS 端点的连接。独立诊断不授予运行或执行器权限。相关流程见[部署教程][doc:isos.first-use]、[开发检查][doc:contributing]和[编写 SDK][doc:sdk]。

<a id="ei-准备与诊断"></a>

## 受管 Agent 启动

日常使用请[安装已验证的发行包][doc:isos.production]并使用随附的 EI 运行时，开发时可[从源码构建][doc:isos.development]。在图中配置模型、Robot Context 和 Bridge 节点，并检查生效设置。按[首次部署][doc:isos.first-use]通过 IsOS 执行 Check、Apply 和 Run。开发使用 EOS Mock；EI 不内嵌仿真器。

独立 Agent 管线、断连北向 API 与 ready-empty 启动已退役。`ei/bin/ei --mode live` 现在拒绝并引导操作员使用 IsOS。管理器通过私有 EI owner 创建并连接已验证节点；`--managed --health-only` 只是受监督的存活子进程。旧 `ei.toml` 管线设置不再自动启动模型、任务队列或记忆循环，实际 Agent 行为通过图节点配置。

通过 IsOS 状态和日志检查精确 Run 与图修订。使用 `isos deployment stop` 并等待 owner 确认和直接子进程退出。`ei-config` 与 `ei --capabilities` 仍提供配置准备和 reader 检查，不授予执行器权限。凭据保留在私有配置中，不进入图诊断。

**网页任务通道。** 选定 Context 开启单请求任务模式后，已有机器人文字面板可排队普通目标并回答参数追问。按[机器人 Context 接口][doc:nodes.ei.cognition.context]配置节点及图连线，校验、Apply 并开始新 Run。先发送目标，再 Start；追问用“回答当前问题”，独立排队任务用“发送目标”。状态区分规划、执行、效果验证与能力不支持。计划检查的效果成立，不独立证明整体目标成功。模型／设备未就绪时，通道可展示失败，但不能演示物理执行。

任务会话活动时，发送目标会将独立工作排队，不要为每个排队目标再次 Start。队列已排空且会话空闲时，发送目标后须再次 Start 处理。执行被封锁或 Stop 后，准入关闭，直到新的部署 Run；明确的输入预算准备拒绝不永久关闭准入。停止控制是终止，不是暂停。任务格式支持有界等待并保留匹配命令回执；未显式开启效果验证时，物理效果仍未验证。参见 [Context 生命周期与限制][doc:nodes.ei.cognition.context]及[网页交互][doc:design.isos.ui.webui]。[随附仿真图][doc:start.graph-pool]已启用任务处理和效果验证。

**任务上下文预算：** 使用任务模式时，将 Context 的 `request` 输出接到模型 `request` 输入，选择明确模型别名及 `model_input/1`。不单独限制输入 token；输入加上预留输出不得超过 128K-token 客户端窗口。完整能力和必要观测保留，不另设任务传输字节上限；共享载荷／SDK 边界仍保留。旧图须重新 Check、Apply 并启动新 Run。精确设置、计数服务要求和失败诊断见[模型节点][doc:nodes.ei.cognition.model]；紧凑输入／输出和连续任务见[机器人 Context][doc:nodes.ei.cognition.context]。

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

Linux 上所有者还创建私有 `.bridge` 同级 socket 用于 EI–EOS 输入。保持父目录私有，并让选定所有者使用相同 UID。生命周期命令仍使用所有者 socket。传输超时后，先检查同一运行及事件身份，再进行恢复；[所有者交换][doc:interfaces.server.ei.persistent-owner-control-socket]限制未完成客户端占用，且不会重放结果不确定的请求。上限及旧版所有者回退见 [CPU 桥接支持与兼容性][doc:sdk.infra]。

<a id="doc-ei-first-use-part-context-and-semantic-actions"></a>

## 部件上下文与语义动作

使用[上下文测试夹具](../../../tests/fixtures/graph/mock-control.nodes.json)中的上下文链；激活及监控路线也在同一张图内。验证和 Apply 前，配置部件/来源标识、推理端点和转换器的精确绑定。通过当前私有 owner node-input 边界向部件节点 `status` 提交新鲜的 `part_status@v0.1`，向编译器 `goal` 提交操作者 `text_message@v0.1`。向 `compile` 提交新的 `{request_id}`；请求同时送往推理并为转换器建立围栏。使用同一标识轮询推理直至结束。有效完成的语义动作仅产生一份原语提案，可在 owner 输出中检查。该上下文分支不向 EOS 提交动作，也不驱动 MuJoCo 硬件；夹具另有独立激活分支。通过 IsOS Stop；重启后需重新提交上下文和显式请求。详见[上下文][doc:nodes.ei.cognition.context]与[转换][doc:nodes.ei.bridge.command]的格式、限制和拒绝行为。

连接 EI 本地 SDK 事件端口时，选择匹配的载荷／协议／载体声明，并通过 IsOS 校验；已声明通用发布能力的端点不需要节点组合路由条目。输出向全部已连接输入广播，多个生产者共享目标输入的 FIFO 队列。Apply 前配置每个实例的 `settings.execution` 队列预算及发布超时，详见[执行设置][doc:sdk.ei.authoring.graph-connections-and-execution-settings]。慢消费者施加反压。修改设置或连接后重新 Apply，再 Run 并确认 Stop。跨核心及软件包 worker 边界保留已记录的路由限制。

单文件节点编写、生成 schema 和可运行示例见 [EI SDK 编写实践][doc:sdk.ei.authoring.node-authoring]。

[机器人图设计][doc:design.isos.robot]介绍如何连接上下文、推理、命令转换与 EOS Dispatcher。

<!-- doc-links:start -->
[doc:contributing]: <../../contributing_cn.md>
[doc:contributing.verify-the-changed-boundary]: <../../contributing_cn.md#doc-contributing-verify-the-changed-boundary>
[doc:design.isos.robot]: <../../specs/core/isos/robot_cn.md>
[doc:design.isos.ui.webui]: <../../specs/core/isos/workbench_cn.md>
[doc:ei.first-use:en]: <../../../docs/start/cli/ei.md>
[doc:interfaces.server.ei.ei-setup-exchange]: <../../api/server/ei_cn.md#doc-interfaces-server-ei-ei-setup-exchange>
[doc:interfaces.server.ei.model-inference-owner-exchange]: <../../api/server/ei_cn.md#doc-interfaces-server-ei-model-inference-owner-exchange>
[doc:interfaces.server.ei.persistent-owner-control-socket]: <../../api/server/ei_cn.md#doc-interfaces-server-ei-persistent-owner-control-socket>
[doc:isos.development]: <../../start_cn.md#doc-isos-development>
[doc:isos.first-use]: <../../start_cn.md>
[doc:isos.production]: <../../start_cn.md#doc-isos-production>
[doc:nodes.ei.bridge.command]: <../../specs/node/ei/bridge/command_cn.md>
[doc:nodes.ei.cognition.context]: <../../specs/node/ei/cognition/context_cn.md>
[doc:nodes.ei.cognition.model]: <../../specs/node/ei/cognition/model_cn.md>
[doc:sdk]: <../../api/node/authoring_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../specs/core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.ei.authoring.node-authoring]: <../../specs/core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-node-authoring>
[doc:sdk.infra]: <../../api/node/infra_cn.md>
[doc:start.graph-pool]: <../../../config/graph-pool/README_cn.md>
<!-- doc-links:end -->
