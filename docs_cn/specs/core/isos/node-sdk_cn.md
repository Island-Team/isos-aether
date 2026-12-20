# IsOS 服务器拥有的 UI 节点 SDK

[English][doc:sdk.isos:en] | [图部署与进程监督][doc:design.isos] > IsOS 服务器拥有的 UI 节点 SDK

使用 Rust `isos-node-interface` crate 声明类型化设置、载荷、端口及行为。编译后的声明提供目录条目与运行时构造函数。IsOS 服务器拥有活动节点实例，核验调用方、活动配置档、运行及修订后调用节点。

<a id="选择宿主"></a><a id="choose-the-host"></a>

## 选择宿主

仓库 UI 节点位于 `crates/isos-builtin-nodes/<layer>/<group>/<node>.rs`。源码版和安装版在相同的 IsOS 服务器中运行编译后的声明。其他所属方及已验证外部软件包的支持接口见[执行路径开发指南][doc:develop.node-execution]。

IsOS UI 节点通过标准保存图配置档选择已注册的类型及设置。共享[私有设置配置契约][doc:sdk.node.private-settings]和 `island_node_sdk::private_settings` 提供可复用的配置表示、编码、解码与声明校验机制。IsOS 服务端 UI 节点运行时支持须单独完成归属方资格验证。UI 事件节点使用 `implementation.kind: "built_in"`、`interface: "isos.ui.node.v1"` 及 `version: "1"`。展示扩展使用 ID `isos.ui.component`、版本 `1`、种类 `presentation`。其 `config` 包含受支持的组件和事件。元数据选择已安装的工作台组件，事件能否到达节点由服务器准入决定。

| 组件 | 事件 | 所属服务器路径 |
| --- | --- | --- |
| `button` | `activate` | [按钮激活][doc:interfaces.server.isos.node-events] |
| `text_speak` | `submit` | [输入提交][doc:interfaces.server.isos.text-input] |

浏览器渲染组件并提交类型化请求。Rust 节点使用准入的事件构建发布。跨所属方投递使用精确的已应用路由及接收方的准入规则。浏览器不能指定自定义路由或授权。

<a id="运行单文件示例"></a><a id="run-the-single-file-example"></a><a id="doc-sdk-isos-run-the-single-file-example"></a>

## 运行单文件示例

[单文件示例](../../../../crates/isos-node-interface/examples/isos_single_file.rs)声明缩放设置，处理类型化输入 `sample` 并发布 `scaled`。在仓库根目录运行。

```sh
cargo run -p isos-node-interface --example isos_single_file -- local
cargo run -p isos-node-interface --example isos_single_file -- inspect
cargo run -p isos-node-interface --example isos_single_file -- export data/test/isos-sdk-example/inventory
```

本地执行打印缩放后的值。检查及导出验证声明，无需实例化已部署的图节点。导出向选定目录写入确定性的清单。

<a id="declare-one-node"></a>

## 声明一个节点

设置、载荷模型、端口和回调位于同一个节点叶文件。`settings!` 和 `payload!` 生成严格 Serde 模型及闭合对象模式。`Node::metadata()` 提供版本身份和位置。`Node::declare(&mut Setup)` 声明端口且不获取资源。`isos_node_interface::compile::<N>()` 同时编译声明及构造函数。

为每个端口声明版本化数据类型与编码字节上限。`Setup::input::<P>` 及 `output::<P>` 绑定类型化端口。沿用已准入路由的载体及协议设置。

`Node::create` 接收已准入设置及 `Runtime`。所属方调用 `start`，准入事件或输入，并调用 `stop` 释放资源。检查阶段不执行设备、网络或模型 I/O。将回调失败及未确认的清理结果报告给运行时。

<a id="add-a-repository-built-in"></a>

## 添加仓库内置节点

将节点叶文件放在 `crates/isos-builtin-nodes/` 下声明的层及组中。确定性的构建发现生成模块接线和注册表。复杂节点的实现模块放在 `<node>/` 目录中。共享模块使用 `<group>/<group>.rs` 或 `<layer>/<layer>.rs`。手写根模块包含对应的生成模块列表。新增渲染行为还需要构建相应的工作台组件。

<a id="verify-and-deliver"></a>

## 验证与交付

在源码构建及安装产品中 Apply 同一份保存图配置档。通过工作台验证已注册事件、无效数据、过期运行及修订、回调失败及 Stop。确认发布符合声明的输出并经过已准入路由。在每个接收所属方核验 Stop。本地证据见[贡献指南][doc:contributing.verify-the-changed-boundary]。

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

当前 IsOS 路由执行输入和 运行／修订检查后返回 503，因为选定 owner 尚未发布已验证公开描述符。精确请求和当前错误见呈现。Stop、Restart 与 Apply 会使先前选择失效。

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../../contributing_cn.md#doc-contributing-verify-the-changed-boundary>
[doc:design.isos]: <../isos_cn.md>
[doc:develop.node-execution]: <../../../develop/node-execution_cn.md>
[doc:interfaces.server.isos.node-events]: <../../../api/server/isos_cn.md#doc-interfaces-server-isos-node-events>
[doc:interfaces.server.isos.presentation-http-route]: <../../../api/server/isos_cn.md#doc-interfaces-server-isos-presentation-http-route>
[doc:interfaces.server.isos.text-input]: <../../../api/server/isos_cn.md#doc-interfaces-server-isos-text-input>
[doc:sdk.isos:en]: <../../../../docs/specs/core/isos/node-sdk.md>
[doc:sdk.node.node-data-types]: <../../../api/type/descriptors_cn.md#doc-sdk-node-node-data-types>
[doc:sdk.node.private-settings]: <../../../api/node/declaration_cn.md#doc-sdk-node-private-settings>
<!-- doc-links:end -->
