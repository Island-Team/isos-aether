# IsOS 节点 SDK 与外部工作进程

Rust `isos-node-sdk` crate 让一个叶文件拥有类型化设置、载荷、端口和行为。编译声明提供目录和运行时工厂。它通过 `crates/node-sdk/` 与 `eos-node-sdk` 共享所有者无关基础设施。IsOS 门面提供自身元数据和外部工作进程适配器；管理器继续负责图准入、已验证软件包及监督。

<a id="选择宿主"></a><a id="choose-the-host"></a>

## 选择宿主

普通独立 IsOS 贡献使用 `isos.ui.external.v1` 作为直接子进程外部 UI 工作进程运行。现有服务器接口显式调用注册输入、显式读取输出。贡献 UI 节点的通用图边仍被拒绝。只有两个端点所有者都声明精确路由时，才使用现有内置路线。SDK 输出发布不增加传输或执行器权限。

仓库内置节点位于 `crates/isos-node/<layer>/<group>/<node>.rs`。它们保留节点拥有的工作台绑定：Button 通过 EI 和 EOS 提交激活；Vision 呈现已准入图像。新的呈现渲染器可能还需 UI 组件。复用受支持基本呈现形式可避免新增单独编辑器实现。

<a id="运行单文件示例"></a><a id="doc-sdk-isos-run-the-single-file-example"></a>

## 运行单文件示例

完整[单文件示例](../../../../crates/isos-node-sdk/examples/isos_single_file.rs)声明 scale 设置与数值样本，处理 `sample` 输入并发布 `scaled`。从仓库根目录执行：

```sh
cargo run -p isos-node-sdk --example isos_single_file -- local
cargo run -p isos-node-sdk --example isos_single_file -- inspect
mkdir -p data/test/isos-sdk-example
cargo run -p isos-node-sdk --example isos_single_file -- export data/test/isos-sdk-example/inventory
examples/isos-sdk/build.sh data/test/isos-sdk-example/package
isos pkg link example/isos-sdk 0.2.3 "$PWD/data/test/isos-sdk-example/package/payload" --manifest "$PWD/data/test/isos-sdk-example/package/release.json"
isos config validate tests/fixtures/graph/isos-sdk.nodes.json
```

本地执行打印缩放值（`3 × 2 = 6`）。检查编译元数据，不打开工作进程套接字。导出将审阅清单写入新目录。教学构建辅助脚本准备可执行文件、归档及本地链接清单，计算主机元数据与摘要。其中 `github.com/example/isos-sdk` 资产 URL 是占位符；资格验证／发布前须提供真实来源和资产托管。此辅助脚本不是根软件包源码构建协议。

[SDK 图夹具](../../../../tests/fixtures/graph/isos-sdk.nodes.json) 运行 `example/isos-sdk@0.2.3` 的 `isos.ui.example.scale@v0.2` 工作进程，设置 `scale:2`。检查修订后 Apply 并 Run，再以 `{ "value": 3 }` 调用独立输入 `sample`，读取 `scaled` 得到 `{ "value": 6 }`。成功发布前，端口没有可用值。活动 run、修订及端口名见[外部节点 HTTP 接口][doc:interfaces.server.isos]。

所有者无参数启动准备好的可执行文件；它调用 `Worker::new(&definition, WorkerConfig::from_env()?)?.serve()`。显式 `worker` 模式相同。管理器通过现有工作进程环境提供套接字、节点路径、run/revision 围栏及生效启动设置。已准入的软件包节点不需要手动套接字配置。

<a id="声明一个节点"></a>

## 声明一个节点

将设置、载荷模型、静态端口和行为保存在节点叶文件中。`settings!` 与 `payload!` 生成严格 Serde 模型及闭合 JSON 对象 schema。`Node::metadata()` 提供带版本类型身份和所有者位置；`Node::declare(&mut Setup)` 添加端口，不获取资源。`isos_node_sdk::compile::<N>()` 同时编译声明和工厂。必要时将私有辅助代码放在节点旁，不将一个声明拆分到中央表格。

应用回调前先执行设置和载荷验证。载荷拥有精确版本身份和编码字节上限；`Setup::input::<P>` 与 `output::<P>` 派生类型化端口。保留已有载体或协议时使用显式端口选项。公开可复用载荷遵循根目录 `contract/` 治理。本地数据类型不能替换规范定义，相同的新 schema 也不会创建路由。

