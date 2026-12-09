# 软件包贡献

[English][doc:sdk.package.contributions:en] · [软件包概览][doc:sdk.package]

声明节点贡献、资源文件、进程与运行服务。[归属方交接][doc:interfaces.server.isos.bound-package-process-handoff]将已验证进程绑定到一次运行及其修订。

<a id="contribution-fields"></a>

## 贡献集合与实现来源

发行解析器拒绝未知字段；带默认值的集合省略时为空。生成清单应查看真实的 [`Release` 与贡献结构](../../../crates/isos/src/domain/registry/release.rs)，而不是根据软件包类别猜测字段。清单结构正确仍需要选中核心支持和有效引用字节。

| `node_contributions` 集合 | 含义与权威详情 |
| --- | --- |
| `node_types` | 完整类型 ID、位置、设置、端口和实现；见[类型契约][doc:sdk.node.type]。 |
| `libraries` | 已验证原生库的 `{path,sha256}` 记录；见 [C ABI][doc:sdk.native]。 |
| `data_types` | 精确载荷身份、版本、用途、媒体类型、编码、JSON Schema 和字节上限；见[描述符][doc:sdk.node.node-data-types]。 |
| `port_routes`、`bridge_adapters` | 实际支持的投递路由和核心桥接能力；见[边准入][doc:sdk.node.graph-edges]。声明不能创建核心实现。 |
| `safety_adapters`、`adapter_families` | 归属核心准入的安全与硬件适配器声明；见 [EOS 贡献][doc:sdk.eos]。 |
| `processes` | 注册进程类型、验证入口、生命周期适配器、参数、资源和主机输入；见[进程契约][doc:sdk.package.generic-process-contribution]。 |
| `runtime_services` | 选中的服务可执行文件、节点类型、本地配置和资源要求；见[服务字段][doc:sdk.package.runtime-service-fields]。 |
| `node_sets` | 可复用节点模板和参数绑定，仅是编写材料，不替代生成图的验证。精确 `NodeSet`、`NodeParameter`、`NodeTemplate` 字段由上述源码定义。 |

收据是管理器拥有的验证证据，不是另一份发布者清单。当前表示为 [`Receipt`](../../../crates/isos/src/domain/packages/mod.rs)；作者提供发行元数据与载荷，IsOS 验证后才写入收据。不可手工编辑收据来接受变化的字节。[软件包指南][doc:packages]说明安装、本地链接、源码刷新和恢复，[注册设计][doc:design.isos.pkg]说明内部暂存与原子发布。

<a id="resources"></a><a id="resources--通用软件包资源"></a><a id="doc-sdk-package-generic-package-resources"></a>

## 通用软件包资源

经过验证的发行包可以为选择器与进程设置声明资源。描述符契约为 `isos.package-resources@v1`，具有 `schema_version:"0.1.0"`；最多包含 256 条资源记录，整体限制为 256 KiB。IsOS 限制描述符大小，验证所声明文件的包含关系与摘要，并公开稳定 ID。它不解析资源字节，也不解释所有者元数据中的关系。选定核心必须在就绪前验证语义。资源文件路径不是图设置或可执行权限。

| 字段 | 类型 / 单位 | 用途与验证 | 缺省值 |
| --- | --- | --- | --- |
| `kind` | 有界字符串 / 类别 | 指明注册的资源类别；不是硬编码软件包分类。 | 必填。 |
| `id` | 有界字符串 / 稳定选择 ID | 在同一发行包内与 `kind` 组合唯一；不含路径，可保存于图。 | 必填。 |
| `label` | 有界字符串 / 显示文本 | 面向用户的选项名；不影响准入。 | 必填。 |
| `description` | 有界字符串 / 显示文本 | 选择说明；不影响准入。 | 必填。 |
| `path` | 安全相对字符串或 null / 载荷路径 | 可选的已验证载荷内普通文件。 | 逻辑资源为 null。 |
| `sha256` | 小写 64 位十六进制字符串或 null / 文件字节 | 精确摘要，在准入时重验；与 `path` 同时出现。 | 逻辑资源为 null。 |
| `metadata` | 有界 JSON 值 / 所有者自定义 | 序列化后最多 16 KiB；IsOS 不解释，关系由所有者验证。 | 可选，缺省为 null。 |

未知 ID、重复 `(kind,id)`、字节变化、越界路径及符号链接以有界软件包诊断失败。错误保留规范图指针。过期修订在更改前失败。Apply、Run 和 Restart 前执行同样检查。

```json
{
  "kind": "configuration",
  "id": "balanced",
  "label": "Balanced",
  "description": "General profile",
  "path": "profiles/balanced.json",
  "sha256": "0000000000000000000000000000000000000000000000000000000000000000"
}
```

摘要仅展示格式，发布者必须使用真实文件摘要。

