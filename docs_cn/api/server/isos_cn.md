# IsOS 服务端接口

本页定义 HTTP 与 WebSocket 客户端接口、私有管理器 IPC，以及共享的归属方配置、交接、日志与 Stop 交换。[节点目录][doc:nodes.isos]拥有端口和载荷契约；[SDK][doc:sdk.isos]说明内置 Rust 集成。下列各线协议独立版本化。

<a id="http"></a><a id="http--本地-http-路由"></a>

## 本地 HTTP 路由

<a id="http_catalog"></a><a id="http_catalog--目录-http-api"></a><a id="doc-interfaces-server-isos-catalog-http-api"></a>

## 目录 HTTP API

[English][doc:interfaces.server.isos.catalog-http-api:en] · [封套](isos_cn.md#http_envelope) · [图][doc:nodes.isos]

目录路由公开注册节点类型、选中类型、节点选项及节点集预览。结果来自经过验证的通用 `node_contributions` 和选中所有者目录；软件包 ID 不改变解析或优先级。所有路由都需要回环 Host/Origin 准入。

贡献类型的目录条目包含其精确的 `package` `{id, version}`。不同已安装发行版贡献相同类型 ID 和位置时，目录中可以出现多个条目。启动 profile 将贡献节点目录限制为其选中软件包版本；共享安装清单仍独立。图实例通过顶层 `package` 锁定选定一个定义；选择器、设置和边准入使用相同身份。未锁定或锁定不匹配的贡献实例会被拒绝，不会随意分配给某个发行版。当前 EOS 运行时注册表以类型 ID 为键；若同一个归属方的图选中两个贡献相同 EOS 类型 ID 的发行版，Apply 会拒绝该图。

| 路由 | 结果 | 状态影响 |
| --- | --- | --- |
| `GET /api/isos/v1/catalog/node-types` | 注册类型及可用性。 | 无。 |
| `GET /api/isos/v1/catalog/node-types/selected` | 已应用图引用的类型。 | 无。 |
| `GET /api/isos/v1/catalog/node-options` | 当前保存图的设置选项与归属方选择项。 | 无。 |
| `POST /api/isos/v1/catalog/node-options` | 所提供草稿的声明设置、稳定资源 ID 及 EOS/EI 归属方上下文选择项。 | 无。 |
| `GET /api/isos/v1/catalog/node-sets` | 经过验证的声明节点集。 | 无。 |
| `POST /api/isos/v1/catalog/node-sets/preview` | 候选图组合；不发布。 | 无。 |

节点集预览保留已有节点。新增节点的路径或 EOS 硬件实例 ID 已被占用时，IsOS 为新增实例选择首个空闲的 `_2`、`_3` 等后缀，并将节点集内的引用改写为最终路径。响应的 `added_paths` 返回最终路径。预览仍验证完整候选图；不支持的所有者类型、适配器、路由和混合执行模式会被拒绝，也不会修复已有的无效节点。预览被拒绝时返回带有有界原因的 `node_set_preview_rejected`，而不是含糊的验证错误。

需要正文的请求使用 `schema_version:"0.1.0"`。格式错误的模式返回 400；未知精确锁定、类型、资源或所有者返回有界准入诊断。过期草稿修订返回 409。字段身份与验证细节见[图][doc:sdk.node.saved-node-instance]、[选项][doc:sdk.node.settings-and-selectors]和[资源][doc:sdk.package.generic-package-resources]。

对于软件包相机，node-options 还从该准确版本且经过验证的软件包相机节点集配置提供 `adapter.settings.service_instance` 和 `adapter.settings.device_id` 选项。服务列表不固定为 RoboCasa。只有所选部署的服务配置和本机前提条件通过验证时，服务选项才可用；这不代表进程实时健康。不可用选项区分 `package_service_config_invalid`、`package_service_requirement_missing`、`package_service_requirement_invalid` 和 `package_service_undeclared`。原因指出声明的配置字段，不暴露私有路径或值。选择服务会清除原设备选择；选择设备会应用其声明的坐标系与适配器配置，并保留所选软件包锁定（包括 `source`）。新添加的相机没有隐式设备。已选值若不在经过验证的软件包中，仍显示为不可用；Apply 和 Run 会拒绝未声明的相机来源。

归属方选择项分组保留 `node_path`、`setting`、草稿的 `selected` 值，以及带可用性和原因字段的有界 `options`。目录 sidecar 选择在每次请求中对每个精确软件包版本锁定只验证一次；当 EOS 或 EI 在草稿中不提供选择器时，跳过该归属方的选项预览。必要的归属方预览仍验证当前草稿。IsOS 在返回前检查归属范围和分组身份。工作台把响应绑定到当前草稿；归属方请求失败时，选择器保持不可用。草稿类型目录与选项使用同一批本地选定的 EOS/EI setup 适配器，即使持久化归属方仍运行较旧的已准入世代。预览可能过期，因此 Apply 会向实时归属方重新验证；被拒绝的 Apply 无法启动该草稿。

图 `0.2.1` 的适配器节点会收到 `adapter.type` 选项组，按精确软件包版本与设备类别过滤。内置已编译族与已验证可加载族均可选择；不可用实现保留可见并附原因。软件包相机的服务／设备选项仍要求有效服务配置及本机依赖。同一请求内的相机节点复用软件包验证与服务依赖检查；下一请求重新检查。

### GET /api/isos/v1/catalog/node-options

基于当前保存图执行与 POST 相同的选项投影。编辑器仍使用 POST 提交草稿。目录或 owner 不可用返回 503，图选择无效返回 422。两种方法均不保存图，也不授予运行权限。

<a id="http_cores"></a><a id="http_cores--core-api-v1"></a><a id="doc-interfaces-server-isos-cores-api-v1"></a>

## Core API v1

[English][doc:interfaces.server.isos.cores-api-v1:en] · [owner 边界](isos_cn.md)

<a id="http_cores--get-apiisosv1coresreadiness"></a>

### GET /api/isos/v1/cores/readiness

返回 `data.cores`、图与 IsOS/UI 配置就绪。它使用选定的软件包和 EI 所有者 stage 目录验证已保存图，包括每个已注册 `isos.<layer>.<name>@v0.2` 节点的位置。它描述选定安装路径与兼容性；实时就绪请查看部署状态和所有者事件。

已启用核心尚无选中生成配置时，返回 `graph_configured: false` 并提示 Apply 保存图。先前已 Apply 的图库文件以新字节保存后，`configuration_diagnostic.code` 为 `pending_apply`，Run 在再次 Apply 前继续受限。若选中的程序在 Apply 后发生变化，`configuration_diagnostic.code` 为 `generated_launch_input_mismatch`，`ready` 为 false，操作提示再次 Apply。无效的选中快照会报告其诊断，不会被误报为未保存的图。已停止但就绪的核心提示运行保存图。存在归属方层却没有对应进程节点时，会明确报告缺少进程。真正空白的图使 EOS 和 EI 均处于未启用状态，不产生错误。

对于仅报告健康的三核心图，EOS owner 的 `ready` 状态与 EI owner 的 `running` 状态都会使 `running: true`。此字段反映部署状态报告的 owner 工作进程；`ready` 字段另行描述已保存配置能否运行。若 owner 失败，部署状态变为 degraded，工作台会在浏览器日志记录受影响 owner 的状态。

<a id="http_cores--get-apiisosv1coressetup-status"></a>

### GET /api/isos/v1/cores/setup-status

返回 `data.ready`、`issues`、`graph_revision`、backend 选项及进程摘要。响应示例：`{"schema_version":"0.1.0","ok":true,"data":{"ready":false,"issues":["selected owner setup is unavailable"],"graph_revision":null,"backends":[],"process":null},"error":null}`。

<a id="http_cores--get-apiisosv1coressetuprolecatalog"></a>

### GET /api/isos/v1/cores/setup/{role}/catalog

返回已保存图对应的选定 EOS 或 EI 归属方 setup 目录，不发布配置。路由只接受 `eos` 或 `ei`；归属方不可用时返回 503。

<a id="http_cores--post-apiisosv1coressetuprolevalidate"></a>

### POST /api/isos/v1/cores/setup/{role}/options

接受 `{schema_version:"0.1.0",graph}`，返回所选 owner 针对草稿的设置选项。仅支持 `eos`、`ei`；未知角色或操作返回 404，缺少图或版本不匹配返回 400，所选 owner 不可用返回 503。预览不发布配置。

### POST /api/isos/v1/cores/setup/{role}/validate

发送当前保存图草稿，例如：

```json
{
  "schema_version": "0.1.0",
  "graph": {
    "version": "0.2.1",
    "requirements": {
      "isos_min_inclusive": "0.2.3",
      "isos_max_exclusive": "0.2.4",
      "packages": {}
    },
    "robots": {
      "robot": {
        "name": "Robot"
      }
    },
    "eos_instances": {
      "primary": {
        "robot_id": "robot"
      }
    },
    "nodes": {}
  },
  "revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
}
```

此空草稿仅展示公开请求形状；选中归属方可能返回图不完整诊断。IsOS 为选中归属方生成投影并传递修订，不发布配置。归属方响应含数字 `schema_version:3`、`ok`、`diagnostics`、`files` 和可选 `identity` 或 `catalog`。

<a id="http_cores--post-apiisosv1coressetuprolerender"></a>

### POST /api/isos/v1/cores/setup/{role}/render

使用与 validate 相同的请求形状，只预览有界相对生成文件，不发布。缺图返回 400，未知 role 或操作返回 404，超时、畸形响应或 setup 身份未声明 `setup_schema_version:3` 返回 503。

`schema_version` 为字符串/—且必须为 `0.1.0`；`role` 是封闭字符串/—，防止选择任意可执行文件；`graph` 为已注册 profile 对象/—；`revision` 是可选 64 位小写 SHA-256 字符串，供已有保存字节围栏的调用者使用。外部 setup wire 使用模式 3 和有界 stdin/stdout；产品版本不代表 setup 兼容。

<a id="http_cores--失败示例与字段契约"></a>
**失败示例与字段契约：**

对于 `POST /api/isos/v1/cores/setup/eos/validate`，以下是结构化失败示例：

```json
{
  "schema_version": "0.1.0",
  "ok": false,
  "data": null,
  "error": {
    "code": "owner_unavailable",
    "message": "required owner is unavailable",
    "details": null,
    "correlation_id": "req-42"
  }
}
```

<a id="http_cores--验证"></a>

### 就绪与事件准入

就绪检查使用准入时选定的 EI 阶段目录。带节点路径的 EI 或 EOS 事件必须指向已保存图中归属该所有者且已获准的节点。同一修订的 Apply 可重新生成缺失的启动输入；后续就绪响应反映新生成的状态。

<a id="http_envelope"></a><a id="http_envelope--本地-http-封套-v1"></a><a id="doc-interfaces-server-isos-local-http-envelope-v1"></a>

## 本地 HTTP 封套 v1

[English][doc:interfaces.server.isos.local-http-envelope-v1:en] · [接口目录][doc:sdk]

<a id="http_envelope--概览"></a>
**概览：**

回环 API 在 `/api/isos/v1/` 下提供八个域。每个处理器返回 JSON 封装。各域页面定义路由载荷；本页定义通用传输规则。API schema 独立于 IsOS 产品、图、包和 owner 协议版本。

<a id="http_envelope--请求准入"></a>

### 请求准入

本页面向 IsOS 回环 API 的实现者。当前监听器绑定 `127.0.0.1`，端口由 `ISOS_HTTP_PORT` 指定（默认 `16000`）。路由执行前，传输层检查 `Host` 是否与配置的回环主机及端口完全一致。提供的 `Origin` 必须是本地 IsOS 来源、配置的 IsosUI 来源或允许的托管 UI 来源。跨站 `sec-fetch-site` 请求缺少 `Origin` 时会被拒绝。当前本地请求不携带归属方 bearer 令牌。

CORS 预检需要 `Origin`；允许的请求方法为 `GET`、`POST`、`PUT`，允许的请求头只有 `Content-Type`。Host、Origin 或预检被拒绝时，在图或运行时变更前返回 403。每条路由仍需验证负载、运行围栏和图权限。[节点事件契约][doc:nodes.isos.ui.input.button-group-interface]给出首个 UI 控制请求。

当预检来自获准的本地或托管 IsosUI 来源且包含 `Access-Control-Request-Private-Network: true` 时，API 返回 `Access-Control-Allow-Private-Network: true`。其他来源不会获得私有网络准入。

<a id="http_envelope--接口"></a>
**接口：**

成功响应含 `schema_version:"0.1.0"`、`ok:true`、域特定 `data` 及 `error:null`。以下为系统路由实现的示例：

```json
{
  "schema_version": "0.1.0",
  "ok": true,
  "data": {
    "api_schema_version": "0.1.0",
    "isos_version": "0.1.0"
  },
  "error": null
}
```

失败响应含 `schema_version:"0.1.0"`、`ok:false`、`data:null` 和结构化错误。以下 `correlation_id` 仅为示例；服务器通常为每次失败生成标识；分配失败时使用下述保留标记。

```json
{
  "schema_version": "0.1.0",
  "ok": false,
  "data": null,
  "error": {
    "code": "invalid_request",
    "message": "invalid request",
    "details": null,
    "correlation_id": "req-42"
  }
}
```

| 字段 | 类型 / 单位 | 用途与验证 |
| --- | --- | --- |
| `schema_version` | 字符串 / 版本 | 必需的 wire 区分字段，必须为 `0.1.0`；产品版本不能替代。 |
| `ok` | 布尔值 / 无 | 仅操作成功时为 true。 |
| `data` | JSON 值或 null / 由域定义 | 域结果；失败时为 null。 |
| `error` | 对象或 null / 无 | 成功时为 null；失败时为结构化错误。 |
| `error.code` | 字符串 / 无 | 稳定的机器可读类别或域诊断。 |
| `error.message` | 字符串 / 无 | 安全的人类可读消息；不可作为协议字段解析。 |
| `error.details` | JSON 值或 null / 由域定义 | 可选的有界诊断；null 表示未提供。 |
| `error.correlation_id` | 字符串 / 无 | 服务器生成的标识，用于关联净化后的日志；保留值 correlation_unavailable 表示分配失败，不提供分组身份。 |

畸形 JSON 和无效输入使用 400，Host/Origin 拒绝使用 403，资源缺失使用 404，版本冲突使用 409，准入失败使用 422，owner 不可用使用 503。域可以返回更具体的稳定 `error.code`；客户端按代码而非消息分支。要求 `schema_version` 的 JSON 写操作在发布前拒绝其他值。声明闭合请求结构的路由会拒绝未知字段；客户端不可假定所有路由的未知字段策略相同。

**关联可用性：** 本地新生成的身份采用[共享索引基础][doc:sdk.foundation]；已有准入的传入 ID 保持不变。诊断身份分配失败时保留真实操作状态／错误，并从诊断事件省略关联字段。必需的 HTTP 字符串使用 `correlation_unavailable`，这是保留的非唯一标记，客户端不得将其作为追踪身份或因果连接。关联失败不能阻塞取消／Stop，日志也不能替代实际命令回执。

内部操作失败的 HTTP 响应和服务器 `http_request_failed` 事件使用同一个 `correlation_id`，方便操作员查找原因，而无需在浏览器暴露内部细节。若 EOS 或 EI 仍持有先前的运行，Run 返回 HTTP 409、`error.code:"run_conflict"`，并在 `/owners/eos` 或 `/owners/ei` 提供诊断；若所有者提供了运行 ID 和修订，该诊断包含有界的 `run_id` 和 `revision` 字符串。确认该运行的 Stop 后再重试。这与图修订冲突使用不同的代码。

<a id="http_envelope--路由"></a>
**路由：**

[版本](isos_cn.md#http_version)、[图](isos_cn.md#http_graph)、[目录](isos_cn.md#http_catalog)、[包](isos_cn.md#http_packages)、[core](isos_cn.md#http_cores)、[运行时](isos_cn.md#http_runtime) 与[呈现](isos_cn.md#http_presentations)定义各自载荷和副作用。[节点事件契约][doc:nodes.isos.ui.input.button-group-interface]定义第八个域。路由器是方法/路径对的真实来源。

<a id="http_graph_pool"></a><a id="http_graph_pool--图库-api-v1"></a><a id="doc-interfaces-server-isos-graph-pool-api-v1"></a>

## 图库 API v1

[English][doc:interfaces.server.isos.graph-pool-api-v1:en] · [活动图 API](isos_cn.md#http_graph)

图库是本地 IsOS 配置目录中的图文件工作区。部署绑定只记录选定的图库名称；图字节仅存在于图库。所有路由使用与图 API 相同的回环 Host 和 Origin 检查。保存已绑定文件会改变其保存修订，因此 Run 前必须通过 `PUT /api/isos/v1/graph` 刷新生成配置。保存不会启动或停止进程。

<a id="http_graph_pool--get-apiisosv1graph-pool"></a>

### GET /api/isos/v1/graph-pool

返回按名称排序的 `data.graphs` 数组，条目包含 `name`、准确字节 SHA-256 `revision` 和 `version`。图库最多接受 128 份草稿。不安全或超大条目会被拒绝。

空图库返回：

```json
{
  "schema_version": "0.1.0",
  "ok": true,
  "data": {
    "graphs": []
  },
  "error": null
}
```

<a id="http_graph_pool--get-apiisosv1graph-poolname"></a>

### GET /api/isos/v1/graph-pool/{name}

返回单份草稿的 `data:{name,revision,graph}`。名称包含 1–48 个 ASCII 字母、数字、连字符或下划线。名称不存在时返回 404。

<a id="http_graph_pool--put-apiisosv1graph-poolname"></a>

### PUT /api/isos/v1/graph-pool/{name}

保存 `0.2.1` 图文件。 保存时按具体节点及适配器引用重新生成[图需求][doc:sdk.node.requirements]，保留已编写的产品范围；同一软件包的不同版本会被拒绝。先从 `GET /api/isos/v1/graph/new` 返回的当前机器人演示图开始；其中有目标文本、组合状态、选定智能体图像、EOS Dispatcher 和自由旁观 Vision，再发送 `{"schema_version":"0.1.0","revision":"","graph":<草稿>}` 创建新名称。替换已有文件时提交 GET 返回的准确修订；编辑器会提示同名保存将替换该文件。修订变化返回 409。编辑期间文件可以不完整；Apply 验证所有保存节点及其注册位置。图的大小上限为 1 MiB。

Web 编辑器从图库打开一个命名文件，并合并经修订检查的归属方选定目录与全局目录，使仅在归属方目录中的节点类型仍显示设置和端口。画布位置和端口镜像通过[图布局 API](#graph-layout)保存；上次打开的图库名称仍保存在浏览器本地。该文件缺失时，编辑器在保存时要求输入新名称。

<a id="graph-layout"></a><a id="doc-interfaces-server-isos-get-apiisosv1graph-poolnamelayout"></a>

### GET /api/isos/v1/graph-pool/{name}/layout

从 config/graph-pool/web-ui-&lt;name&gt;.json 读取视觉布局，与可执行图分开保存。图文件必须存在；名称遵循图库条目的相同校验。返回 `data:{revision,layout}`。revision 是布局文件准确字节的 SHA-256；布局文件不存在时为空字符串。包括 `demo` 在内，缺失布局均返回空映射；已有文件始终从磁盘读取，不回退到打包布局。GET 不创建文件。图不存在返回 404；不安全路径、无效 JSON 或无效已保存布局返回 422。两个布局接口均遵循普通图 API 的 Host、Origin 及身份准入。

布局必需字段为 `schema_version:"0.1.0"`、`positions` 和 `mirrors`，不接受其他根字段。两个映射均以规范节点路径为键：IsOS/EI 为四段，实例化 EOS 为五段。每个映射最多 2048 项；路径最多 512 个 UTF-8 字节，不允许空段、点段或上级目录段。每个位置准确包含有限数值 `x`、`y`，单位为画布坐标，各自范围为 ±1,000,000。每个镜像值为布尔值；缺失时使用编辑器默认值。布局最多 256 KiB。布局条目不授予节点、路由或执行权限。

```json
{
  "revision": "",
  "layout": {
    "schema_version": "0.1.0",
    "positions": {
      "ei/cognition/context/robot": {
        "x": 1750,
        "y": 420
      }
    },
    "mirrors": {}
  }
}
```

### PUT /api/isos/v1/graph-pool/{name}/layout

发送 `{"schema_version":"0.1.0","revision":<布局修订>,"layout":<布局>}`。仅首次写入使用空修订。IsOS 在管理器锁内原子替换布局文件，返回与 GET 相同的数据结构。布局修订过期返回 409，不覆盖原文件。请求模式不支持返回 400；布局无效或路径不安全返回 422；图不存在返回 404。保存布局不改变图字节或修订，无需 Apply，也不会启动、停止或控制硬件。图与布局分别保存；布局写入失败前，图可能已保存成功，客户端应报告失败而非宣称整个保存成功。

<a id="http_graph"></a><a id="http_graph--graph-api-v1"></a><a id="doc-interfaces-server-isos-graph-api-v1"></a>

## Graph API v1

[English][doc:interfaces.server.isos.graph-api-v1:en] · [节点接口][doc:nodes.isos]

IsOS 管理已保存图及其精确字节 SHA-256 修订。所有 `/api/isos/v1/*` 路由都执行回环 Host 与 Origin 准入。JSON 修改使用 `schema_version: "0.1.0"`。成功响应为 `{ "schema_version": "0.1.0", "ok": true, "data": ..., "error": null }`；失败响应设置 `ok: false`，返回稳定错误代码、安全消息及关联 ID。过期修订返回 409，图准入失败返回 422。

`GET /api/isos/v1/graph` 从绑定的图库文件读取 `{pool_name, revision, graph, read_only, diagnostics, warnings, missing_file}`，不修改其字节。文件缺失时返回可编辑的平铺节点起始草稿、空修订及 `missing_file:true`；编辑器必须先以图库名称保存，才能 Apply。`GET /api/isos/v1/graph/new` 每次请求都从所选配置目录的 `graph-pool/demo.nodes.json` 读取当前机器人演示图，不保存、不安装软件包、不启动硬件。仅当演示文件缺失时，才为全新主目录使用编译的初始模板；无法读取、不安全、无效或含冲突标记的文件直接拒绝，不会回退。编辑器的**载入当前节点演示**直接打开命名的 `demo` 图库条目及其磁盘布局；保存时保留图库名称及两个修订检查。

`POST /api/isos/v1/graph/validate` 接受 `{schema_version, graph}`，返回 `{valid, diagnostics}`。`PUT /api/isos/v1/graph` 接受 `{schema_version, pool_name, revision}`，并返回已应用的 `{revision, graph, pool_name, warnings}`。修订必须等于命名图库文件的精确字节摘要。IsOS 验证节点路径、注册的所有者类型、静态连接、软件包锁定及所有者投影，发布生成配置，并把部署绑定到该图库文件。文件缺失返回 404；修订过期返回 409。旧调用方仍可提交 `{schema_version, revision, graph}`；此方式会更新当前绑定的图库文件，编辑器不应使用。

在图库中保存 `demo` 后，Apply 使用返回的修订。下面的摘要仅为示例；调用方从图库 GET 响应复制实际值。

```json
{
  "schema_version": "0.1.0",
  "pool_name": "demo",
  "revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
}
```

`POST /api/isos/v1/graph/connection` 预览一条草稿连接。草稿包含该输入引用后，请求携带 `{schema_version, graph, source, output, target, input}`。`source` 与 `target` 是规范节点路径（IsOS、EI 为四段，EOS 为五段）；`output` 与 `input` 是端口名。响应为包含准确 `source`、`output`、`target`、`input`、路由类别、通道及 QoS 字段的 `{allowed:true, edge}`，或 `{allowed:false, diagnostic}`。预览期间其他必需输入和固定绑定目标可以尚未连接。选定目录不可用时返回 503，API 版本错误返回 400。该读取不保存草稿，Apply 会重新执行完整准入。

当前保存图格式为 `0.2.1`，包含 `robots`、绑定机器人的 `eos_instances` 和 `nodes` 映射。IsOS、EI 节点路径为四段；EOS 路径的第二段为实例 ID。类型 ID 仍为 `<core>.<layer>.<group>.<node>@v0.2`。仓库中的[混合示例](../../../examples/mixed-mujoco.nodes.json)有 10 个节点。它保留机械臂观测和相机视觉路径，但让模拟机械臂控制路径缺少激活源，用于验证不完整链警告；该路径无法向机械臂发送命令。Apply 该示例需要已验证的 `island/mujoco-sim` 软件包及其配置。当前 `/graph/new` 与 CLI 默认使用同一份当前 MuJoCo 机器人演示图。Apply 需要精确验证的软件包及配置；缺少依赖时拒绝，不回退到 mock 硬件。[保留的 mock 控制示例](../../../examples/mock-control.nodes.json)可在全新主目录通过 `isos config init --template mock` 创建。init 不覆盖已有图。混合示例的软件包相机请求 1280×720、30 Hz 和 JPEG 输出，并选择原生服务。配置和 Apply 前，使用 `isos pkg sync --graph /absolute/path/to/graph.nodes.json` 获取图中的精确版本；[软件包同步][doc:packages.sync-exact-graph-pins]定义下载批准和显式登记的源码绑定。混合示例不生成 IsOS 子进程规格。工作进程实时健康通过部署状态读取；图读取仅代表配置。

<a id="ei-eos-projection"></a><a id="doc-interfaces-server-isos-ei-to-eos-projection-compatibility"></a>

### EI 到 EOS 的投影兼容

IsOS 在保存图、EI 投影和 EOS 所有者投影中均保留激活来源 `ei/bridge/output/<id>`。内置转发器与 EOS 入口共同声明该路由；EOS 在 setup、preflight 和 Run 验证同一规范来源。投影只将 EOS 实例路径转为所选所有者的本地路径，不重命名 EI 节点。软件包节点及其他来源仍须具有各自准入的声明与路由。

**依赖不可用：** 已保存且可解析的图即使缺包、包验证失败或所属进程目录不可用，`GET /api/isos/v1/graph` 仍返回 200，保留原始图和精确修订，设置 `read_only:true` 并提供诊断。包故障保留其安全的错误码、包 ID、版本、阶段与图路径；其他目录故障使用 `selected_catalog_unavailable`。目录不可用时 warnings 为空，不推断连线已准入。所选目录接口仍拒绝不可用的目录；验证、Apply 和 Run 保持完整准入检查。

`GET /api/isos/v1/graph/convert?revision=<sha256>` 仅在修订值匹配绑定旧图的原始字节时，返回未保存的 `0.2.1` 草稿。转换声明 `robots` 与 `eos_instances`，将 EOS 节点路径归入对应实例，并保留已注册类型标识和软件包固定版本；身份冲突或不一致会被拒绝。使用相同修订值通过图库 PUT 保存；并发修改返回 409。 工作台可只读打开旧版图库文件并预览相同转换。保存操作检查该文件的修订值，随后应用操作验证并绑定转换后的图。

`POST /api/isos/v1/graph/validate` 除 `valid`、`diagnostics` 和已准入的 `edges` 外还返回 `warnings`。缺少注册的必需输入时，系统在输入指针处给出 `edge_required_input` 警告，并包含目标节点与输入名；图仍然有效且可编辑。已连接边仍须通过完整的类型与路由准入。警告不允许沿断开的路径交付运行时数据。

<a id="http_owners"></a><a id="http_owners--所有者控制投影"></a><a id="doc-interfaces-server-isos-owner-control-projection"></a>

## 所有者控制投影

[English][doc:interfaces.server.isos.owner-control-projection:en] · [HTTP 路由](isos_cn.md) · [EOS 控制契约][doc:interfaces.server.eos.eos-control-admission]

<a id="http_owners--概述"></a>
**概述：**

IsOS 为 Web UI 提供选中 EOS 公共控制桥的有界投影。IsOS 检查活动运行及保存图修订，从已验证图解析桥的环回地址，并且仅转发公共操作。EOS 仍负责命令准入和执行器安全。该路由不能选择任意所有者端点或提供私有授权。

<a id="http_owners--身份验证"></a>
**身份验证：**

调用方必须通过 IsOS 环回 Host 和获准 Origin 检查。请求不携带令牌或所有者秘密。IsOS 只接受运行中、运行 ID 已知、保存图字节匹配且桥进程运行中的部署。所有者桥另行执行自身准入。

<a id="http_owners--接口"></a>
**接口：**

请求和响应使用 JSON。IsOS [封套](isos_cn.md#http_envelope)的 schema 为 `0.1.0`；其中 `data` 是有界 EOS 公共响应，保留 EOS 的 `ok` 和操作字段。请求体最多 20,480 字节，所有者响应最多 65,536 字节。操作只能是 `discover`、`status`、`health`、`observe`、`time`、`result`、`primitive`、`primitive_typed` 或 `manual`。顶层 `grant`、`token` 和 `endpoint` 字段会被拒绝。操作专属字段与验证由 [EOS 控制契约][doc:interfaces.server.eos.eos-control-admission]定义。

<a id="http_owners--路由"></a>
**路由：**

<a id="http_owners--post-apiisosv1ownerseoscontrol"></a>

### POST /api/isos/v1/owners/eos/control

IsOS Web UI 发送包含 EOS 公共操作的 JSON 对象。例如 `{"op":"time"}` 在 EOS 接受时返回 `{"schema_version":"0.1.0","ok":true,"data":{"ok":true,"monotonic_ns":123},"error":null}`。状态码 `400` 表示 JSON 格式错误或操作未列出；`403` 表示 Host 或 Origin 被拒绝；`409` 表示图修订过期；`413` 表示请求过大；`422` 表示 EOS 拒绝；`502` 表示所有者响应无效或过大；`503` 表示运行、管理器、端点或桥不可用。失败使用相同封套，例如 `{"schema_version":"0.1.0","ok":false,"data":null,"error":{"code":"owner_bridge_unavailable","message":"EOS bridge is unavailable","details":null,"correlation_id":"req-1"}}`。

<a id="http_packages"></a><a id="http_packages--软件包-http-api"></a><a id="doc-interfaces-server-isos-packages-http-api"></a>

## 软件包 HTTP API

[English][doc:interfaces.server.isos.packages-http-api:en] · [封套](isos_cn.md#http_envelope) · [通用软件包契约][doc:sdk.package]

所有路由要求回环 Host/Origin 准入。请求和响应使用 `schema_version:"0.1.0"`。安装、链接和预览不更改保存的图或活动运行。软件包 ID 是数据，不是解析器开关。

| 方法和路由 | 输入 | 成功 | 失败 |
| --- | --- | --- | --- |
| `GET /api/isos/v1/packages` | 无正文 | 精确锁定和验证状态的 `data.installed` 行。 | 403 Host/Origin；503 存储错误。 |
| `POST /api/isos/v1/packages/preview-download` | 精确 `id`、`version`。 | 选定工件的 URL、大小、SHA-256、发布者/来源、信任状态及批准摘要；不下载工件。 | 400 发行版无效或不兼容。 |
| `POST /api/isos/v1/packages/install` | 精确 `id`、`version`、预览返回的 `approval`。 | 已验证收据、路径、更新的清单。 | 400 缺少批准或批准已失效；409 锁定重复；422 契约不支持或工件不安全。 |
| `POST /api/isos/v1/packages/link` | 精确 `id`、`version`、绝对 `path`，可选绝对 `manifest`。 | 已验证链接收据和清单。 | 400 格式错误；409 锁定重复；422 不受支持或载荷变化。 |
| `POST /api/isos/v1/packages/preview-link` | 绝对软件包 `path`，可选 `manifest`。 | `id`、`version`、`ready`、有界 `issues`；不发布。 | 400 格式错误；422 软件包不安全。 |
| `GET /api/isos/v1/packages/config?id=<id>&version=<version>` | 查询参数中的已安装精确锁定。 | `data` 包含此部署和锁定的 `descriptor`、`toml`、解析后的 `values` 与 `revision`。 | 422 描述符或配置缺失、无效。 |
| `POST /api/isos/v1/packages/config/validate` | `schema_version`、精确 `id` 和 `version`，以及 `toml` 或 `values` 二者之一。 | `data.valid` 与有界 `data.diagnostics`；不保存。 | 400 编辑格式错误；422 配置缺失。 |
| `PUT /api/isos/v1/packages/config?id=<id>&version=<version>` | 相同编辑并附当前 `revision`；查询与正文身份须一致。 | 保存后的 `revision` 和 `toml`；配置变更后须在 Run 前 Apply。 | 400 格式错误或身份不匹配；409 修订过期或配置无效。 |

```json
{
  "schema_version": "0.1.0",
  "id": "vendor/sample-a",
  "version": "1.2.3",
  "path": "/absolute/bundle",
  "manifest": "/absolute/bundle/release.json"
}
```

下载预览还包含 `plan`：`packages[]` 记录 `id`、`version`、`installed` 和可选本地 `source`；`download_bytes` 是合计下载字节，`installed_bytes` 和 `peak_bytes` 是字节上界，未知时为 null。`approval` 绑定完整依赖计划及选中资产身份，顶层批准值使用相同计划摘要。安装重新计算计划，在下载或构建前拒绝过期批准。工作台确认前展示依赖数量与磁盘上界。这些客户端字段由 `contract/client/packages.v0.1.0.ts` 定义。

链接成功返回 `{"schema_version":"0.1.0","ok":true,"data":{"verified":true,"source_kind":"local_link"},"error":null}`，另有契约定义的收据和清单字段。缺少必要注册声明的贡献无法通过准入。移除软件包拒绝保存或活动的精确锁定引用。发行包、收据、资源和诊断的字段以[软件包接口][doc:sdk.package]为准。

批准摘要绑定软件包 ID、版本、来源提交与 URL，以及选定工件的 URL、大小和 SHA-256。安装处理器重新获取当前目录元数据，在下载前拒绝已变更字节对应的旧批准。CLI 安装展示相同预览，并要求终端输入 `yes`；脚本使用 `--approve-download <摘要>`。本地源码构建和本地归档是独立的显式路径。

<a id="http_presentations"></a><a id="http_presentations--展示-http-路由"></a><a id="doc-interfaces-server-isos-presentation-http-route"></a>

## 展示 HTTP 路由

本契约面向请求活动图某个输出表示形式的本地客户端。路由已实现，但当前没有归属方注册已验证的公开描述符，因此有效的当前请求返回 503。[数据类型][doc:sdk.isos.generic-output-data-selection]和[描述符][doc:sdk.isos.presentation-descriptor-boundary]契约定义内部选择边界。

<a id="http_presentations--认证与请求"></a>

### 认证与请求

`POST /api/isos/v1/presentations/select` 要求回环 Host/Origin 准入。它接受 `schema_version: "0.1.0"` 的 JSON 主体；未知字段和畸形 JSON 均失败。共享[信封](isos_cn.md#http_envelope)定义错误和关联 ID。

| 字段 | 类型／单位 | 用途与验证 | 缺省值 |
| --- | --- | --- | --- |
| `schema_version` | 字符串／版本 | 必须为 `0.1.0`；数字值以 `unsupported_schema_version` 拒绝。 | 必填。 |
| `node_path` | 字符串／图路径 | 规范的输出归属路径（IsOS、EI 为四段，EOS 为五段）；有界并需验证。 | 必填。 |
| `port` | 字符串／输出端口 ID | 标识一个输出；有界并需验证。 | 必填。 |
| `accept` | 非空数组／渲染方法 | 客户端支持的 `json`、`text`、`chart`、`image`、`canvas`、`overlay` 或 `audio`；顺序表示偏好。 | 必填。 |
| `run_id` | 字符串／运行身份 | 必须匹配活动运行。 | 必填。 |
| `graph_revision` | 字符串／SHA-256 | 必须匹配活动修订。 | 必填。 |

```json
{
  "schema_version": "0.1.0",
  "node_path": "isos/eos_interface/gate/front",
  "port": "preview",
  "accept": [
    "image",
    "canvas"
  ],
  "run_id": "r7-cde",
  "graph_revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
}
```

<a id="http_presentations--当前结果"></a>

### 当前结果

畸形选择返回 400 `invalid_request`；模式版本错误返回 400 `unsupported_schema_version`。过期的运行或修订返回 409 `revision_conflict`。当前请求如果没有注册描述符，则返回 503 `owner_unavailable`：

```json
{
  "schema_version": "0.1.0",
  "ok": false,
  "data": null,
  "error": {
    "code": "owner_unavailable",
    "message": "presentation owner has not registered a public delivery descriptor",
    "details": null,
    "correlation_id": "req-43"
  }
}
```

当前路由不返回成功信封或端点 ID。Stop、Restart 和 Apply 会使先前运行／修订的选择失效。生产者保留字节与端点授权。

[English][doc:interfaces.server.isos.presentation-http-route:en]

<a id="http_runtime"></a><a id="http_runtime--运行时-api-v1"></a><a id="doc-interfaces-server-isos-runtime-api-v1"></a>

## 运行时 API v1

[English][doc:interfaces.server.isos.runtime-api-v1:en] · [停止证明](isos_cn.md#core_dependent_stop) · [日志游标](isos_cn.md#manager_log_cursors)

**IsOS 侧已实现：** IsOS 负责部署命令准入、状态和有界日志读取。所有路由需要回环 Host/Origin 准入。统一 HTTP 封装为 `{schema_version:"0.1.0",ok,data,error}`；错误包含稳定 `code`、安全 `message` 与 `correlation_id`。命令等待管理器响应；没有 owner 证明时，停止结果不得称为已确认。

<a id="http_runtime--get-apiisosv1runtimeprocess-status"></a>

### GET /api/isos/v1/runtime/process-status

每个进程条目包含必需的数字 `restarts`。owner 管理及软件包服务条目在运行内不会自动重启，因此为 `0`；若存在显式计数则保留。软件包图及实时状态流沿用同一客户端契约。

返回管理器状态，包括保存及活动修订、进程状态、run ID 和保留的终态结果。响应形状示例：`{"schema_version":"0.1.0","ok":true,"data":{"state":"stopped","run_id":null,"processes":[],"packages":[]},"error":null}`。`packages` 是精确 `{id,version,path}` 图锁定数组；空数组表示未选择锁定。其他健康字段见[状态契约](isos_cn.md#core_dependent_stop)。

Run 或 Restart 验证磁盘上已安装的软件包文件并启动 owner 时，管理器保持状态查询可响应。这些命令复用已验证的软件包，不重新构建源码包。启动期间返回 `state:"starting"`、`startup_phase`（`checking_source`、`validating_graph` 或 `starting_owners`），以及空的 `run_id` 和 `active_revision`。Stop 对启动设置围栏，完成前状态为 `state:"stopping"`。同一部署的并发只读状态查询共享一个待处理请求。命令完成后，部分启动或不可用的 owner 以 `state:"degraded"` 和进程详情报告。管理器停止或无响应时返回 503。客户端使用 `run_id` 和 `active_revision` 对每次读取设置围栏，并在命令回复后刷新。

Owner 管理的状态增加可选布尔字段 `data_admission_open`（无单位），仅在完整启动后且 Stop 开始前为 true。降级部署中缺失或 false 会关闭 Vision 访问；正常运行的旧部署保持原有行为。Stop 在联系 owner 前持久化关闭标志，失败的 Stop 也不会重新开放数据访问。仅消费者降级时，此字段可保持 true，让独立数据源继续工作。

<a id="http_runtime--get-apiisosv1runtimestatusws"></a>

### GET /api/isos/v1/runtime/status/ws

浏览器将此只读路由升级为 WebSocket。升级时沿用 HTTP API 的回环 Host 和获准 Origin 准入；无需查询参数、客户端消息或凭据。首条事件立即发送。每条 `snapshot` 包含[进程状态](#http_runtime--get-apiisosv1runtimeprocess-status)和[系统健康](#http_version--get-apiisosv1systemhealth)的原始 `data` 形状，不带 HTTP 封装：

```json
{
  "type": "snapshot",
  "sequence": 1,
  "process_status": {
    "schema_version": "0.1.0",
    "state": "stopped",
    "run_id": null,
    "processes": []
  },
  "system_health": {
    "service": "isos",
    "api_schema_version": "0.1.0",
    "state": "ready",
    "owners": []
  }
}
```

IsOS 最多每 200 毫秒探测一次，只有任一投影变化时才发送新事件。`sequence` 是每条连接从一开始的正整数，不是持久游标。投影失败时服务端发送下一序号的 `type:"error"`，其中 `error:{"code":"status_unavailable","unavailable":["process_status"]}`；`unavailable` 数组可包含 `process_status`、`system_health` 或两者。恢复后发送完整快照。每 15 秒发送一次 WebSocket ping。关闭连接即停止探测；客户端重连并使用 HTTP 状态接口回退。快照报告状态，不证明节点图准入、就绪或 Stop 完成。

<a id="http_runtime--post-apiisosv1runtimecontrol"></a>

### POST /api/isos/v1/runtime/control

请求 `{"schema_version":"0.1.0","operation":"stop","revision":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}`。`operation` 是 `run`、`start`、`stop`、`stop_dispatcher` 或 `restart`；对于整个部署操作，`revision` 是可选的准确保存字节 SHA-256 围栏。`stop_dispatcher` 必须提供 `revision`、`eos_instance` 和 `dispatcher`。`eos_instance` 是保存的 EOS 实例 ID；`dispatcher` 是该实例内不带路径前缀的 Dispatcher 节点 ID。例如 `{"schema_version":"0.1.0","operation":"stop_dispatcher","revision":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","eos_instance":"primary","dispatcher":"control"}` 停止该 Dispatcher 的准入及绑定硬件部件。其他操作不得携带两个 Dispatcher 字段。成功 `data` 是管理器操作结果。过期修订返回 409；owner 失败或停止不确定返回结构化故障，不能声称成功。此路由不能绕过 EOS 执行器准入。

<a id="http_runtime--get-apiisosv1runtimelogs"></a>

### GET /api/isos/v1/runtime/logs

通过 `source`、`cursor`、`limit`、`level` 和可选当前运行 `view` 查询有界脱敏 JSONL。请求示例：`GET /api/isos/v1/runtime/logs?source=all&limit=100&level=info`；`data` 含 `lines`、`next_cursor` 和 `rotated`。EOS 和 EI 来源从 IsOS 的持久所有者日志池读取，因此新连接的 UI 可分页读取保留的启动与运行记录。每次至多 200 条与 64 KiB；轮转游标明确报告。当前运行锚点及间隙诊断见[日志游标](isos_cn.md#manager_log_cursors)。

<a id="doc-interfaces-server-isos-managerlogcursors"></a><a id="manager_log_cursors"></a><a id="manager_log_cursors--当前运行日志游标"></a><a id="doc-interfaces-server-isos-logcursors"></a><a id="log_cursors"></a><a id="log_cursors--当前运行日志导航p07-ui-契约"></a><a id="log_cursors--选择与顺序"></a><a id="log_cursors--行错误与上限"></a>

日志 API 读取 IsOS 的管理器 JSONL 及有界的 EOS、EI 所有者日志池，并按时间合并被接受的记录。EOS 和 EI 通过私有套接字提供筛选后的所有者日志页；IsOS 保存选定记录后供 UI 读取。后续游标对客户端不透明，并由 IsOS 签名。它绑定来源过滤、运行身份、文件身份和偏移；伪造令牌会被拒绝。运行变化或文件替换会产生缺口诊断，并从安全边界继续。日志只是观察结果，不是工作进程健康的证明；健康状态应读取部署状态。

**操作进度：** `operation_progress` 事件在工作待完成时描述所选目录检查、节点选项解析、所属进程配置就绪检查、图准备和部署启动。IsOS 发出 INFO `started`，待完成期间每两秒发出仅进入 JSONL 的 flow `waiting` 观察（受配置的细节和采样策略约束），随后发出 INFO `completed` 或 WARN `failed`。可读日志只保留一次开始和终态，不重复写入等待行。可读消息说明阶段和已用时间。只有对应阶段的边界确认成功后才记录完成；错误或取消不能产生成功完成记录。等待只表示操作尚未完成，不表示其依赖健康；目录或就绪检查完成也不代表部署就绪；已完成的就绪检查仍可报告所属进程未就绪。记录不包含凭据或私有路径。

| 进度字段 | JSON 类型／单位 | 含义 |
| --- | --- | --- |
| `fields.stage` | 字符串／— | `selected_catalog`、`node_options`、`readiness`、`graph_preparation`、`launch_selection`、`package_services`、`isos_workers`，或所属进程键（`ei`、`eos`、`eos-<instance-id>`）。 |
| `fields.status` | 字符串／— | `started`、`waiting`、`completed` 或 `failed`。 |
| `fields.elapsed_ms` | 非负整数／ms | 通过管理器单调时钟测得的已用时间。 |

已完成阶段的 `deployment_run_stage` 耗时事件继续与操作进度并存，其现有字段和含义不变。全部选定所属进程和 IsOS 工作进程启动，且 `pending:false` 回执持久化后，INFO `deployment_run_ready` 使用空 `fields` 和正常运行 ID 上下文记录 “Deployment running: all selected owners and services are ready”；它标识 Run 边界成功，不是 Stop 证明。

**Run 耗时：** IsOS 将已完成测量的阶段作为 INFO `deployment_run_stage` 事件写入部署管理器日志。`fields.stage` 是无单位字符串，取值为 `graph_preparation`、`launch_selection`、`package_services` 或所属进程键（`ei`、`eos`、`eos-<instance-id>`）；`fields.elapsed_ms` 是非负整数，表示通过管理器单调时钟测得的毫秒耗时。必需布尔值 `fields.ok` 表示该测量阶段是否成功。这些字段仅用于诊断，不是就绪或 Stop 证明；缺少某阶段记录不能证明该阶段已完成。`graph_preparation` 包括图验证、渲染及生成记录检查；`launch_selection` 包括最终软件包选择及启动请求准备；`package_services` 包括所选软件包服务启动；所属进程键测量对应所属进程的 Run 交互。比较这些记录可定位缓慢 Run 的耗时来源。

在空闲的 `manager_session` 日志视图中，即使保留的 EOS、EI 日志池记录的 `run_id` 与当前管理器会话 ID 不同，IsOS 仍将它们返回。IsOS 自己的记录继续受当前管理器会话约束。选定部署运行后，`deployment_run` 视图只包含三个来源中精确匹配该运行 ID 的记录。来源或级别筛选均在各自范围内生效；旧所有者记录或可见日志行都不授予运行控制权。

进程状态为 `starting` 时，存在回执则当前日志视图使用回执的运行范围，否则选择当前 `manager_session`。Restart 期间旧回执可保持选中直到 Stop 确认；写入候选的待定回执后改为新的诊断范围。这些启动记录仅用于观察：部署就绪前，运行时 `run_id` 仍为 null。日志范围变化时重置游标；启动之外仍沿用末次准入运行的历史选择。`GET /api/isos/v1/runtime/logs?view=current` 在任何运行准入前选择 `manager_session`，此后选择 `deployment_run`。末次准入运行在 Stop 和管理器重启后仍保持选中，直到另一运行准入。管理器锚点选择保留的首条启动前软件包或 Apply 故障；仅验证产生的故障不合格。部署锚点按 IsOS 接收序号跨来源选择保留的首条就绪或故障事件。待定锚点的 `event` 为 null，可用进度记录仍可出现在 `lines` 中；不可用锚点报告 `log_anchor_unavailable`。找到锚点后，详情筛选不改变它，`lines` 位于它之后。筛选后空页若推进游标且没有诊断，只表示没有匹配详情，并非记录丢失。

| UI 输入或所有者字段 | JSON 类型／单位 | UI 校验与用途 |
| --- | --- | --- |
| `view` | 固定 `current`／— | 当前运行导航必需；其他值由 IsOS 报错。 |
| `source`、`level` | 来源 ID 或 `all`；级别枚举／— | 默认 `all` 和 `info`；仅筛选详情，不能用于选锚点。 |
| `node_path` | 规范保存图节点 JSON Pointer／— | 可选精确筛选，最多 512 UTF-8 字节；请求前拒绝错误或成员指针。拒绝时在 `/query/node_path` 返回 HTTP 400 `log_node_path_invalid`。 |
| `correlation_id` | ASCII ID／— | 可选身份筛选，1–64 个字母、数字、`_` 或 `-`。规范 foundation ID 匹配自身与完整段后代；旧 ID 仍精确匹配。不是自由文本搜索。拒绝时在 `/query/correlation_id` 返回 HTTP 400 `log_correlation_id_invalid`。 |
| `limit` | 整数／事件 | 默认 100，范围 1–200；请求前限制 UI 输入。 |
| `cursor`、`next_cursor` | 不透明 ASCII 字符串／位置 | 输入游标最多 512 字节；保持相同查询并原样传回返回值。不解析，也不跨运行保存；筛选变化时重置。复用筛选不匹配的游标时返回 HTTP 400 `log_cursor_filter_mismatch`，路径为 `/query/cursor`；损坏或伪造的游标在同一路径返回 `log_cursor_invalid`。固定诊断不回显令牌或筛选值。 |
| `scope` | 对象 `{kind,run_id,active_revision}`／— | 必需；`kind` 为 `manager_session` 或 `deployment_run`，ID 为 1–64 ASCII 字节，活动修订为摘要或 null。身份选择日志历史，不代表实时健康。 |
| `process-status.run_id`、`run_id_state` | 字符串或 null；枚举／运行身份 | `run_id_state` 为 `none`、`known` 或 `unavailable`；仅 known 有 1–64 ASCII 字节的末次准入运行 ID。none 允许管理器范围；unavailable 阻止当前运行声明。 |
| `anchor` | 对象 `{kind,state,event}`／— | 必需；待定／不可用的 event 为 null，找到时是完整脱敏日志事件。固定显示于全部筛选器上方。 |
| `lines`、`rotated` | 事件数组；布尔值／— | 至多 `limit` 条同范围且严格晚于锚点的事件；仅 `rotated` 不代表丢失。 |
| `diagnostics` | `{code,count}` 数组／丢失事件 | code 为 `log_run_changed`、`log_cursor_expired`、`log_collector_gap` 或 `log_anchor_unavailable`；count 为非负整数或未知时 null。丢失或运行改变要显示持续可访问的提示。 |

IsOS 在启动子进程前发布新运行范围。`/run_id` 上的 HTTP 500 `log_scope_publish_failed` 表示范围发布不确定，不能据此认定旧运行仍为当前运行。选择运行前重新读取进程状态和 `view=current`；该错误不证明子进程就绪。

**索引操作追踪：** 现有 `correlation_id` 筛选接受[规范 foundation 作用域][doc:sdk.foundation]，返回所选来源／Run 中该作用域及其后代。例如查询 `id1_0123456789abcdef0123456789abcdef_1` 可包含 `_1_2`，但不包含同级 `_10` 或其他 root。匹配比较解析后的完整段，不使用原始字符串前缀。未知／格式错误的候选身份不能扩大作用域，非规范旧查询仍精确匹配。游标继续绑定原查询／筛选，切换作用域需要新游标。HTTP 标记 `correlation_unavailable` 不是追踪作用域。

### POST /api/isos/v1/runtime/logs/browser

通过部署日志写入器将 UI 诊断尽力持久化到所选根数据目录。请求为 `{schema_version:"0.1.0",entries:[{timestamp,level,event_code,message}]}`。每批 1–16 条、最多 32 KiB；时间戳为以 `Z` 结尾的 RFC3339 UTC，消息为不含控制字符的 1–2048 UTF-8 字节，事件码为 1–64 个小写字母、数字或下划线，级别使用统一五级。未知字段或无效批次返回 400，正文过大返回 413，进程内总计每秒 64 条上限返回 429。使用统一 Host/Origin 检查；成功返回 `data.accepted`，存储失败返回 500。

IsOS 填入来源 `isos.ui.browser@aether-v0.2.3`、接收时间及当前服务端范围；浏览器不能指定 owner 或运行权限。客户端时间保存在 `fields.client_timestamp`。持久化前应用所配置的严重性下限。符合条件的运行状态记录进入可读 `isos.log`，JSONL 细节遵循共享策略。合法且被接受的批次可能包含被策略过滤的记录。UI 日志不能证明就绪或 Stop。浏览器每秒批量发送，保留有界本地缓冲；失败批次丢弃，不重放且不递归产生日志。

### GET /api/isos/v1/runtime/logs/ws

浏览器将此只读路由升级为 WebSocket，以跟踪当前运行日志。路由接受与当前日志读取相同的 `source`、`level`、`node_path`、`correlation_id`、`cursor` 和 `limit` 查询字段。`page` 消息包含与 HTTP `data` 字段相同的当前日志页，包括不透明的 `next_cursor`、范围、锚点和缺口诊断。服务端推进游标，在日志行、范围或锚点变化时发送页面；最多每 200 毫秒检查一次，每 15 秒发送一次 ping。失败时发送 `{"type":"error","status":503,"error":{"code":"log_scope_unavailable"}}`。连接升级沿用回环 Host 和获准 Origin 准入。日志面板隐藏时客户端关闭连接，重连时从最后一个游标继续。HTTP 仍用于有界历史读取和不支持 WebSocket 的环境。

`schema_version` 为字符串/—，变更时必须为 `0.1.0`；`operation` 为字符串/—且必填；整个部署控制的 `revision` 为可选字符串/SHA-256，`stop_dispatcher` 则必填；`eos_instance` 和 `dispatcher` 仅在 `stop_dispatcher` 时必填；`cursor` 为不透明字符串/—，客户端不解析；`level` 为五种共享严重级别之一。这些字段区分保存编辑与活动运行，并限制日志读取。停止、就绪及错误可通过管理器结果和部署事件流观察。

<a id="http_runtime--失败示例与字段契约"></a>
**失败示例与字段契约：**

对于 `POST /api/isos/v1/runtime/control`，以下是结构化失败示例：

```json
{
  "schema_version": "0.1.0",
  "ok": false,
  "data": null,
  "error": {
    "code": "invalid_request",
    "message": "operation must be run, start, stop, stop_dispatcher, or restart",
    "details": null,
    "correlation_id": "req-42"
  }
}
```

`operation` 必须是 `run`、`start`、`stop`、`stop_dispatcher` 或 `restart`；`run` 与 `start` 选择同一管理器启动操作。`revision` 是精确已保存字节栅栏，在局部 Dispatcher Stop 时必填。`cursor` 不透明，`limit` 是有上限的记录数。控制成功响应将管理器操作数据放入共享封装。示例中的关联 ID 在每次失败时生成；通用封装字段和状态映射见 [HTTP](isos_cn.md#http_envelope)。

<a id="http_version"></a><a id="http_version--版本与健康-api"></a><a id="doc-interfaces-server-isos-version-and-health-api"></a>

## 版本与健康 API

[English][doc:interfaces.server.isos.version-and-health-api:en]

**IsOS 侧已实现：** IsOS 负责本地兼容身份和所有者连接概况。三个路由都需要回环 Host/Origin 准入，使用共享 schema-0.1.0 结构化 HTTP 封装，且均不启动其他 core。

### GET /api/isos/v1/system/ui-config

在统一信封中返回所选 `default_interface`、`locale`、解析后的 `api_origin` 和 `poll_interval_ms`。Web 与终端客户端通过此只读接口获取配置，无需读取部署文件。使用统一 Host/Origin 检查；本地配置无效返回 500。

<a id="http_version--get-apiisosv1systemversion"></a>

### GET /api/isos/v1/system/version

返回独立的 API schema、IsOS 包版本及内置的本地版本支持映射。响应示例：`{"schema_version":"0.1.0","ok":true,"data":{"api_schema_version":"0.1.0","isos_version":"0.2.3","version_support":{"schema":"isos.version-support@v2","product_version":"0.2.3","target_graph_format":"0.2.1","isos_http_schema":"0.1.0","package_contract":"isos.package@v1","package_schema":"0.2.3"}},"error":null}`。版本映射由 `contract/version-support.toml` 编入程序，不访问 GitHub。软件包清单和精确发行元数据由 IsOS 软件包管理器提供，不来自此构建映射。客户端拒绝不支持的 `api_schema_version`；产品版本不能替代通信契约兼容检查。Host/Origin 被拒绝时返回安全的结构化 403 错误。

| 字段 | 类型／单位 | 用途与验证 | 缺省／默认 |
| --- | --- | --- | --- |
| `api_schema_version` | 字符串／契约版本 | 当前 IsOS HTTP 封装 schema，精确为 `0.1.0`。 | 必需。 |
| `isos_version` | 字符串／产品 SemVer | 已安装的 IsOS 源包版本；与 HTTP 独立。 | 必需。 |
| `version_support.schema` | 字符串／身份 | 内置映射契约，`isos.version-support@v2`。 | 必需。 |
| `version_support.product_version` | 字符串／产品 SemVer | 必须与编译的 IsOS 包版本一致。 | 必需。 |
| `version_support.target_graph_format` | 字符串／图格式 | 此构建的目标保存图格式，`0.2.1`。 | 必需。 |
| `version_support.isos_http_schema` | 字符串／契约版本 | 必须与响应的 HTTP schema 一致。 | 必需。 |
| `version_support.package_contract`、`.package_schema` | 字符串／软件包契约 | 当前软件包读取器接受的精确清单身份与 schema。 | 必需。 |

<a id="http_version--失败示例与字段契约"></a>
**失败示例与字段契约：**

对于 `GET /api/isos/v1/system/version`，以下是结构化失败示例：

```json
{
  "schema_version": "0.1.0",
  "ok": false,
  "data": null,
  "error": {
    "code": "unauthorized",
    "message": "unauthorized",
    "details": null,
    "correlation_id": "req-42"
  }
}
```

此路由无请求体或查询字段。示例中的关联 ID 在每次失败时生成；通用封装字段和状态映射见 [HTTP](isos_cn.md#http_envelope)。

<a id="http_version--get-apiisosv1systemhealth"></a>

### GET /api/isos/v1/system/health

返回 IsOS 的 `state:"ready"` 和 EOS、EI 的有界 `owners` 数组。每个可用条目包含来自所有者私有 `GET /v1/health` 的 `core`、`state`，以及可为 null 的 `run_id` 和 `revision`；不可用条目包含 `core`、`state:"unavailable"` 和原因。空闲所有者的运行身份为 null。IsOS 在请求目录或其他内部配置前公布已选所有者的身份。这一快速概况不代表部署就绪或 Stop 证明；带运行身份约束的状态应查看运行时进程状态。Owner 探测并发执行，结果保持稳定顺序，每次探测超时为 500 ms。缓慢或缺失的所有者显示为不可用，IsOS HTTP 服务仍保持响应。

<a id="manager_protocol"></a><a id="manager_protocol--管理器-ipc-v1"></a><a id="doc-interfaces-server-isos-manager-ipc-v1"></a>

## 管理器 IPC v1

[English][doc:interfaces.server.isos.manager-ipc-v1:en] · [边界索引](isos_cn.md) · [运行时 HTTP](isos_cn.md#http_runtime)

<a id="manager_protocol--概览"></a>
**概览：**

IsOS CLI 和回环 HTTP 服务器通过 owner 专用 Unix socket 调用 IsOS 管理器。此 wire 为 `isos.manager@v1`，独立于 HTTP schema、图版本和 owner setup。管理器串行化部署写操作。

启动和重启先验证已保存的 `0.2.1` 图及其精确字节修订，再准备启动计划；当前归属方读取器接收独立版本化的 `0.2.1` 本地投影。部署计划始终使用受管理的准入流程，包括控制授权和 owner 就绪检查。

<a id="manager_protocol--身份验证与传输"></a>

### 身份验证与传输

Socket 检查同 UID 对端身份。一个请求是一行有大小限制和截止时间的 JSON 对象；过大、畸形、超时或未知操作在分派前失败。私有 socket 不得投射为浏览器端点。

管理器最多接纳 16 个未完整发送请求的客户端，每个连接的总接收截止时间为两秒，请求上限为 2,000,000 字节（包括换行）。独立读取线程将最多 16 个完整请求排队交给串行分派，因此空闲或部分请求不会阻止接收另一客户端的状态或 Stop 请求。完整请求的排队等待不消耗接收截止时间。超出容量的连接或请求直接关闭，不执行分派。回复的总写入截止时间为两秒。这些传输边界不会缩短已分派生命周期操作自身的截止时间，也不构成 Stop 结果证明。

<a id="manager_protocol--接口"></a>
**接口：**

请求包含 `schema_version:"0.1.0"`、snake-case `op` 和该操作的专属 `payload`。类型化载荷中的额外字段会被拒绝。停止请求示例：

```json
{
  "schema_version": "0.1.0",
  "op": "deployment_stop",
  "payload": {
    "deployment": "default",
    "revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
  }
}
```

响应包含 `schema_version:"0.1.0"`、`ok`、操作特定 `data`，以及可选 `error`（稳定 `code`、安全 `message` 和 `correlation_id`）。错误示例：

```json
{
  "schema_version": "0.1.0",
  "ok": false,
  "data": null,
  "error": {
    "code": "revision_conflict",
    "message": "request conflicts with current state",
    "correlation_id": "req-42"
  }
}
```

| 字段 | 类型 / 单位 | 用途与验证 |
| --- | --- | --- |
| `schema_version` | 字符串 / 版本 | 必须为 `0.1.0`。 |
| `op` | 闭合 snake-case 字符串 / 无 | 选择一个操作和载荷类型；未知值拒绝。 |
| `payload.deployment` | slug 字符串 / 无 | 选择管理器拥有的部署；部署和追加日志操作必需。 |
| `payload.revision` | 可选字符串 / SHA-256 | 部署写操作的精确已保存字节栅栏；省略表示接受当前版本。 |
| `payload.service_id` | 字符串 / 无 | 仅服务目标和服务日志操作必需。 |
| `payload.cursor` | 可选不透明字符串 / 无 | 服务日志续读；客户端不解码。 |
| `payload.limit` | 可选无符号整数 / 条记录 | 限制服务日志读取。 |

<a id="manager_protocol--操作"></a>

### 操作

无载荷操作：`manager_identity`、`manager_shutdown`、`services_list`、`services_validate`、`services_status`。部署操作：`deployment_start`、`deployment_restart`、`deployment_stop` 使用 `deployment` 和可选 `revision`；`deployment_status`、`deployment_active_packages` 仅使用 `deployment`。服务写操作 `services_start`、`services_stop`、`services_restart` 使用 `service_id`；`services_logs` 增加可选 `cursor` 和 `limit`。在 `deployment_stop` 中添加 `service_id` 等跨操作字段无效。停止只在 owner 证明后确认；见[依赖停止](isos_cn.md#core_dependent_stop)。

`deployment_stop_dispatcher` 必须提供 `deployment`、精确活动 `revision`、`eos_instance` ID 和 `dispatcher` 节点 ID。管理器验证已保存图在所选 EOS 实例中包含该 Dispatcher，并将本地身份 `eos/dispatcher/parts/<dispatcher>` 转发给该 EOS 所有者。它返回所有者的局部 Stop 结果，不停止其他 EOS 所有者。

<a id="core"></a><a id="core--核心归属方契约"></a>

## 核心归属方契约

这些页面供接受 IsOS 已准入节点的核心使用。核心拥有执行、生命周期适配器、健康状态和物理安全；IsOS 在交接前验证精确软件包字节、注册位置和运行围栏。以下交换承载有界身份与结果，不承载软件包特有场景或设备语义。

**[设置](isos_cn.md#core_setup)：** 告知核心就绪前必须读取哪个已验证图和配置。

**[交接](isos_cn.md#core_handoff)：** 将声明的进程、可执行文件、资源、归属方、运行 ID 和修订绑定到一次归属方接受。

**[事件](isos_cn.md#core_events)：** 将归属方状态报告给 IsOS，并携带足够身份以拒绝过期观察。

**[控制授权](isos_cn.md#core_control_grants)：** 传递归属方范围内的控制许可；图边本身不能授予驱动权。

**[依赖停止](isos_cn.md#core_dependent_stop)：** 要求终止证据，IsOS 才会将停止视为完成或允许替换。

私有管理器 IPC 和服务配置位于[开发](isos_cn.md)。

[English][doc:interfaces.server.isos:en]

<a id="core_control_grants"></a><a id="core_control_grants--控制授权边界"></a><a id="doc-interfaces-server-isos-control-grant-boundary"></a>

## 控制授权边界

[English][doc:interfaces.server.isos.control-grant-boundary:en] · [设计][doc:design.isos]

已实现的 IsOS 授权包由每次运行的私有文件组成。两个控制授权文件是随机且互不相同的秘密，仅通过保留的所有者环境路径交付。私有 `verifier.json` 具有下列精确字段。IsOS 检查仅所有者可用的目录/文件权限、无符号链接祖先、选中运行与修订及授权摘要。停止和替换撤销这些文件。EOS 负责执行器命令准入；软件包贡献不能建立另一条路径。

| `verifier.json` 字段 | 类型 / 单位 | 用途与验证 | 缺省值 |
| --- | --- | --- | --- |
| `schema_version` | 整数 / 版本 | 当前私有验证文件值 `1`。 | 必填。 |
| `run_id` | 字符串 / 运行身份 | 精确授权包代次。 | 必填。 |
| `active_revision` | 小写 64 位十六进制 / SHA-256 | 绑定保存的图字节。 | 必填。 |
| `operator_control_sha256` | 小写 64 位十六进制 / 授权字节 | 第二份私有授权的摘要。 | 必填。 |

<a id="core_dependent_stop"></a><a id="core_dependent_stop--依赖停止契约"></a><a id="doc-interfaces-server-isos-dependent-stop-contract"></a>

## 依赖停止契约

[English][doc:interfaces.server.isos.dependent-stop-contract:en] · [设计][doc:design.isos]

当前 IsOS 从选中的所有者管道读取严格且以换行结束的终止停止收据。收据使用模式 `1`。IsOS 将收据绑定到选中 `run_id`、所有者 PID、活动修订、已准入的包进程节点及预期部分。所有者证明其后代和物理停止；IsOS 独立证明自己的直接进程组退出。证明缺失、格式错误、过期、延迟或矛盾时产生 `unknown`。

| 收据字段 | 类型 / 单位 | 用途与验证 | 缺省值 |
| --- | --- | --- | --- |
| `schema_version`, `type` | 整数 `1`；字符串 `eos_terminal_stop` / 身份 | 当前精确接受的所有者收据格式。 | 必填。 |
| `run_id`, `active_revision` | 字符串 / 运行与 SHA-256 | 必须匹配选中运行和图修订。 | 必填。 |
| `eos_pid`, `backend_node` | 整数；图路径 / 所有者与节点 | 必须匹配已准入所有者进程及后端节点。 | 必填。 |
| `backend_pid`, `backend_pgid` | 整数或 null / 进程 ID | 绑定已准入后代进程组。 | 字段必填；值可为 null。 |
| `generation_id`, `stop_epoch` | 字符串或 null / 所有者代次 | 所有者提供的停止关联。 | 字段必填；值可为 null。 |
| `admission_closed`, `backend_group_drained`, `backend_reaped`, `sockets_removed` | 布尔值 / 停止事实 | 报告 `stopped` 前检查所有必需事实。 | 必填。 |
| `parts` | 数组 / 选中的物理结果 | 必须精确覆盖预期已准入部分。 | 必填。 |
| `outcome`, `reason_code` | 字符串及可选字符串 / 终止结果 | `unknown` 保持保守。 | 结果必填。 |

物理停止仍不确定时，Restart 不能替换该运行。

<a id="core_dependent_stop--中断的三核心归属方运行"></a>

### 中断的三核心归属方运行

三核心演示在私有的 `default.owner-run.json` 收据中保存 `run_id`、`revision`、`pending`、`attempted` 和 `stopped`。普通部署 Stop 只有在 EI 和 EOS 都确认该运行停止后才删除收据。若归属方已失去该运行，IsOS 会保留收据并报告归属方不可用；旧运行已无效，因此监控读取返回 409。

<a id="core_dependent_stop--本地紧急-stop"></a>

### 本地紧急 Stop

即使 IsOS 服务未运行或归属方拒绝保存的运行 ID，CLI 命令 `isos stop` 仍可紧急关闭。它向确认属于所选工作区或绑定到其准确归属方套接字的本地进程发送 SIGTERM；进程仍存在时升级为 SIGKILL。保存的运行 ID 不是准入条件。确认没有匹配进程后，IsOS 退役过期的归属方运行收据，并记录紧急审计条目。审计仅表示进程已退出，**不证明执行器处于物理安全状态**，也不取代终止停止收据。命令显著警告此操作可能中断运行中的硬件。再次 Run 前，操作员必须独立检查硬件。

默认由操作系统的同一用户进程权限控制此命令。可选文件 `config/isos/emergency-stop.toml` 可包含 `code_sha256 = "<64 位小写十六进制字符>"`；`ISOS_STOP_CODE_SHA256` 环境变量会覆盖该值。配置后，命令要求 `--code-stdin` 并从标准输入读取口令。不匹配时，在发送信号前拒绝执行。不得把口令作为命令行参数传入，否则可能通过 shell 历史和进程列表泄露。可选口令是本地操作系统权限的补充，不会赋予关闭其他用户进程的权限。

在源码工作区运行 `isos stop` 时，工作区中的 `kill.sh` 脚本负责向进程发送信号，也支持 dry-run 预览。它选择本工作区进程，以及绑定到本工作区准确的 `eos-owner.sock` 或 `ei-owner.sock` 的归属方，即使这些归属方从另一工作区启动；其子进程也包含在内。脚本报告被发送信号的 PID。脚本确认没有匹配进程后，IsOS 才退役收据。私有的紧急停止标记使离线状态显示为 `stopped`，终止结果为 `emergency_signal_unproven`；新的 Run 会清除该标记。源码启动器会等待 Stop 的标准错误输出转发完成后才返回 shell，因此最后的警告会先于下一条提示符显示。重新启动前核实物理安全状态。

独立确认物理安全的操作员可在停止 IsOS 管理器后运行 `isos physical-stop recover --run-id <准确的 ID> --attest-safe`。CLI 要求准确、常规且私有的归属方运行收据，并要求本地扫描没有可能的进程候选。它先写入包含运行 ID、修订、收据 SHA-256 和 `operator_attestation` 的私有审计记录，然后才退役收据。缺少声明、管理器仍运行、收据变化、运行 ID 错误或存在进程候选都会拒绝恢复。此命令不向归属方发送信号，也不证明物理安全；操作员声明承担该判断。后续 Run 仍须通过正常的图、归属方与生成配置准入。

**回复校验：** Stop 返回 stopped（已回收直属子进程 ID）及 terminal（对象或 null），与进程状态分开。确认要求 terminal.outcome 为 confirmed、运行 ID 精确匹配请求、原因为 null 且每个子进程结果均确认。进程 ID 必须唯一，stopped 中每个 ID 都须出现在 terminal.processes。证据缺失、格式错误、身份不符或不完整都不能确认 Stop。terminal 为 null 且权威 run_id_state 为 none 表示没有受管运行；stopped 非空而 terminal 为 null 仍未确认。unknown 结果携带 reason_code。客户端展示及核对属于 [WebUI][doc:design.isos.ui.webui]。

<a id="core_events"></a><a id="core_events--本地核心日志契约"></a><a id="doc-interfaces-server-isos-local-core-log-contract"></a>

## 本地核心日志契约

[English][doc:interfaces.server.isos.local-core-log-contract:en] · [运行时日志][doc:design.isos.logger]

每个核心写入私有运行 `.log` 及同名 UTF-8 JSONL 诊断文件。可读日志保留进程里程碑、状态变化、警告和错误；显式调试级别也启用调试状态。标记的数据及流细节按[共享策略][doc:sdk.foundation]仅写 JSONL。文本格式为 `<module>@IsOS-aether-v0.2.3[LEVEL][UTC timestamp]: message`，嵌入控制字符会转义；JSON 规范来源身份仍用 `@aether-v0.2.3`。终端和 Web 视图共用头部，默认 INFO，仅为严重性着色：错误红色、警告黄色、信息绿色、调试蓝色。文件保持纯文本。EOS/EI 经私有 `GET /v1/logs` 提供运行状态记录，IsOS 验证并保留有界分核心池供 API 和工作台读取。日志不能证明健康或执行器状态，部署状态及 owner 回复仍为权威。

| 字段 | 类型 | 规则 |
| --- | --- | --- |
| `timestamp` | RFC3339 UTC 字符串 | 必填；生产者时间，以 `Z` 结尾。 |
| `level` | 字符串 | 必填：`trace`、`debug`、`info`、`warn` 或 `error`。 |
| `source` | 字符串 | 必填逻辑身份：图节点采用 `<core>.<layer>.<group>.<node>@aether-v0.2.3`；系统组件采用带核心前缀的名称，如 `isos.runtime.manager.diagnostic@aether-v0.2.3`。 |
| `message` | 字符串 | 必填的有界诊断文本；不得包含秘密或原始硬件载荷。 |
| `event_code` | 字符串 | 必填的稳定机器代码；缺失或无效代码被拒绝，并报告收集缺口。 |
| `run_id`、`correlation_id` | 字符串 | 可选操作身份，可用于关联状态及 HTTP 错误。 |
| `node_path` | 字符串 | 事件属于节点时可选的规范图路径。 |
| `fields` | 对象 | 可选的有界结构化细节。 |

示例记录：

```json
{
  "timestamp": "2026-11-09T09:24:22.340Z",
  "level": "info",
  "source": "eos.hardware.mock.adapter@aether-v0.2.3",
  "message": "Mock hardware is ready",
  "event_code": "mock_hardware_ready",
  "run_id": "r-example"
}
```

机器人观测、图像、命令及 episode 记录使用各自准入的数据接口与存储。日志仅包含有界诊断及元数据，不充当机器人数据记录流。

生产者使用 [IsOS 启动策略][doc:isos.first-use]选择的共享具体目录：默认扁平 `data/log/`，禁用替换时为 `data/log/<UTC-launch-time>/`。文件为 `isos.*`、`ei.*` 和 `eos-<instance>.*`，独立 EOS 使用 `eos.*`。收集池及游标位于 `data/isos/state/logging/<deployment>/`，不混入诊断树。IsOS 读取有界完整行，核对来源核心并按时间合并已接受的运行状态记录。owner 页面排除标记的 flow/detail 记录，保留重要概况状态、警告及错误；入池前规范化严重性别名。原始生产者 JSONL 独立保留按配置启用的详细流观察。畸形、超大或替换文件产生缺口诊断，不作为可信事件。本地文件保持私有，日志 API 保留 Host/Origin 准入。

<a id="core_handoff"></a><a id="core_handoff--绑定的软件包进程交接"></a><a id="doc-interfaces-server-isos-bound-package-process-handoff"></a>

## 绑定的软件包进程交接

[English][doc:interfaces.server.isos.bound-package-process-handoff:en] · [进程声明][doc:sdk.package.generic-process-contribution] · [核心目录](isos_cn.md)

`isos.package-process@v1` 交接是一条有界、私有且绑定运行的 JSON 消息。只有在验证精确锁定发行包、载荷、注册类型、资源和所有者能力后才写入。选定所有者必须在就绪前重验其适配器及软件包特定语义。未知所有者或适配器在启动前拒绝。

| 字段 | 类型 / 单位 | 用途与验证 | 缺省值 |
| --- | --- | --- | --- |
| `contract` | 精确字符串 / 身份 | `isos.package-process@v1`。 | 必填。 |
| `schema_version` | 精确字符串 / 版本 | `0.1.0`。 | 必填。 |
| `owner_core` | 字符串 / 核心 ID | 选中节点类型的注册所有者。 | 必填。 |
| `run_id`, `graph_revision` | 有界字符串；小写 64 位十六进制 / 运行与 SHA-256 | 把交接限制到一个已准入运行和保存的图。 | 必填。 |
| `node_path`, `node_type` | 字符串 / 规范路径与注册类型 | 标识选中的进程。 | 必填。 |
| `package` | `{id,version}` / 精确锁定 | 选择一个已验证发行包，不选最新版。 | 必填。 |
| `entrypoint`, `resources` | 已验证路径及摘要 / 文件 | 受控的可执行文件与所选资源文件；不限定软件包文件名。 | 必填；资源可为空。 |
| `entrypoint_sha256` | 小写 64 位十六进制 / 文件字节 | 固定 IsOS 验证载荷树后选中的可执行文件字节；所有者在生成子进程前核对。 | 必填。 |
| `args` | 最多 16 个字符串的数组 / 参数 | 字面量或有界的 `${socket}` 与 `${resource.<setting>.path}` 模板；不执行 shell 展开。 | 空数组。 |
| `lifecycle_adapter` | 已注册字符串 / 所有者能力 | 所有者必须在启动前接受。 | 必填。 |
| `release_sha256`, `payload_sha256` | 小写 64 位十六进制 / 字节 | 绑定被接受的清单与载荷。 | 必填。 |

依赖顺序及就绪/停止条件保留在运行时计划和所有者策略中，不是该交接的字段。它不是公开端点、图字段或执行器授权。

<a id="core_setup"></a><a id="core_setup--选中核心设置适配器"></a><a id="doc-interfaces-server-isos-selected-core-setup-adapter"></a>

## 选中核心设置适配器

[English][doc:interfaces.server.isos.selected-core-setup-adapter:en] · [核心 HTTP](isos_cn.md#http_cores)

已实现的外部所有者设置交换使用**模式 3**。IsOS 选择配置的所有者可执行程序；客户端不能提交路径。输入上限 1 MiB，输出上限 4 MiB，截止时间 10 秒。`identity`、`catalog` 与 `options` 只读；`options` 根据归属方投影返回上下文选择项；`validate` 在 Apply 前重新检查草稿；`render` 预览有界生成文件。IsOS 在发布前拒绝错误核心、不兼容身份、格式错误或过大响应、越界路径及超时。此外部通信格式独立于 IsOS 自有 HTTP `"0.1.0"` 模式。

`isos serve` 运行时，会在 IsOS 运行目录中的仅所有者可访问 Unix 套接字上启动空闲的 EOS 和 EI 服务。IsOS 通过这些套接字上的 HTTP/1.1 调用 `POST /v1/identity`、`/v1/catalog`、`/v1/options`、`/v1/validate` 和 `/v1/render`。传输请求使用 `schema_version:1`；所有者将其转换为此处的模式 3 设置操作，并返回模式 3 响应。请求只携带该所有者的图投影、已验证的软件包存储凭据、端点和修订号。所有者套接字缺失时操作失败；IsOS 不会改选其他所有者。独立的离线设置检查仍直接调用选中的适配器。

服务健康路由为 `GET /v1/health`，报告 schema 1、选中核心身份、当前生命周期状态及可用的运行/修订身份。idle 只是其中一种状态。当前归属方实现运行隔离的 Run、Stop、status 及其规定的输入/结果路由。Apply 发布仍归 IsOS 所有；EI `/v1/apply` 返回 HTTP 501，不发布图。精确生命周期和健康回复见 EI、EOS 服务端模块。

IsOS owner HTTP 调用使用[有界基础设施交换][doc:sdk.infra]：设置/运行调用的总截止时间为十秒，健康/日志读取为 500 ms。截止时间覆盖建连与所有 I/O，部分数据到达不会重置计时。饱和或不可访问的活动套接字会保留；只有监听器缺失或拒绝连接才允许替换陈旧路径。传输失败保留操作结果的不确定性，绝不自动重放。

所有者以类型化诊断拒绝设置请求时，IsOS 在本地管理器日志中以 `setup_owner_diagnostic` 记录最多 32 组诊断 `path` 和 `code`。图响应保留稳定的公开拒绝代码；本地日志给出所有者报告的准确节点失配位置，且不会把任意诊断消息复制到共享游标。 直接离线调用适配器时，只有包含有效模式 3 响应、`ok` 为 false 且诊断非空，退出状态 2 才会被接受。其他非零退出，以及状态 2 却报告成功的响应，都按失败关闭处理。

```json
{
  "schema_version": 3,
  "ok": true,
  "diagnostics": [],
  "files": [],
  "identity": {
    "core": "eos",
    "setup_schema_version": 3,
    "product_version": "0.2.3",
    "graph_version": "0.2.1",
    "node_type_version": "0.2"
  }
}
```

| 字段 | 类型 / 单位 | 用途与验证 | 缺省值 |
| --- | --- | --- | --- |
| `schema_version` | 整数 / 外部所有者模式 | 请求与响应均精确为 `3`。 | 必填。 |
| `op` | `identity`、`catalog`、`options`、`validate`、`render` / 操作 | 选择一个有界操作。 | 请求必填。 |
| `core` | 字符串 / 所有者角色 | 必须匹配选中配置的所有者。 | 请求必填。 |
| `graph`, `revision` | JSON 对象与可选 64 位十六进制 / 图及 SHA-256 | 验证/渲染草稿及可选保存字节栅栏。 | 依操作而定。 |
| `ok`, `diagnostics`, `files` | 布尔值与数组 / 结果 | 封闭响应；诊断条目有 `path`、`code`、`message`；文件条目有安全相对 `path`、`content`。 | 响应必填。 |
| `identity`, `catalog` | JSON 或 null / 所有者元数据 | 按操作提供；身份具有 `setup_schema_version:3`。 | 可选。 |

对于 `options`，`catalog.setting_options` 是有界的 `{node_path, setting, selected, options}` 分组数组。每个选项含 `value`、`label`、`description`、`available`、`reason_code` 和 `reason`。`node_path` 属于请求的归属方投影；`setting` 指向已声明的归属方选择器或归属方拥有的硬件字段。归属方报告不可用的已选值，不会静默替换。IsOS 在公开结果前检查分组身份、数量上限及草稿选中值。此只读预览不授权 Apply：`validate` 和 `render` 会按当前归属方输入重新检查选中的设置。

EOS 可以为未完成的硬件实例返回适配器选项。缺少选择时 `selected` 为 `null`；此操作不验证可运行的配置。IsOS 从准确版本且经过验证的软件包节点集配置向公开目录响应添加相机服务和设备选项。设备选项可以附带该已验证实例的 `profile` 供编辑器复制；编辑器保留自身节点身份和图连线。Apply 和 Run 会重新验证最终实例。

## 节点事件 HTTP 路由

[English][doc:nodes.isos.ui.input.button-group-interface:en] · [节点类型][doc:nodes.isos]

IsosUI 通过 `POST /api/isos/v1/nodes/events` 将注册按钮节点的一次通用激活发送给 IsOS。IsOS 在转发到私有 EI 所有者之前验证本地 Host 和 Origin、活动运行、已保存修订以及经过 EI 和 EOS 的准确声明路径。浏览器不能选择机械臂、关节目标、所有者地址或执行器授权。

对于扩展的 `isos.ui.external.v1` 节点，工作台调用 `POST /api/isos/v1/nodes/external`，请求体为 `{schema_version:1,node_path,run_id,active_revision,op,port,payload}`。`op` 为 `input` 或 `read`；读取操作的载荷必须为 null。IsOS 在连接软件包子进程的私有 Unix 套接字前，检查当前运行、已保存图的精确修订值、选定的软件包节点实例、已注册端口和 JSON Schema 数据类型。读取结果也按声明的输出数据类型检查。响应包含 `{node_path,port,run_id,active_revision,payload}`。此接口不传送图连线，也不提供执行器路径。

```json
{
  "schema_version": "0.2.0",
  "source_node": "isos/ui/button/trigger",
  "output": "activation",
  "data_type": "button_activation@v0.2",
  "run_id": "run-1",
  "active_revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "payload": {
    "event_id": "click-1",
    "kind": "activate"
  }
}
```

所有字段必填，未知字段会被拒绝。`source_node` 有四个 ASCII 路径段，每段最多 48 字节，只使用字母、数字、`_` 或 `-`。`event_id` 为 1–64 个 ASCII 字母、数字、`_`、`-` 或 `.`；`run_id` 使用相同语法，最多 128 字节。修订为 64 个小写十六进制字符。请求体最多 2048 字节。不同点击使用新事件 ID；结果不确定的点击保留原 ID。

节点图必须有一条获准路径，从按钮经过 EI 输入和认知，再到 EOS 入口、技能、调度器和模拟机械臂。IsOS 在 EI 所有者套接字上发送 `{core:"ei",op:"activate",run_id,revision,source_node,event_id,kind}`。EOS 预留命令后，成功提交返回事件 ID、命令 ID 和 `accepted` 状态。重复 ID 返回已记录状态，不会再次运动。浏览器的提交请求不等待机械臂运动完成。

公共提交成功响应将 EI 所有者结果放在 IsOS HTTP 信封中：

```json
{
  "schema_version": "0.1.0",
  "ok": true,
  "data": {
    "ok": true,
    "run_id": "run-1",
    "revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    "event_id": "click-1",
    "command_id": "command-1",
    "status": "accepted"
  },
  "error": null
}
```

`POST /api/isos/v1/nodes/events/result` 读取关联结果，不会重新提交运动。准确请求是 `{schema_version:"0.2.0",source_node,run_id,active_revision,event_id}`，身份与提交相同。IsOS 验证活动运行、已保存节点图和声明路径，向 EI 查询结果，并在回复前重新检查运行。响应包含 `event_id`、`command_id` 和 `status`：`accepted`、`running`、`succeeded`、`failed`、`cancelled` 或 `outcome_unknown`。只有 `succeeded` 包含六个有限的 `joint_positions_rad` 值。IsosUI 读取此接口，直到得到终态或达到有界等待时间；后续查询继续使用相同事件 ID。

```json
{
  "schema_version": "0.2.0",
  "source_node": "isos/ui/button/trigger",
  "run_id": "run-1",
  "active_revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "event_id": "click-1"
}
```

提交字段无效返回 `400 node_event_invalid`，请求体过大返回 `413 node_event_oversized`，运行或图过期返回 `409 run_fence_stale` 或 `graph_fence_stale`，路径无效返回 `422 node_route_invalid` 或 `node_edges_invalid`。结果查询无效时按情况返回 `400 node_result_invalid`、`413 node_result_oversized`、`422 node_route_invalid` 或 `503 owner_result_unavailable`、`owner_result_invalid`。所有者传输故障或提交结果不确定时返回 `503 owner_outcome_unknown`；考虑再次提交前，使用同一事件 ID 查询结果。Stop 在工作进程退出前关闭准入。

## 监控 HTTP 与 WebSocket 路由

`GET /api/isos/v1/nodes/monitor` 使用常规 IsOS API 信封，数据为 `{state, data_type, run_id, active_revision, observation}`。部署停止时返回 `state:"stopped"`，运行标识及观测均为 null。部署运行或降级时，IsOS 检查保存修订及准确声明的 EOS 状态读取节点和模拟观测源，请求所选 EOS 所有者的 `status_snapshot`，验证返回的运行、修订、节点、端口和观测，并在应答前再次检查活动运行。缺少读取节点返回 `status_pool_invalid`（422）；EOS 快照不可用或过期时拒绝返回，绝不复用旧位置。IsosUI 在 Stop 或运行切换时清除旧值。`GET /api/isos/v1/nodes/monitor/ws` 通过只读 WebSocket 提供相同快照，`refresh_hz` 可为 1–5（默认 5），发送有界错误事件及定期 ping。浏览器使用 WebSocket 路由实时监视。两条路由均要求回环 Host 和获准 Origin。

活动运行使用旧版保存修订时，接口返回 `graph_fence_stale`（409）。IsosUI 保持监视为空，直到旧运行停止或恢复并运行已保存的图。

<a id="doc-interfaces-server-isos-vision-bindings-and-websocket-frames"></a>

## 视觉绑定与 WebSocket 帧

`GET /api/isos/v1/vision/bindings` 返回活动 `run_id`、图 `revision`，以及每个监视器的 `{monitor_path,transfer_path,source_path,label,interval_ms}` 绑定。已停止、过期或不可用的运行会被拒绝。浏览器读取绑定后打开 `/api/isos/v1/vision/ws`，发送一条文本订阅 `{monitor_path,run_id,revision}`。IsOS 只接受活动保存图中的绑定。每条发出的二进制 WebSocket 消息为 `[u32 大端头部长度][JSON 头部][JPEG 字节]`。头部包含 `{op:"frame",run_id,revision,monitor_path,transfer_path,source_path,output_sequence,sample,width_px,height_px,encoding:"jpeg"}`；头部最多 4096 字节。JPEG 长度遵循活动 EOS 来源明确准入的编码图像上限，按 base64 到原始字节保守换算，并受工作进程无符号 32 位数据包封装限制。IsOS 从受运行栅栏保护的私有所有者订阅凭据取得此有限上限；缺失或无效时在分配帧前拒绝流。此转发不设固定 20 MiB 或分辨率上限。`output_sequence` 是原生图的采集输出序列号；`sample.sequence` 是来源时钟的样本序列号，两者可以独立递增。IsOS 按所选绑定及运行栅栏检查每个数据包；图发生变化、EOS 失败、Stop 或套接字关闭时结束流。浏览器只保留最新输出序列号，并在流关闭或运行变化时清空画面。

对于保存图 `0.2.1`，相机和传输节点须属于同一个已声明 EOS 实例。绑定响应及 WebSocket 头部保留规范的 `eos/<instance>/...` 路径。IsOS 选择该实例的所有者，仅在私有所有者与工作进程交换中转换为本地 `eos/...` 路径。不同实例中的同名相机保持独立；来自另一实例的来源会被拒绝。

相机按自身配置的频率采集。EOS 对精确的运行、修订、传输及来源路线准入后，通过独立且有界的工作进程数据连接推送每个新采集的 JPEG。IsOS 发送前按图中声明的交付间隔限速。软件包输出端口可选的官方 `frequency_hz` 不调度采集，也不限制交付。两个下游输入的 `desired_rate_hz.max` 中较低值在存在时限制交付；否则交付不限速。`interval_ms` 仅报告该交付上限（`null` 表示没有可表示的间隔）。低于每年一帧的上限会交付第一帧，然后关闭流。较长的交付等待会重新检查活动运行；运行停止或变化时丢弃缓存帧。升级后的套接字必须在五秒内发送订阅。

服务器或拥有方重启期间，绑定读取失败或流关闭时，可见的视觉面板按有上限的退避间隔重试。每次重试都重新读取绑定，并在订阅前检查当前运行 ID、修订和监视节点路径完全一致。断线时清空画面，不重放控制请求。隐藏面板等到重新可见后才重试。

<a id="control"></a><a id="control--浏览器原语控制与结果契约"></a><a id="control--typed-boundary"></a><a id="control--类型化边界"></a><a id="control--run-and-revision-fence"></a><a id="control--运行与修订围栏"></a><a id="control--可见状态与-stop"></a><a id="control--per-binding-node-control"></a><a id="control--按绑定节点控制"></a><a id="control--活动绑定与请求"></a><a id="doc-interfaces-server-isos-browser-command-forwarding"></a>

## 浏览器命令转发

图绑定的 IsOS [所有者控制路由](#http_owners)向 EOS 转发准入的类型化请求。[EOS 类型化请求][doc:interfaces.server.eos.typed-browser-request]及[结果契约][doc:interfaces.server.eos.authorized-browser-result]定义字段、状态与错误。IsOS 检查保存／活动运行及修订并补充私有权限，调用者不能提供 grant。[Stop 契约](#core_dependent_stop)拥有终态证明。客户端请求跟踪及展示属于 [WebUI][doc:design.isos.ui.webui]。

<a id="graph_loading"></a><a id="graph_loading--节点图加载与状态展示"></a>

**客户端图与订阅行为：** [WebUI][doc:design.isos.ui.webui].

<a id="workspace_panels"></a><a id="workspace_panels--u03-工作区面板契约"></a>

**客户端图与订阅行为：** [WebUI][doc:design.isos.ui.webui].

## 独立服务定义

```toml
version = "1.0.0"
id = "example"
command = ["/absolute/verified/launcher"]
cwd = "/absolute/verified"
depends_on = []
restart = "on_failure"
max_restarts = 2
start_timeout_ms = 30000
stop_timeout_ms = 5000

[artifact]
path = "/absolute/verified/launcher"
sha256 = "<64 lowercase hexadecimal digits>"

[readiness]
kind = "tcp"
target = "127.0.0.1:18003"
```

| 字段 | 类型 / 单位 | 用途与验证 | 缺省值 |
| --- | --- | --- | --- |
| `version`, `id` | 字符串 / 定义版本与稳定 ID | 精确解析版本与服务身份。 | 必填。 |
| `command`, `cwd` | 字符串数组与绝对路径 / 进程输入 | 显式启动输入，不从软件包 ID 推断。 | 必填。 |
| `depends_on` | 字符串数组 / 服务 ID | 独立服务间排序；循环拒绝。 | 无依赖时为空。 |
| `restart`, `max_restarts` | 枚举与整数 / 策略、次数 | 限制自动恢复。 | 必填。 |
| `start_timeout_ms`, `stop_timeout_ms` | 正整数 / 毫秒 | 限制就绪与终止时间。 | 必填。 |
| `artifact.path`, `.sha256` | 绝对路径与 64 位十六进制 / 字节 | 绑定选中可执行文件。 | 必填。 |
| `readiness.kind`, `.target` | 字符串 / 探测 | 所有者在成功前检查声明就绪。 | 必填。 |

服务定义不提供软件包特定解析器，也不绕过图节点的通用软件包贡献路径。

<a id="robot-input"></a>

## POST /api/isos/v1/nodes/robot

经过本机认证的 UI 经 IsOS 将保留目标及显式会话控制传给 EI。请求上限为 65536 字节，格式为 `{schema_version:1,run_id,active_revision,node,op,request_id,text?}`。`op` 为 `goal`、`start`、`stop`、`status` 之一。`request_id` 为 1–128 个 ASCII 字母、数字、`._-`，首字符必须为字母或数字。仅 `goal` 允许 `text`，遵循[文本节点边界][doc:nodes.isos.ui.input]。[客户端类型](../../../contract/client/robot.v0.1.ts)定义字段。

对 `goal`，`node` 指向选中的 IsOS 文本源，必须存在唯一的 `text → controller.goal` 图绑定（支持直接来源、来源列表和含速率的包装）。IsOS 在投递前分配并保存来源载荷。其他操作的 `node` 指向已准入的 `ei.cognition.context.robot@v0.2` 控制器或旧版 `ei.bridge.command.robot@v0.2`；目标不唯一时拒绝。Start 和 Stop 传递含请求 ID 的 `model_control@v0.2`，status 只读。EI 接收私有 `robot-input` 或 `robot-status` 操作。显式上下文控制器构建上下文并管理会话；图将 llama 文本经 EI 命令桥传给 EOS 入口及 Dispatcher。IsOS 不调用推理或提交硬件命令。正常 IsOS data 信封中的响应为 EI 回复，包含 `ok:true`、`run_id`、`revision` 和会话状态；接收确认不能证明目标完成。

```json
{
  "schema_version": 1,
  "run_id": "run-42",
  "active_revision": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
  "node": "isos/ui/text/command",
  "op": "goal",
  "request_id": "goal-1",
  "text": "将可用夹爪向上移动一小段距离。"
}
```

无效 JSON 或字段返回 400，超大请求返回 413，过期运行/图身份或冲突消息归属返回 409，未声明路由或 EI 拒绝返回 422，传输不可用或响应身份不符返回 503。沿用本机 Host、Origin 和认证检查。status 可以读取降级的当前运行，不能启动执行。会话 Stop 取消 EI 会话，完整物理停止结果仍由部署 Stop 负责。

<a id="vision-camera-control"></a><a id="doc-interfaces-server-isos-post-apiisosv1visioncontrol"></a>

## POST /api/isos/v1/vision/control

Monitor 的虚拟相机控制使用现有认证。请求包含当前 `run_id`、`revision`、绑定的 `ui_path`、`source_path` 和必填 `control_node`，以及 `operation`（`acquire`、`pose`、`release`）、ASCII `session_id`（1–128 字符）和递增的无符号 `sequence`。`pose` 包含 `position`（三个世界坐标，米，绝对值不超过 1000）、`yaw_deg`（±360，0 沿 +X、90 沿 +Y）、`pitch_deg`（±89，正值向上）。请求上限 4096 字节；数值必须有限。获取控制时省略姿态，返回当前确认姿态。成功使用标准 `data` 封装，包含姿态、会话、序号、`lease_ms:3000` 和 `max_rate_hz:30`。客户端只保留最新姿态并限制发送频率。EOS 使用单调时钟限制 30 Hz 准入；过快的新姿态返回 `camera_rate_limited`，释放不受此限制。

已应用图必须显式连接 `isos.ui.control.camera@v0.2.control` → `eos.interface.ingress.camera_control@v0.2.control` → 当前显示相机的 `control` 输入。`control_node` 必须匹配该源。绑定包含源的保存路径及 `ingress_path`；缺少或不匹配的链保持只读。

绑定列表仅在 EOS 验证所选私有服务的 `virtual-camera-control-v1` 功能后返回可选 `control`，包含模式 `free_fly`、位置和俯仰限制、速率、租期以及默认/最大速度（2/10 米每秒）。浏览器不提供设备、套接字或服务代次。EOS 从同一图绑定解析相机；固定传感器不获得控制。每个相机仅一个会话，空闲三秒过期；重复的相同请求幂等，冲突或旧序号拒绝。退出或租期过期保留最后姿态。停止、运行变化、服务丢失和跨实例请求关闭此通路。参数错误返回 400，过期身份或服务拒绝返回 409，运行不可用返回 503。

<a id="doc-interfaces-server-isos-post-apiisosv1nodesdebug"></a>

## POST /api/isos/v1/nodes/debug

本地 CLI 通过此 JSON 路由调用，使用正常的回环 Host/Origin 检查及 IsOS 响应信封。IsOS 根据所选图解析规范节点和 EOS 实例，校验活动 run/revision，再委托 EI/EOS 归属方运行时。IsOS 贡献的外部 worker 使用已有带围栏的 read/input 交换。不支持的运行时能力明确拒绝。请求体上限为 128 KiB；类型化发布载荷上限为 64 KiB 与注册编码上限中的较小值。

| 字段 | JSON 类型 / 单位 | 含义、默认和校验 |
| --- | --- | --- |
| schema_version | 整数 / — | 必须为 1。 |
| op | 字符串 / — | 必填 list、info、echo 或 pub。 |
| owner | 字符串或 null / — | 可选列表筛选 isos、ei 或 eos；省略/null 表示全部。 |
| node | 字符串 / 图路径 | list 外必填；IsOS/EI 为四段，EOS 为包含实例的五段。 |
| port | 字符串 / 注册端口 | echo/pub 必填，分别选择输出/输入。 |
| run_id、active_revision | 字符串 / run 和 SHA-256 | echo/pub 必填，必须匹配已知 running/degraded 部署及保存图的精确字节；pub 要求 running。 |
| after_sequence | 无符号 64 位整数 / 游标 | 可选，默认 0；运行时有游标时，echo 仅返回更新的保留数据。 |
| payload | JSON 值 / 注册类型 | pub 必填类型化值；其他操作省略/null。 |

list 返回 nodes（规范 node、node_type、owner、owner_state）及保存 revision、run_id、active_revision。info 增加完整实例 instance 和注册 definition，包含端口和设置默认值；connections 列出输入及输出图边。data_types 按准确数据类型 ID 汇总输入输出端口绑定，提供完整注册 descriptor 与独立 provenance（origin 为 canonical 或 package，包来源附固定包信息）。缺失定义报告 available:false；描述符上限属于声明，不代表归属方报告的运行时有效覆盖。owner_state 表示进程可用性，不代表每个节点的健康。检查时可见保存版本与活动版本的差异；echo/pub 拒绝该差异。

echo 返回 sample（无更新保留数据时为 null）、dropped、node、port、node_type、data_type、run_id、revision、origin:"debug" 以及 IsOS received_at（UTC 接收时间，不是测量时间）。样本包含 sequence 和 output:{port,payload}。EI 还提供宿主 published_monotonic_ns；原始源时钟保留在类型化载荷中。CLI 将 list/info 回复限制为 4 MiB，将 echo/pub 回复限制为 256 KiB。EI 和原生 EOS 仅保留最新值；dropped 计算非零游标之后被覆盖的发布数，首次读取为零。EOS mock 无法精确计数时可返回 null。IsOS 外部读取的 sequence/loss 为 null；客户端抑制连续相同值，不能推断中间丢失数量。媒体和超过 64 KiB 的值以 {summary:true,encoded_bytes} 表示。echo 不触发新的硬件采集。EOS 缓存沿用 60 秒最大保留年龄。

pub 要求已应用的[调试输入允许列表][doc:sdk.node.debug-input-admission]及载荷模式/字节校验。只发送一次，不自动重试。回复携带活动身份和调试来源；接纳不是执行回执。Stop、归属方退出及 run/revision 替换使调试操作失效。服务器投递后复查 run 和保存 revision；复查拒绝时输入可能已经投递，不能据此重试。

畸形请求返回 400；请求/载荷过大返回 413；节点不存在返回 404；run/图围栏过期返回 409；未知端口、不支持的运行时能力、无效载荷及归属方拒绝返回 422；归属方/目录不可用或回复身份不匹配返回 503。调试调用不启动部署。

```json
{
  "schema_version": 1,
  "op": "echo",
  "node": "ei/bridge/input/debug",
  "port": "activation",
  "run_id": "run_1",
  "active_revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "after_sequence": 0
}
```

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [服务器接口][doc:interfaces.servers]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：api/server</summary>

浏览本目录的文档及下级目录。

- [上级目录](../README_cn.md)
- 同级文档：
  - [EI 服务端接口](ei_cn.md)
  - [EOS 服务端接口](eos_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.isos]: <../../core/isos/README_cn.md>
[doc:design.isos.logger]: <../../core/isos/logger_cn.md>
[doc:design.isos.ui.webui]: <../../core/isos/ui/webui_cn.md>
[doc:interfaces.server.eos.authorized-browser-result]: <eos_cn.md#doc-interfaces-server-eos-authorized-browser-result>
[doc:interfaces.server.eos.eos-control-admission]: <eos_cn.md#doc-interfaces-server-eos-eos-control-admission>
[doc:interfaces.server.eos.typed-browser-request]: <eos_cn.md#doc-interfaces-server-eos-typed-browser-request>
[doc:interfaces.server.isos.bound-package-process-handoff:en]: <../../../docs/api/server/isos.md#doc-interfaces-server-isos-bound-package-process-handoff>
[doc:interfaces.server.isos.catalog-http-api:en]: <../../../docs/api/server/isos.md#doc-interfaces-server-isos-catalog-http-api>
[doc:interfaces.server.isos.control-grant-boundary:en]: <../../../docs/api/server/isos.md#doc-interfaces-server-isos-control-grant-boundary>
[doc:interfaces.server.isos.cores-api-v1:en]: <../../../docs/api/server/isos.md#doc-interfaces-server-isos-cores-api-v1>
[doc:interfaces.server.isos.dependent-stop-contract:en]: <../../../docs/api/server/isos.md#doc-interfaces-server-isos-dependent-stop-contract>
[doc:interfaces.server.isos.graph-api-v1:en]: <../../../docs/api/server/isos.md#doc-interfaces-server-isos-graph-api-v1>
[doc:interfaces.server.isos.graph-pool-api-v1:en]: <../../../docs/api/server/isos.md#doc-interfaces-server-isos-graph-pool-api-v1>
[doc:interfaces.server.isos.local-core-log-contract:en]: <../../../docs/api/server/isos.md#doc-interfaces-server-isos-local-core-log-contract>
[doc:interfaces.server.isos.local-http-envelope-v1:en]: <../../../docs/api/server/isos.md#doc-interfaces-server-isos-local-http-envelope-v1>
[doc:interfaces.server.isos.manager-ipc-v1:en]: <../../../docs/api/server/isos.md#doc-interfaces-server-isos-manager-ipc-v1>
[doc:interfaces.server.isos.owner-control-projection:en]: <../../../docs/api/server/isos.md#doc-interfaces-server-isos-owner-control-projection>
[doc:interfaces.server.isos.packages-http-api:en]: <../../../docs/api/server/isos.md#doc-interfaces-server-isos-packages-http-api>
[doc:interfaces.server.isos.presentation-http-route:en]: <../../../docs/api/server/isos.md#doc-interfaces-server-isos-presentation-http-route>
[doc:interfaces.server.isos.runtime-api-v1:en]: <../../../docs/api/server/isos.md#doc-interfaces-server-isos-runtime-api-v1>
[doc:interfaces.server.isos.selected-core-setup-adapter:en]: <../../../docs/api/server/isos.md#doc-interfaces-server-isos-selected-core-setup-adapter>
[doc:interfaces.server.isos.version-and-health-api:en]: <../../../docs/api/server/isos.md#doc-interfaces-server-isos-version-and-health-api>
[doc:interfaces.server.isos:en]: <../../../docs/api/server/isos.md>
[doc:interfaces.servers]: <../server_cn.md>
[doc:isos.first-use]: <../../start/isos_cn.md>
[doc:nodes.isos]: <../../node/isos/README_cn.md>
[doc:nodes.isos.ui.input]: <../../node/isos/ui/input_cn.md>
[doc:nodes.isos.ui.input.button-group-interface]: <../../node/isos/ui/input_cn.md#doc-nodes-isos-ui-input-button-group-interface>
[doc:nodes.isos.ui.input.button-group-interface:en]: <../../../docs/node/isos/ui/input.md#doc-nodes-isos-ui-input-button-group-interface>
[doc:packages.sync-exact-graph-pins]: <../../package_cn.md#doc-packages-sync-exact-graph-pins>
[doc:project]: <../../../README_cn.md>
[doc:sdk]: <../sdk_cn.md>
[doc:sdk.foundation]: <../sdk/foundation_cn.md>
[doc:sdk.infra]: <../sdk/infra_cn.md>
[doc:sdk.isos]: <../sdk/isos_cn.md>
[doc:sdk.isos.generic-output-data-selection]: <../sdk/isos_cn.md#doc-sdk-isos-generic-output-data-selection>
[doc:sdk.isos.presentation-descriptor-boundary]: <../sdk/isos_cn.md#doc-sdk-isos-presentation-descriptor-boundary>
[doc:sdk.node.debug-input-admission]: <../sdk/node_cn.md#doc-sdk-node-debug-input-admission>
[doc:sdk.node.requirements]: <../sdk/node_cn.md#doc-sdk-node-requirements>
[doc:sdk.node.saved-node-instance]: <../sdk/node_cn.md#doc-sdk-node-saved-node-instance>
[doc:sdk.node.settings-and-selectors]: <../sdk/node_cn.md#doc-sdk-node-settings-and-selectors>
[doc:sdk.package]: <../sdk/package_cn.md>
[doc:sdk.package.generic-package-resources]: <../sdk/package_cn.md#doc-sdk-package-generic-package-resources>
[doc:sdk.package.generic-process-contribution]: <../sdk/package_cn.md#doc-sdk-package-generic-process-contribution>
<!-- doc-links:end -->