`Node::create` 接收已准入设置与 `Runtime`；`start` 打开资源，`input` 处理已准入值，`stop` 释放资源。声明与检查阶段不执行设备、网络或模型 I/O。生命周期回调同步执行，必须配合关闭。运行时失败及清理失败须对组合宿主可见。

<a id="添加仓库内置节点"></a>

## 添加仓库内置节点

在 `crates/isos-node/` 下按声明的层／组／类型名放置节点叶文件。构建时确定性发现生成模块接线和注册表集合。辅助代码使用 `<node>_<module>.rs`、`<group>/<group>.rs` 或 `<layer>/<layer>.rs`。如果提供手写层根 `<layer>/<layer>.rs`，其中应包含 `include!(concat!(env!("OUT_DIR"), "/<layer>_modules.rs"));`；手写组根同样包含 `/<layer>_<group>_modules.rs`。省略这些根文件时，生成模块根负责接线。不手改生成输出。新增普通节点无需平行目录元组或中央构造器分支。

声明本身不提供所有者准入。图／软件包验证、运行围栏、HTTP/WebSocket 传输及直接子进程监督留在 `crates/isos/`。新的专用宿主或渲染器必须实现并验证其边界后，图才能使用。现有 Button、Vision 身份及其保存图实例保持兼容。

<a id="验证与交付"></a>

## 验证与交付

在目标宿主边界验证类型化成功、畸形设置、未知端口、畸形及过大值、过期 run/revision/path 围栏、回调失败与 Stop。迁移声明时比较内置目录身份、端口及精确路由声明。使用编译清单验证真实仓库演示，仅保留 JSON 形状并不足够。