<a id="process"></a><a id="process--通用进程贡献"></a><a id="doc-sdk-package-generic-process-contribution"></a>

## 通用进程贡献

`node_contributions.processes[]` 条目描述软件包进程，但不授予启动权限。IsOS 解析精确且已验证的锁定，匹配注册节点类型与位置，检查所声明的资源 ID 与摘要，并选择所属核心。所有者验证其生命周期适配器。IsOS 仅监护 IsOS 自有直接子进程；其他核心监护自己的子进程。

本节进程路径为归属方本地路径；保存格式 `0.2.1` 的 EOS 实例使用 `eos/<eos-instance>/process/<group>/<node>`。托管所有者软件包进程使用注册的 `<core>.process.<group>.<node>@v0.2` 类型，实例位于 `<core>/process/<group>/<instance>`，其中 `<core>` 为 `isos`、`ei` 或 `eos`。进程实例的 `node.package` 固定精确版本，设置保存稳定资源 ID。IsOS 在预览与 Apply 时验证选中软件包；选中所有者必须接受其生命周期适配器，才准许绑定运行的交接。所有者启动并停止自己的直接子进程。

托管进程贡献使用 `implementation.kind: "managed_process"`、`lifecycle: "process"`、声明的所有者核心及 `process` 层。历史 `0.1.x` 外部进程记录保留原有名称且仍可读取，但不能通过此契约执行。

受支持的 IsOS 外部 UI 例外也通过 `processes[]` 声明可执行文件。其注册类型使用 `core:"isos"`、`layer:"ui"`、`lifecycle:"internal"` 和精确实现 `{ "kind":"external", "interface":"isos.ui.external.v1", "version":"1", "lifecycle_adapter":"unix-socket-v1" }`。实例使用 `isos/ui/<group>/<instance>`。进程条目必须选择 `lifecycle_adapter:"unix-socket-v1"`；`args`、`resources` 和 `host_inputs` 必须为空，因为此宿主没有实现这些绑定。管理器通过[外部 UI 工作进程契约][doc:sdk.isos]提供私有套接字、run/path/revision 围栏及生效设置。此例外不启用其他外部生命周期家族、跨所有者位置或图投递。

当前 EOS 所有者每张图只接受一个软件包进程。第二个固定版本的 EOS 进程会在选择启动与 Stop 后端之前被拒绝。历史跨所有者图位置仍可作为记录读取，但在执行准入时被拒绝。

旧归属方启动计划可含 IsOS 所有者进程条目；包作者不通过创建管理器拥有的启动条目选择服务。IsOS 从已准入配置选择归属方程序。软件包生命周期家族必须由选中 EOS 目录中的编译代码或已验证适配器库支持，否则拒绝。按节点选择 `runtime_services` 是独立服务交接路径。

对于托管进程，可选的 `node_contributions.processes[].args` 数组最多包含 16 个命令参数，每个参数最多 256 字节。参数可以是字面量、`${socket}` 或 `${resource.<setting>.path}`。所有者将 `${socket}` 绑定到私有运行 socket，将资源占位符绑定到已验证的选定文件；未知或缺失的占位符会拒绝启动。所有者在生成子进程前再次核对入口和所选资源摘要。声明不会启用 shell 解释。

| 字段 | 类型 / 单位 | 用途与验证 | 缺省值 |
| --- | --- | --- | --- |
| `node_type` | 字符串 / 已注册的 `@v0.2` 身份 | 把进程关联到一个注册类型。 | 必填。 |
| `entrypoint` | 安全相对字符串 / 载荷路径 | 已验证的可执行普通文件；不限定文件名或软件包 ID。 | 直接子进程必填。 |
| `lifecycle_adapter` | 字符串 / 所有者能力 | 必须由选中所有者声明并接受；未知适配器失败。 | 必填。 |
| `resources` | 数组 / 设置引用 | 每个设置指向已注册资源类别和描述符；选择的 ID 在验证发行包中解析。 | 无资源时为空。 |
| `host_inputs` | 数组 / 主机需求声明 | 所有者验证命名输入；其值不进入发行包或保存的图。 | 无需求时为空。 |

对于托管进程，绑定的 `isos.package-process@v1` 交接携带已验证可执行文件和资源、所属核心、生命周期适配器、运行 ID 及保存的修订。依赖顺序及就绪/停止条件保留在 IsOS 运行时计划和所有者策略中，不是该交接的字段。所有者拒绝、就绪失败或停止不确定均不能变成成功替换。[交接契约][doc:interfaces.server.isos.bound-package-process-handoff]定义通信字段。

例如，位于 `eos/process/vendor/main` 的 `eos.process.vendor.worker@v0.2` 选择已声明的生命周期适配器与已验证资源。缺失声明、软件包字节变化、适配器不可用、未知资源 ID 或进程位置错误，都会在所有者接收启动请求前拒绝准入。

