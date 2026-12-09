# EI 首次使用

准备 EI 并诊断其外部 EOS 连接。受管理部署见 [IsOS][doc:isos.first-use]，开发检查见[贡献指南][doc:contributing]，编写方式见 [SDK][doc:sdk]。EI 只读 Apply 投影，不修改它；独立诊断不授予运行或执行器权限。

## EI 准备与诊断

**源码构建：** 从仓库根目录运行：

```sh
./install.sh # 连同 IsOS 和 EOS 构建并安装 EI。
# 如果只需要 EI wheel，改用：
# ./scripts/ei/platform/dispatch.sh build
```

**资源配置：** `config/eos.toml` 仅声明共享资源根目录。[资源映射说明](../../../config/eos.toml)包含可复制的被忽略 custom 文件示例及显式 `--island-config` 选择。组件启动和就绪由 IsOS 管理；EI 日志在 `ei.toml` 中配置。

**配置：** 操作默认值由代码提供。[ei.toml](../../../config/ei.toml) 是注释式设置参考，[prompt.toml](../../../config/prompt.toml) 包含生效提示数据，[eos.toml](../../../config/eos.toml) 声明共享契约根，无需复制示例。源码设置和工厂数据共用仓库 `config/`，安装版使用 `share/isos/config/`。`EI_ETC`／`--etc` 可选择私有目录。同一来源内，标准 `prompt.toml` 优先于旧合并提示／`prompts.toml`；本地数据优先于工厂数据，数组整体替换。

**已有本地文件：** 选定根目录中的旧 `models.toml`、`modes.toml` 仍受支持，优先于合并设置；`profiles/<mode>.toml` 最后覆盖对应模式。新设置优先放入 `ei.toml`。整理已有部署时，将旧值移至对应表后移除旧覆盖文件。

> **说明：** API 密钥放入被忽略的仓库根目录 `.env` 或导出的环境变量；[`.env.example`](../../../.env.example)列出可选绑定。已有进程值优先。凭据不应进入 TOML 或日志。

**仅覆盖差异：** 无需复制示例。若要不同的 EI 监听端口，在选定本地 `ei.toml` 中仅写入：

```toml
[server]
port = 17101
```

其他限制、模型绑定及 live／fleet 设置继续使用内置值。注释参考展示精确默认值、模型端点／凭据变量绑定及 gateway／fleet 配方。重新注释或移除设置即可恢复默认；显式来源／值错误直接拒绝。提示更改使用[提示说明](../../../config/ei.toml)，其中解释完整数组替换。源码包包含参考和作者定义的数据，排除私有本地文件和 profile。

IsOS 选择 EI 程序，向 `ei-config` 发送有界设置请求并监督运行时。受管设置只接受隔离 EI 投影；设置健康本身不证明 EI 或 EOS 就绪。`--managed` 仅供 IsOS 使用。线细节由 [EI 设置][doc:interfaces.server.ei.ei-setup-exchange]与[运行时][doc:interfaces.server.ei.northbound-websocket-api]契约定义。

EI 只连接外部 EOS 端点。默认 `live` 配置选择 `127.0.0.1:17002` 的外部监听器；源码检出中若需修改，仅在通过 `EI_ETC` 选择的本地忽略版 `ei.toml` 中添加所需 gateway 覆盖。例如：

```toml
# config/ei.toml
[modes.live.gateway]
host = "127.0.0.1" # 外部 EOS 监听器
grpc_port = 17102
```

> **说明：** 操作条目全部保持注释时，内置 live／fleet 模式仍可使用。仅取消所需示例设置的注释。`live` 需要 `127.0.0.1:17002` 的 EOS；`fleet` 需要 `127.0.0.1:16013` 和 `127.0.0.1:16023` 的外部 EOS 实例，须分别启动这些监听器。`127.0.0.1:18011/v1` 的决策模型服务是另一项前提；在 `ei.toml` 的 `[models.<alias>]` 下配置实际模型和端点。示例地址不会启动服务。源码安装包只包含随附配置与配置示例，不包含被忽略的本地启动选择及复制后的配置覆盖文件。需要时用 `EI_ETC` 或 `--etc` 明确选择独立的安装配置根目录。

按 [EOS 首次使用][doc:eos.first-use]启动 EOS，开发时可按需选择 EOS mock 硬件。从仓库根目录运行独立诊断：

```sh
ei/bin/ei --mode live
# 其他启动选项：
# ei/bin/ei --help
# ei/bin/ei-config --help
```

EOS 不存在时，EI 提供降级且断连的 API，持续重试配置的端点；只有完整发现后才启动认知。没有内嵌模拟器、媒体子进程或回退后端。`[launch] backend = false` 是单独的 ready-empty API 配置，禁用模型／设备执行。旧 `--mode sandbox`、`[launch].sandbox` 与 `[sandbox]` 明确拒绝，须从本地配置移除。