检查和导出不安装软件包或创建图实例。遵循[软件包契约][doc:sdk.package]准备已验证发行来源及主机资产，再 link/install、选择精确固定版本、验证、Apply、Run、检查并 Stop。[工作进程协议](#choose-the-host)拥有线交换，[服务器接口][doc:interfaces.server.isos]拥有独立输入／读取准入。检查与本地证据见[贡献指南][doc:contributing.verify-the-changed-boundary]。

贡献节点声明 `implementation:{"kind":"external","interface":"isos.ui.external.v1","version":"1","lifecycle_adapter":"unix-socket-v1"}`，并在精确的已验证软件包中声明入口。IsOS 以直属子进程启动它，传入 `ISOS_NODE_SOCKET`、`ISOS_NODE_PATH`、`ISOS_RUN_ID` 和 `ISOS_GRAPH_REVISION`。子进程绑定私有 Unix socket。每个连接交换一条以换行终止的 JSON 请求和应答；每条最多 64 KiB，普通 socket 操作的超时为两秒；服务等待使用调用时限。[管理器实现](../../../../crates/isos/src/runtime/manager/isos_external.rs)定义可执行的交换过程。

对于声明设置、非空实例设置或非空节点扩展的已验证类型，IsOS 还设置 `ISOS_NODE_SETTINGS`：启动时有效设置的紧凑 UTF-8 JSON 对象，包含声明默认值与实例覆盖，总计不超过 65,536 字节。实例设置及扩展约束在生成任何子进程回执前验证；该环境值固定到本次运行。工作进程通过此变量读取配置；它不是实时输入载荷。没有上述任何配置输入的类型不设置该变量；父进程中同名变量不会继承给子进程。请求／回复协议仍为版本 1。

<a id="工作进程请求与应答模式"></a>

### 工作进程请求与应答模式

| 请求字段 | JSON 类型／单位 | 用途与校验 | 缺省／默认 |
| --- | --- | --- | --- |
| `schema_version` | 整数／— | 此工作进程协议的字面值 `1`。 | 必填；无默认值。 |
| `op` | 字符串／— | `health`、`capabilities`、`input`、`read`、`stop`、`call`、`action_send`、`action_status`、`action_cancel`。 | 必填；无默认值。 |
| `run_id` | 字符串／— | IsOS 提供的精确活动运行围栏。 | 必填；无默认值。 |
| `revision` | 字符串／— | 精确的 64 字符小写十六进制已应用图修订。 | 必填；无默认值。 |
| `node_path` | 字符串／图路径 | 精确选中的 IsOS 节点路径，包含四段 ASCII 路径。 | 必填；无默认值。 |
| `payload` | JSON 值／— | `health` 与 `stop` 使用 `null`；`input` 使用 `{ "port": "<已注册输入>", "value": <类型化值> }`；`read` 使用 `{ "port": "<已注册输出>", "value": null }`。 | 必填，包括显式 `null`。 |

可选的 `capabilities` 操作使用相同运行围栏，载荷为 null，返回 `operations` 数组，元素为支持的 `{op,port}`。

服务和动作的载荷包含端点名 `port`、关联标识 `id`（1–128 个 ASCII 字母、数字或 `._-`）和请求值 `value`。查询与取消使用 null 值。提交时可提供 1–60000 毫秒的 `deadline_ms`。回复载荷含 `id`、`status`、`result` 和可选的已声明反馈。SDK 每次运行保留最多 1024 个标识，最多支持 16 个活动任务。到达容量后拒绝新请求。Stop 通知任务取消，再等待结束。

| 应答字段 | JSON 类型／单位 | 用途与校验 | 缺省／默认 |
| --- | --- | --- | --- |
| `schema_version` | 整数／— | 回显字面值 `1`。 | 必填。 |
| `ok` | 布尔值／— | `true` 接受操作；`false` 拒绝操作。 | 必填。 |
| `run_id`、`revision`、`node_path` | 字符串／— | 回显请求中的精确围栏和节点路径；不匹配则拒绝应答。 | 必填。 |
| `payload` | JSON 值／— | `read` 时为所选已注册输出值；`health` 与 `stop` 不要求类型化值。 | 类型化 `read` 结果必填；其他情况由节点决定。 |

工作进程必须使用所选端口已注册的数据类型。IsOS 在发送前校验 `input` 值，并在返回前校验 `read` 值。只有 `schema_version`、三个围栏及 `ok:true` 均匹配时，工作进程应答才被接受。缺失、超大、不完整、被拒绝或过期的应答都会使调用失败，不会成为类型化输出。[HTTP 外部节点路由][doc:interfaces.server.isos]及其[处理器](../../../../crates/isos/src/app/server/routes/nodes.rs)另行检查调用方，并在工作进程交换失败时返回 `503 owner_unavailable` 信封。输入要求部署正在运行；读取也允许降级状态。Stop 仅在收到带围栏的应答且子进程退出后完成。贡献的外部 UI 节点需要注册类型化交付桥接才能连接图边。

Rust 工作进程 SDK 将诊断记录写入标准错误流。每条记录占一行，以 `ISOS_NODE_LOG ` 开头，后接含 `level`、`event`、`message` 与 `port`（字符串或 null）的 JSON 对象。此通道独立于工作进程套接字。管理器根据受监管的启动记录附加身份。

对于已注册的 `count` 输出，有效的工作进程读取请求和成功应答如下：

```json
{
  "schema_version": 1,
  "op": "read",
  "run_id": "run-1",
  "revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "node_path": "isos/ui/community/panel",
  "payload": {
    "port": "count",
    "value": null
  }
}
```

```json
{
  "schema_version": 1,
  "ok": true,
  "run_id": "run-1",
  "revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "node_path": "isos/ui/community/panel",
  "payload": {
    "count": 1
  }
}
```

工作进程使用 `ok:false` 拒绝调用。宿主拒绝此应答，并向 HTTP 调用方返回所有者不可用错误；工作进程的载荷不会成为图数据。

```json
{
  "schema_version": 1,
  "ok": false,
  "run_id": "run-1",
  "revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "node_path": "isos/ui/community/panel",
  "payload": null
}
```

上述 `count` 值仅作示例：软件包必须注册自己的输出模式，IsOS 按所选模式校验该值。[软件包进程契约][doc:sdk.package.generic-process-contribution]定义入口与资源声明。

<a id="presentation"></a><a id="presentation--展示描述符边界"></a><a id="展示描述符边界"></a><a id="doc-sdk-isos-presentation-descriptor-boundary"></a>

## 展示描述符边界

本页向归属方和客户端实现者说明纯选择器使用的有类型描述符。描述符标识注册输出及一种表示形式；它不携带负载字节或端点授权。当前 HTTP 路由没有已验证的描述符注册，在输入与运行检查后返回 503。

| 字段 | 类型／单位 | 用途与验证 | 缺省值 |
| --- | --- | --- | --- |
| `node_path`、`port` | 字符串／图路径与端口 ID | 标识一个输出；都必须是有效且有界的标识。 | 必填。 |
| `data_type` | `DataType`／语义类型 | 提供选择所需的编码、媒体类型、结构及负载上限。 | 必填。 |
| `representation_id` | 字符串／标识 | 区分同一输出的不同生产者表示。 | 必填。 |
| `method` | 枚举／渲染方式 | `json`、`text`、`chart`、`image`、`canvas`、`overlay`、`audio` 之一。 | 必填。 |
| `delivery` | 枚举／传输 | `http` 或 `web_socket`；不授予访问权。 | 必填。 |
| `endpoint_id` | 字符串／不透明键 | 标识生产者路由；不是 URL 或私有授权。 | 必填。 |
| `run_id`、`graph_revision` | 字符串／运行 ID 与 SHA-256 | 将描述符限定在一个活动运行和图修订。 | 必填。 |

纯[选择器](#selection)检查字段形状、编码／媒体／方法匹配、负载上限及所请求的运行／修订。注册端口与类型的绑定由上游归属方准入负责；当前 HTTP 路由无法执行实时描述符选择。[HTTP 契约][doc:interfaces.server.isos.presentation-http-route]定义当前请求和错误。

<a id="selection"></a><a id="selection--通用输出数据选择"></a><a id="通用输出数据选择"></a><a id="doc-sdk-isos-generic-output-data-selection"></a>

## 通用输出数据选择

<a id="selection--概览"></a><a id="概览"></a>
**概览：**

发布贡献的 `DataType` 和已注册输出端口是类型权威。发布验证会检查 ID/版本后缀；owner 注册必须先证明端口与类型绑定，才可将描述符交给选择器。IsOS 为已应用的输出选择公开呈现元数据；生产者拥有载荷字节、编码、端点授权和传送。MIME 标签或 UI 方法本身不能授权解码。不增加第二份呈现清单。

<a id="selection--类型来源"></a><a id="类型来源"></a>
**类型来源：**

[节点数据类型][doc:sdk.node.node-data-types]是 `id`、`version`、`purpose`、`media_type`、`codec`、`schema` 和 `max_payload_bytes` 字段的唯一权威来源。注册输出端口绑定该类型；归属方描述符再绑定节点路径、端口、表示、交付方式、不透明端点 ID、运行 ID 和图修订。字段见[呈现描述符](#presentation)。IsOS 只选择元数据，不取得负载字节或端点授权。

<a id="selection--表示族"></a><a id="表示族"></a>
**表示族：**

JSON 记录和文本使用 `json` 与 `text`；标记为 `time_series` 的 JSON 时间序列使用 `chart`；JPEG/PNG 使用 `image`；有界 RGB/RGBA/depth 平面使用 `canvas`；标记为 `detections` 的 JSON 检测使用 `overlay`；Opus 或 PCM 音频使用 `audio`。Depth 需要单位，生产者帧契约还须定义无效值语义。检测需要坐标系和图像关联；音频需要采样率和声道语义。这些载荷字段属于生产者契约，IsOS 不从类型名称猜测。

<a id="selection--可用性"></a><a id="可用性"></a>
**可用性：**

当前 IsOS 路由执行输入和 运行／修订检查后返回 503，因为选定 owner 尚未发布已验证公开描述符。精确请求和当前错误见[呈现][doc:interfaces.server.isos.presentation-http-route]。Stop、Restart 与 Apply 会使先前选择失效。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [图部署与进程监督][doc:design.isos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/core/isos</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [图准入与部署生命周期](deployment_cn.md)
  - [IsOS 构建与部署准备](init_cn.md)
  - [日志聚合设计](logs_cn.md)
  - [内置节点发现与外部工作进程托管](node-host_cn.md)
  - [软件包管理器设计](packages_cn.md)
  - [模型控制仿真机器人](robot_cn.md)
  - [工作台设计](workbench_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../../contributing_cn.md#doc-contributing-verify-the-changed-boundary>
[doc:design.isos]: <../isos_cn.md>
[doc:interfaces.server.isos]: <../../../api/server/isos_cn.md>
[doc:interfaces.server.isos.presentation-http-route]: <../../../api/server/isos_cn.md#doc-interfaces-server-isos-presentation-http-route>
[doc:project]: <../../../../README_cn.md>
[doc:sdk.node.node-data-types]: <../../../api/type/descriptors_cn.md#doc-sdk-node-node-data-types>
[doc:sdk.package]: <../../../api/package_cn.md>
[doc:sdk.package.generic-process-contribution]: <../../../api/package/contributions_cn.md#doc-sdk-package-generic-process-contribution>
<!-- doc-links:end -->