<a id="process--通用技能选择"></a>

### 通用技能选择

技能库只能通过精确软件包锁定及带 SHA-256 的声明普通文件选择。IsOS 验证发行包和选中字节；所属运行时验证 ABI 和可调用语义。递归文件发现绝不授予执行权限。选择变更需要带修订检查的 Apply，并在 Run 和 Restart 前重验。缺失或变化的库在活动替换前失败。

<a id="release--运行服务字段021"></a><a id="release--runtime-service-fields-021"></a><a id="doc-sdk-package-runtime-service-fields"></a>

## 运行服务字段（`0.2.1`）

服务可以声明 `resources[]`，沿用进程的 `{setting,kind,descriptor}` 已验证资源目录引用。参数可以包含 `${socket}` 或匹配的 `${resource.<setting>.path}`。`environment[]` 包含有界的 `{name,value}` 项；值可以展开 `${config.host.<field>}`、`${config.service.<field>}`、`${generation_id}` 和 `${selected_nodes.settings_json}`。最后一个模板展开为以所选设备 ID 为键的 JSON 对象，只包含 `required_node_settings` 列出的设置。未知模板和保留环境变量名会被拒绝。只有 EOS 硬件节点以精确包版本和 `service_instance` 选中服务时，服务才会启动。

`runtime_services[].required_node_settings` 是可选映射：键为服务节点类型 ID，值为该类型已声明的非空设置名称列表。Apply 和 Run 时，该类型的每个已选节点都必须提供这些设置。Apply 时节点类型设置模式还会校验值类型及范围。设置保存在图节点上；修改后重新 Apply，并在下次 Run 生效。

运行服务可以使用 `depends_on` 声明同一发行版中最多 32 个不同的服务 ID。例如，相机前端可以声明 `"depends_on": ["device-service"]`。在同一 EOS 实例中显式选择这两个服务，并分别通过各自的服务节配置。IsOS 拒绝未知 ID、自依赖、不明确的提供方配置类型及循环依赖。图遗漏了已选服务的提供方时，Apply 也会拒绝。支持此字段的构建在 Run 时执行依赖约束。

Apply 记录所选服务实例及部署本地 TOML 的 SHA-256。Run 和 Restart 将其与选中代次比较；配置变化后必须重新 Apply。IsOS 在 EOS 就绪前按精确包版本和服务实例各启动一次服务，并在 Run 请求中向 EOS 传递私有套接字和服务代次。图作者不能填写套接字和可执行文件路径。EOS 的 Stop 证明先于 IsOS 终止和回收服务子进程；未确认的子进程退出报告为未知。

`runtime_services[].requirements[]` 项包含 `{path,kind}`。`kind` 为 `file` 或 `directory`；`path` 以 `${config.host.<field>}` 或 `${config.service.<field>}` 开头，可以带相对后缀。IsOS 对每条已选路径做规范化。对于文件，Apply 代次记录内容 SHA-256，并在 Run 和 Restart 比较，因此替换本地库后必须重新 Apply。这是通用包元数据；具体包选择需要固定的本地文件。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [软件包编写与注册契约][doc:sdk.package]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：api/package</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [开发外部软件包](authoring_cn.md)
  - [软件包载荷绑定](bindings_cn.md)
  - [软件包配置与检查器](configuration_cn.md)
  - [软件包发行清单](manifest_cn.md)
  - [最小原生发行示例](native-example_cn.md)
  - [源码构建与检查发布](qualification_cn.md)
  - [软件包脚手架](scaffolds_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.isos.pkg]: <../../specs/core/isos/packages_cn.md>
[doc:interfaces.server.isos.bound-package-process-handoff]: <../server/isos_cn.md#doc-interfaces-server-isos-bound-package-process-handoff>
[doc:packages]: <../../start/cli/packages_cn.md>
[doc:project]: <../../../README_cn.md>
[doc:sdk.eos]: <../../specs/core/eos/node-sdk_cn.md>
[doc:sdk.isos]: <../../specs/core/isos/node-sdk_cn.md>
[doc:sdk.native]: <../node/native_cn.md>
[doc:sdk.node.graph-edges]: <../node/data-and-connections_cn.md#doc-sdk-node-graph-edges>
[doc:sdk.node.node-data-types]: <../type/descriptors_cn.md#doc-sdk-node-node-data-types>
[doc:sdk.node.type]: <../node/declaration_cn.md#doc-sdk-node-type>
[doc:sdk.package]: <../package_cn.md>
[doc:sdk.package.contributions:en]: <../../../docs/api/package/contributions.md>
[doc:sdk.package.generic-process-contribution]: <contributions_cn.md#doc-sdk-package-generic-process-contribution>
[doc:sdk.package.runtime-service-fields]: <contributions_cn.md#doc-sdk-package-runtime-service-fields>
<!-- doc-links:end -->