EI 的主要可读日志为 `data/log/ei.log`；`ei.jsonl` 保存满足严重性下限的结构化诊断和采样流细节。受管运行使用 [IsOS 启动策略][doc:isos.first-use]选择的具体目录，独立工具安全追加到所选根目录。即使从组件目录启动，路径也解析到根数据树。IsOS 从私有 owner 日志接口获取运行状态记录并保留持久 EI 池；生命周期回复仍负责状态和 Stop。`ISOS_LOG_DIR`、`EI_LOG_STEM` 及已解析受管策略在 owner 启动前传入。有界本地检查：

```sh
timeout 8s ei/bin/ei --mode live # 八秒后结束此次诊断。
tail -n 30 data/log/ei.log
```

> **提示：** 若 EOS 发现缺失或不完整，先检查 EOS 健康及 EI 链路诊断再重试；EI 必须获得完整发现代才能准入命令。

可选模型、召回或技能的降级不改变执行记账。备份 `data/ei/state/` 和用户文件；仅在 EI 停止后清理缓存或临时文件。

**网页任务通道：** 选定 Context 开启单请求任务模式后，已有机器人文字面板可排队普通目标并回答参数追问。按[机器人 Context 接口][doc:nodes.ei.cognition.context]配置节点及图连线，校验、Apply 并开始新 Run。先发送目标，再 Start；追问用“回答当前问题”，独立排队任务用“发送目标”。状态区分规划、执行、效果验证与能力不支持。计划检查的效果成立，不独立证明整体目标成功。模型／设备未就绪时，通道可展示失败，但不能演示物理执行。

任务会话活动时，发送目标会将独立工作排队，不要为每个排队目标再次 Start。队列已排空且会话空闲时，发送目标后须再次 Start 处理。任务被封锁或 Stop 后，准入关闭，直到新的部署 Run。停止控制是终止，不是暂停。当前任务格式没有定时等待步骤，类型化命令也须具备合格完成证据才能自动执行。参见 [Context 生命周期与限制][doc:nodes.ei.cognition.context]及[网页交互][doc:design.isos.ui.webui]。随附仿真图在显式重新配置前保持已有模式。

## EI 命令参考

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

当前[机器人演示图](../../../config/graph-pool/demo-mujoco.nodes.json)连接独立的上下文、推理、命令转换和 EOS Dispatcher 节点。配置与运行见 [IsOS 机器人设置][doc:isos.first-use.vision-model-robot-graph]。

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
  - [CLI 配置与本地文件](configuration_cn.md)
  - [通过 CLI 调试节点](debug_cn.md)
  - [EOS 首次使用](eos_cn.md)
  - [MuJoCo 视觉模型演示](mujoco_cn.md)
  - [IsOS 软件包管理器](packages_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing]: <../../contributing_cn.md>
[doc:contributing.verify-the-changed-boundary]: <../../contributing_cn.md#doc-contributing-verify-the-changed-boundary>
[doc:design.isos.ui.webui]: <../../specs/core/isos/workbench_cn.md>
[doc:eos.first-use]: <eos_cn.md>
[doc:interfaces.server.ei.ei-setup-exchange]: <../../api/server/ei_cn.md#doc-interfaces-server-ei-ei-setup-exchange>
[doc:interfaces.server.ei.model-inference-owner-exchange]: <../../api/server/ei_cn.md#doc-interfaces-server-ei-model-inference-owner-exchange>
[doc:interfaces.server.ei.northbound-websocket-api]: <../../api/server/ei_cn.md#doc-interfaces-server-ei-northbound-websocket-api>
[doc:interfaces.server.ei.persistent-owner-control-socket]: <../../api/server/ei_cn.md#doc-interfaces-server-ei-persistent-owner-control-socket>
[doc:isos.commands]: <../cli_cn.md>
[doc:isos.first-use]: <../../start_cn.md>
[doc:isos.first-use.vision-model-robot-graph]: <mujoco_cn.md#doc-isos-first-use-vision-model-robot-graph>
[doc:nodes.ei.bridge.command]: <../../specs/node/ei/bridge/command_cn.md>
[doc:nodes.ei.cognition.context]: <../../specs/node/ei/cognition/context_cn.md>
[doc:nodes.ei.cognition.model]: <../../specs/node/ei/cognition/model_cn.md>
[doc:project]: <../../../README_cn.md>
[doc:sdk]: <../../api/node/authoring_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../specs/core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.ei.authoring.node-authoring]: <../../specs/core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-node-authoring>
[doc:sdk.infra]: <../../api/node/infra_cn.md>
<!-- doc-links:end -->
