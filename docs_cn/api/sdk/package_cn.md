# 软件包编写与注册契约

`vendor/custom` 等软件包 ID 由发布者和包名组成；`{id,version}` 标识准确发行。此命名空间独立于节点的 `core.layer.group.type` 位置。已声明的库和资源路径按契约规定的包根目录解释；发行资产 URL 表示下载位置。两者都不是图引用。选择贡献名称前请阅读[命名空间作用域][doc:sdk.node.namespaces]。

本页供软件包发布者及核心作者使用。IsOS 将软件包选择解析为已验证的数字版本构建；`kind` 只是描述性元数据。软件包通过 `node_contributions` 贡献注册节点类型、资源、进程、数据类型及可选节点集。归属核心在就绪前验证负载特有语义。

**[发行](#release)：** 定义软件包身份、版本、来源、工件和贡献封套；发布者从此开始。

**[软件包自带的配置表单](#release--软件包自带的配置表单)：** 定义通用 Web 编辑器显示的中英文字段元数据、校验范围和模板值。

**[资源](#resources)：** 定义实例无需猜测路径即可选择的稳定 ID、类别、展示元数据、包含文件和摘要。

**[进程](#process)：** 定义归属方运行进程的入口、生命周期适配器、主机输入和资源引用。

**[验证](#verification)：** 解释图发布或启动前进行的精确锁定、文件、目录和归属方能力检查。

[注册节点契约][doc:sdk.node.type]对软件包及内置节点使用相同的类型和端口规则。[核心交接][doc:interfaces.server.isos.bound-package-process-handoff]把已验证进程绑定到一个运行及修订。

[English][doc:sdk.package:en]

安装、链接、配置、更新和发布命令见[软件包管理指南][doc:packages]。本页定义面向作者的发行版和贡献契约。

<a id="release"></a><a id="release--软件包发行契约"></a><a id="doc-sdk-package-package-release-contract"></a>

## 软件包发行契约

[English][doc:sdk.package.package-release-contract:en] · [验证](#verification) · [资源](#resources)

`isos.package@v1` 是活动的 IsOS 贡献身份。新发行清单使用 `"schema_version":"0.2.3"`；现有精确锁定的 `0.2.2`、`0.2.1`、`0.2.0` 和 `0.1.0` 仍可读取。`node_contributions` 声明注册节点类型、Linux `.so` 库、外部接口、路由、进程、资源、数据类型和节点集。IsOS 仅通过精确 `{id,version}` 锁定读取发行包。选中的软件包类型在 Apply、Run 或 Restart 前必须由该已验证发行包声明；运行时服务的类型列表本身不会注册类型。含有通用 EOS 硬件名称的历史发行包仍可读取，但 Apply 需要实际的已验证类型声明。

含节点扩展类型的发行版必须使用清单 schema `0.2.2`，并在 `compatibility.required_owner_capabilities` 中为每个受影响类型核心要求 `node-extensions-v1`。schema `0.2.2` 要求严格节点扩展准入，旧管理器在忽略未知声明字段之前就会因不支持清单 schema 而拒绝。能力检查进一步阻止新配置契约交付给不支持的归属方，见[节点扩展][doc:sdk.node.versioned-node-extensions]。旧部署保留原精确 pin。

| 字段 | 类型 / 单位 | 用途与验证 | 缺省值 |
| --- | --- | --- | --- |
| `contract` | 字符串 / 身份 | 必须为 `isos.package@v1`。 | 必填。 |
| `schema_version` | 字符串 / 版本 | 新发行使用 `0.2.3`；现有锁定可读取 `0.2.2`、`0.2.1`、`0.2.0` 和 `0.1.0`。 | 必填。 |
| `id`, `version` | 字符串 / 精确软件包锁定 | 规范包 ID 和精确发行版本；不推断最新版。 | 必填。 |
| `kind` | 字符串 / 目录类别 | 用于发现的有界稳定描述符；仅为元数据，不选择行为或解析器。 | 必填。 |
| `source_commit` | 40 位十六进制字符串 / Git 提交 | 发布来源；独立于载荷摘要。 | 必填。 |
| `description`, `license`, `source_url`, `release_url` | 字符串 / 显示文本或 URL | 仅用于目录元数据；不能授予运行时能力。 | 可选，缺省为空。 |
| `contracts` | 字符串数组 / 身份 | 声明外部能力；所有者准入仍需验证。 | 可选，缺省空数组。 |
| `compatibility` | 对象 / 适配边界 | `isos_min_inclusive` 与 `isos_max_exclusive` 是 SemVer 边界；`required_owner_capabilities[]` 包含唯一的 `{owner,capability}` 对，所有者为 `isos`、`ei` 或 `eos`。IsOS 拒绝不兼容的已安装构建；选中的所有者须在启动前声明所需能力。 | 既有发行包可省略。 |
| `node_contributions` | 对象 / 声明 | 类型、库、进程、数据类型、路由、桥接和节点集；IsOS 验证结构与所有权。 | Apply/Run 必需。 |
| `assets` | 数组 / 候选工件 | 按主机匹配的有界下载候选，包含 URL、字节长度和 SHA-256。 | 归档安装必需。 |

**依赖与完整图：** 模式 `0.2.3` 新增可选 `dependencies` 与 `graphs` 数组，缺省均为空。`dependencies[]` 是精确数字版本的 `{id,version}`，最多 256 个唯一软件包 ID；拒绝自依赖、循环及版本冲突。依赖不会隐式选择源码检出。`graphs[]` 最多 64 项，包含唯一且符合部署名规则的 `id`、`description`（最多 1024 个 UTF-8 字节）、包内相对 `path` 和 64 位十六进制 `sha256`。路径必须指向包内普通文件，不含符号链接、空分量、`.` 或 `..`。导入验证摘要、受支持图格式和软件包引用，图最大 1 MiB。完整图作为草稿贡献，与复用节点集分开；导入保留原字节，不覆盖现有池名称，也不授予 Apply/Run 权限。

**磁盘上界：** 每个资产可声明无符号字节上界 `unpacked_size_bytes`，解包时强制执行。省略表示未知，不表示零。安装预览汇总下载量和可用空间；任何选中归档缺少上界时，安装及峰值空间上界均未知。源码构建空间未知。先解析依赖并展示完整下载/磁盘预览，再请求批准；批准摘要绑定所选计划。

模式 `0.2.1` 新增 `node_contributions.runtime_services[]` 和 `package_config`。每项服务声明 ID、包内相对入口、有界参数（仅展开 `${socket}`）、配置服务类型和贡献节点类型 ID。`package_config` 使用 SHA-256 摘要绑定包内相对 JSON 描述符与 TOML 模板。描述符契约为 `isos.package-config@v1`，模式为 `0.1.0`；其 `package`、`host` 和 `services.<instance>` 节包含类型化字段与中英文标签和说明。本地 TOML 按部署和精确包版本存储在已验证归档之外。配置未变化时不会生成新修订；编辑被拒绝时保留已保存的修订。HTTP `packages/config` 端点返回描述符、TOML、解析值和修订号；带修订号的 `PUT` 保存，`packages/config/validate` 只校验而不保存。

发行包可在有界的所有者扩展中包含不透明元数据。IsOS 不把这些元数据解释为场景、设备、运行库或适配器权限。所属核心在宣布就绪前验证其语义。[进程契约](#process)定义通用贡献字段。

软件包 ID 是稳定的 `namespace/name`，版本是精确锁定。新版本拥有独立的收据和载荷，因此安装新版本不会替换旧锁定或改写已保存图。软件包类别与发布者名称不选择运行时解析器。贡献节点类型的核心前缀须与声明的所有者一致；托管进程位于自身核心的 `process` 层。受限支持的 IsOS 外部 UI 工作进程改用[进程贡献](#process)所述的 `isos/ui` 位置。历史收据仍可读取，但跨所有者的进程位置会在准入时被拒绝。

```json
{
  "contract": "isos.package@v1",
  "schema_version": "0.2.2",
  "id": "vendor/sample-a",
  "kind": "component",
  "version": "1.2.3",
  "source_commit": "0000000000000000000000000000000000000000",
  "node_contributions": {
    "node_types": [],
    "libraries": [],
    "port_routes": [],
    "bridge_adapters": [],
    "processes": [],
    "node_sets": []
  },
  "assets": [
    {
      "os": "linux",
      "arch": "x86_64",
      "url": "https://github.com/vendor/sample-a/releases/download/v1.2.3/sample-a.tar.gz",
      "size_bytes": 1,
      "sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
    }
  ]
}
```

空列表示例只说明结构；准入还要求选中的注册类型和声明的所有者能力。[CLI 发布流程][doc:design.isos.pkg]与软件包准入分开。

<a id="release--软件包自带的配置表单"></a><a id="release--package-owned-configuration-form"></a>

### 软件包自带的配置表单

发布者可以在已验证发行清单中加入 `package_config`，让 Web 软件包详情显示配置字段。`descriptor` 和 `template` 都是包内相对文件，发行清单分别以 SHA-256 绑定其内容。IsOS 通过 `GET /api/isos/v1/packages/config?id=<id>&version=<version>` 返回已验证的描述符；Web 客户端无需软件包专用代码即可呈现字段。描述符提供中英文节标题、字段标签、说明及可选提示。软件包专用文案和范围应放在这里；变更后须发布新的精确版本。已安装版本继续使用自身原有的已验证描述符。

JSON 描述符包含 `contract:"isos.package-config@v1"`、`schema_version:"0.1.0"` 和 `sections[]`。每节有唯一的 `id`（`package`、`host` 或 `services.<instance>`）、中英文 `label` 与 `description`，以及 `fields[]`。每个字段有唯一的 slug `name`、`type`（`string`、`integer`、`boolean`、`directory`、`file` 或 `enum`）、`required`、中英文 `label` 和 `description`，以及可选的中英文 `note`。整数字段可声明 `min` 和 `max`；表单把它们用作输入范围，IsOS 在保存时校验。`default` 可填充初始空白输入，但软件包的 TOML 模板必须包含实际配置值：仅声明默认值不会将其写入 TOML 或传给所有者。文件和目录值须为绝对路径；选中服务所需路径必须存在且类型匹配。运行服务及其环境模板只能引用已声明的配置字段。

对于有界字符串选择器，声明 `"type":"enum"` 和非空 `options` 数组，每项为 `{ "value": "stable-id", "label": { "en": "Display name", "cn": "显示名称" } }`。值必须为互不相同的非空字符串，中英文标签均不得为空。枚举不能使用数值边界，可选 `default` 必须匹配某个选项。IsOS 拒绝选项之外的 TOML 值，包括通过原始 TOML 视图或 CLI 编辑的值。默认值只初始化表单；要使配置生效，仍须在 TOML 模板中写入所需值。

可选的 `setup` 对象可以为交互式 CLI 配置指定包内已验证的相对可执行文件。它声明与 `services.<instance>` 节匹配的 `service`、`entrypoint`、中英文 `prompt`，以及指向已声明本机文件或目录字段的 `outputs`。若任一输出路径缺失，`isos pkg configure <pin> --service <instance>` 会在运行辅助程序前询问。辅助程序接收部署专用数据目录和输出 JSON 路径，只写入已声明的绝对路径；IsOS 校验路径类型，并在保存前把填充后的 TOML 交给编辑器。拒绝下载时仍可手动配置。非交互式配置和 Web 表单不执行辅助程序。

例如，软件包可在 `services.camera` 节声明 `"name":"width"`、`"min":64`、`"max":2048` 的整数字段及中英文标签和说明，并在模板的 `[services.camera]` 中设置 `width = 1280`。软件包所有者仍须按自己的相机实现验证该值。UI 和 IsOS 不赋予该字段相机语义。[软件包配置 API][doc:interfaces.server.isos.packages-http-api]支持读取、校验及带修订检查的保存；配置按部署和精确包版本存储，与节点图草稿分离。配置变更保存后，需要在下次 Run 前重新 Apply。

以下精简描述符和模板展示这两个文件；发行清单须绑定其准确路径及摘要：

```json
{
  "contract": "isos.package-config@v1",
  "schema_version": "0.1.0",
  "sections": [
    {
      "id": "package",
      "label": {
        "en": "Package",
        "cn": "软件包"
      },
      "description": {
        "en": "Exact pin identity.",
        "cn": "精确版本标识。"
      },
      "fields": [
        {
          "name": "id",
          "type": "string",
          "required": true,
          "label": {
            "en": "Package ID",
            "cn": "软件包标识"
          },
          "description": {
            "en": "Must match the release ID.",
            "cn": "须与发行包标识一致。"
          }
        }
      ]
    },
    {
      "id": "services.camera",
      "label": {
        "en": "Camera service",
        "cn": "相机服务"
      },
      "description": {
        "en": "Camera settings.",
        "cn": "相机设置。"
      },
      "fields": [
        {
          "name": "width",
          "type": "integer",
          "required": true,
          "min": 64,
          "max": 2048,
          "label": {
            "en": "Width (px)",
            "cn": "宽度（像素）"
          },
          "description": {
            "en": "Frame width.",
            "cn": "画面宽度。"
          }
        }
      ]
    }
  ]
}
```

```toml
[package]
id = "vendor/camera"

[services.camera]
width = 1280
```

<a id="release--运行服务字段021"></a>

### 运行服务字段（`0.2.1`）

服务可以声明 `resources[]`，沿用进程的 `{setting,kind,descriptor}` 已验证资源目录引用。参数可以包含 `${socket}` 或匹配的 `${resource.<setting>.path}`。`environment[]` 包含有界的 `{name,value}` 项；值可以展开 `${config.host.<field>}`、`${config.service.<field>}`、`${generation_id}` 和 `${selected_nodes.settings_json}`。最后一个模板展开为以所选设备 ID 为键的 JSON 对象，只包含 `required_node_settings` 列出的设置。未知模板和保留环境变量名会被拒绝。只有 EOS 硬件节点以精确包版本和 `service_instance` 选中服务时，服务才会启动。

`runtime_services[].required_node_settings` 是可选映射：键为服务节点类型 ID，值为该类型已声明的非空设置名称列表。Apply 和 Run 时，该类型的每个已选节点都必须提供这些设置。Apply 时节点类型设置模式还会校验值类型及范围。设置保存在图节点上；修改后重新 Apply，并在下次 Run 生效。

Apply 记录所选服务实例及部署本地 TOML 的 SHA-256。Run 和 Restart 将其与选中代次比较；配置变化后必须重新 Apply。IsOS 在 EOS 就绪前按精确包版本和服务实例各启动一次服务，并在 Run 请求中向 EOS 传递私有套接字和服务代次。图作者不能填写套接字和可执行文件路径。EOS 的 Stop 证明先于 IsOS 终止和回收服务子进程；未确认的子进程退出报告为未知。

`runtime_services[].requirements[]` 项包含 `{path,kind}`。`kind` 为 `file` 或 `directory`；`path` 以 `${config.host.<field>}` 或 `${config.service.<field>}` 开头，可以带相对后缀。IsOS 对每条已选路径做规范化。对于文件，Apply 代次记录内容 SHA-256，并在 Run 和 Restart 比较，因此替换本地库后必须重新 Apply。这是通用包元数据；具体包选择需要固定的本地文件。

<a id="resources"></a><a id="resources--通用软件包资源"></a><a id="doc-sdk-package-generic-package-resources"></a>

## 通用软件包资源

[English][doc:sdk.package.generic-package-resources:en] · [发行包](#release) · [进程](#process)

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

[English][doc:sdk.package.generic-process-contribution:en] · [资源](#resources) · [所有者交接][doc:interfaces.server.isos.bound-package-process-handoff]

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

<a id="verification"></a><a id="verification--已验证软件包准入"></a><a id="doc-sdk-package-verified-package-admission"></a>

## 已验证软件包准入

[English][doc:sdk.package.verified-package-admission:en] · [发行包](#release) · [资源](#resources)

安装验证一个精确 `{id,version}` 发行包与工件，然后原子发布收据和载荷。本地链接冻结被接受元数据与载荷指纹；链接字节变化后必须明确重新链接。使用 `pkg install --source <绝对源码路径> --allow-source-build` 安装的软件包将源码检出记录为 `local_source`。开发安装与显式源码刷新构建磁盘当前文件，包括未提交修改，不要求 Git 身份。Apply 和 Run 验证并复用已准备的软件包字节；源码变化后先显式准备，再 Apply。构建失败将拒绝本次操作，保留旧软件包。已发布软件包仍按精确版本和字节摘要锁定。图未锁定的无关已安装软件包不能阻止该图。

准入采用单一顺序：精确锁定 → 发行契约及载荷收据 → 注册节点类型与位置 → 所声明资源 ID 和受控文件摘要 → 所有者与生命周期能力 → 绑定运行的交接。锁定收集器覆盖所有受支持的图位置，重复诊断按规范图指针排序。不存在软件包特定优先级或后备解析器。

| 失败 | 结果 | 状态影响 |
| --- | --- | --- |
| 缺少必需的通用贡献 | `unsupported_package_contract` | 不更改保存的图或活动运行。 |
| 发行包无效、不安全路径、符号链接、摘要不符或元数据过大 | 带图指针和阶段的有界软件包诊断 | 不发生部分安装或替换。 |
| 未知注册类型、位置、所有者或适配器 | 类型化准入诊断 | 不启动子进程，不发布图。 |
| 未知资源 ID 或资源字节变化 | 类型化资源诊断 | 不启动子进程，不发布图。 |
| 保存修订或运行栅栏过期 | 冲突诊断 | 不替换活动运行。 |

直接安装/链接错误使用空图指针；图上错误使用实际选中节点的指针。诊断包含稳定代码、阶段、精确锁定、净化消息及规范指针，不泄露本地路径、原始元数据或秘密。响应封套见[HTTP 软件包][doc:interfaces.server.isos.packages-http-api]。

<a id="verification--读取器与功能预检"></a><a id="doc-sdk-package-reader-and-feature-preflight"></a>

### 读取器与功能预检

IsOS 在 Apply、Run 与 Restart 前检查选中的可执行文件及其精确已验证软件包贡献。产品版本、其他检出、可执行路径本身或软件包类型后缀都不能证明支持。能力探测有界、不启动运行时，并必须描述实际启动字节。可执行文件、解释器、模块树、软件包收据或生成修订变化时阻止替换。解释器缺失不会触发 `uv sync` 或其他引导。外部设置响应使用模式 3；IsOS 自有 HTTP 契约独立使用 `"0.1.0"`。

<a id="verification--读取器身份字段"></a>

### 读取器身份字段

| 字段 | JSON 类型 / 单位 | 用途、缺省及验证 |
| --- | --- | --- |
| `supported_graph_versions` | 非空唯一字符串数组 / 图版本 | 选中二进制实际读取的精确版本。选中读取器声明支持图版本时必需。 |
| `supported_node_type_versions` | 非空唯一字符串数组 / 类型后缀 | 二进制读取的精确后缀；不足以准入完整类型 ID。 |
| `supported_node_types` | 唯一完整 ID 数组 / 类型 | 读取器实现的内建 ID。贡献类型还需要已验证精确软件包锁定和所有者目录。 |
| `features` | 唯一 ASCII 字符串数组 / 能力 | 该二进制实际能力。缺失表示空集；所需能力随后失败。 |
| `binary` | 字符串 / 选中可执行身份 | 运行时 `--capabilities` 角色，例如 `aether-runtime`；设置使用 `core`。 |
| `product_version` | 非空字符串 / 发行版本 | 仅用于展示与来源，不是兼容性判据。 |
| `setup_schema_version` | 整数 / 外部设置模式 | 当前选中设置身份必须为 `3`。 |

IsOS 在消费合并所有者目录前检查图结构、精确锁定和经过验证的贡献。随后依据选中的设置读取器、图读取运行时及传输子进程检查图/类型版本与所需功能。`package-process-v1` 贡献需要所有者能力；选中运行时还可能根据已准入图要求 `managed-control-grants`、`managed-config-v1` 或 `eos-gateway-client-v2`。缺少功能时在启动前阻止。所有者声明功能不证明就绪；健康状态另行检查。诊断按规范图路径、二进制角色及功能 ID 排序。

当选中软件包声明 `compatibility.required_owner_capabilities` 时，IsOS 将每项 EI 或 EOS 要求与精确选中的所有者能力回复比较。管理器为 IsOS 所属配置扩展支持 `node-extensions-v1`，其他不受支持的外部节点能力要求仍被拒绝。缺少能力会在启动前拒绝所选锁定。验证发行包时检查所声明的 IsOS 版本范围；该范围不能代替选中所有者的能力证明。

<a id="verification--诊断字段"></a>

### 诊断字段

| 字段 | JSON 类型 / 单位 | 用途与验证 |
| --- | --- | --- |
| `code` | 稳定字符串 / 失败 | 为 `reader_identity_invalid`、`reader_graph_unsupported`、`reader_type_unsupported`、`reader_feature_unsupported`、`reader_binary_mismatch` 或 `reader_package_pin_mismatch`。 |
| `path` | JSON 指针 / 图字段 | 精确选中类型/软件包或 `/version`；选中子进程错误可用 `/settings/role`。 |
| `message` | 有界字符串 / 修复文本 | 净化后的操作，不含原始 stderr、本地路径或秘密。 |
| `stage` | `graph`、`package`、`reader`、`feature` / 阶段 | 标识失败的准入步骤。 |
| `reader.core`、`.binary`、`.binary_sha256` | 字符串及可选 64 位十六进制 / 选中二进制 | 精确选中所有者、可执行身份及字节来源。 |
| `reader.requested` | 对象 / 请求声明 | 适用的图版本、完整类型、功能及精确软件包锁定；不适用值为 null。 |
| `reader.supported` | 对象 / 已声明能力 | 排序后的图版本、类型版本、完整 ID 及功能；不可信声明为空数组。 |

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
| `processes` | 注册进程类型、验证入口、生命周期适配器、参数、资源和主机输入；见[进程契约](#process)。 |
| `runtime_services` | 选中的服务可执行文件、节点类型、本地配置和资源要求；见[服务字段](#release--运行服务字段021)。 |
| `node_sets` | 可复用节点模板和参数绑定，仅是编写材料，不替代生成图的验证。精确 `NodeSet`、`NodeParameter`、`NodeTemplate` 字段由上述源码定义。 |

收据是管理器拥有的验证证据，不是另一份发布者清单。当前表示为 [`Receipt`](../../../crates/isos/src/domain/packages/mod.rs)；作者提供发行元数据与载荷，IsOS 验证后才写入收据。不可手工编辑收据来接受变化的字节。[软件包指南][doc:packages]说明安装、本地链接、源码刷新和恢复，[注册设计][doc:design.isos.pkg]说明内部暂存与原子发布。

<a id="source-build"></a>

## 源码构建与检查发布

`pkg install --source` 与 `pkg check` 要求包检出根目录提供普通可执行 `build.sh`。IsOS 以检出为工作目录执行，传入 `--output <absolute-directory>`，选择版本时再传入 `--version <exact-version>`；check 总是传入两者。没有按包名指定的特殊构建命令。输出目录须包含普通 `release.json`，以及清单中主机选中资产 URL 文件名对应的归档。归档内库/资源路径必须匹配声明；资产长度、归档 SHA-256 和文件摘要必须取自实际字节。

开发源码安装接受无 Git 的普通源码目录，构建磁盘当前内容。选择 `source` 时不传 `--version` 构建参数；输出清单仍提供数值构建版本和格式有效的 `source_commit`，开发安装不将其与 HEAD 比较。源码安装经过普通归档验证后才发布本地回执。检查发布仍更严格：`pkg check` 要求干净 Git 检出，构建前后保持相同且干净的 HEAD，且 `source_commit` 匹配。资格检查构建输出放在源码外或正确忽略的目录。开发构建失败保留旧候选。

当前检查发布只接受规范 `0.2.x`，要求从 `0.2.0` 开始连续的 `v0.2.x` 下一标签，且精确目录版本未被使用。源码/发布 URL 标明包 GitHub 仓库及精确不可变版本标签。`pkg check` 要求空绝对输出目录，记录 `build.log`，验证并安装到隔离存储，执行必需 ABI/准入/运行重放；全部门槛通过后才生成资格证据。schema `0.2.1` 候选要求 `--package-config`，重放图覆盖所有声明的运行服务；旧 schema 检查拒绝该选项。schema `0.2.2` 仅在清单声明 `package_config` 时要求 `--package-config`，否则拒绝该选项。其检查发布仍使用现有面向服务的托管重放，不能满足重放的候选会被拒绝。

服务资格重放使用保存格式 `0.2.1`，每个重放图恰有一个 EOS 实例。重放验证所选服务预设的完整设备集合，Apply 规范保存字节，并将就绪、观测、命令及日志请求路由到该实例。重复 `--graph` 以覆盖所有声明服务。旧 schema `0.2.0` 进程重放保留 `0.2.1` 归属方投影，不构成服务资格。

纯 EI／原生 v1 扩展包可通过受支持归属方接口安装、链接和运行，但当前没有受支持的检查发布重放。因此本地链接清单可结构有效，却尚不满足更严格的检查发布门槛。

模式 `0.2.2` 的原生资格探测读取显式实现 ABI；同一库若同时声明 v1 与 v2，则不能以单次探测冒充完整资格证明。

`pkg release --checked` 消费并复查记录的候选，不重建不同字节。直接 `upload`/`publish` 拒绝 schema `0.2.0`、`0.2.1`、`0.2.2`，只保留旧版兼容。命令、认证与恢复见[包操作][doc:packages.qualification-and-publication]。SDK 主入口原生示例验证本地注册，不代表发布或可运行图路线。

<a id="minimal-native-release-example"></a><a id="doc-sdk-package-minimal-native-release-example"></a>

## 最小原生发行示例

最小原生贡献需要一个库、一份类型声明和发行清单。下例遵循 [`release.rs`](../../../crates/isos/src/domain/registry/release.rs) 中的 EI 原生发行验证夹具，刻意不声明端口，以展示注册和生命周期而不声称支持图数据路由。仓库的 [`demo_stage.c`](../../../ei/native/demo_stage.c) 提供可改写的最小 v1 生命周期实现。

```text
payload/
└── lib/
    └── custom.so
release.json
```

为选中的核心编译相同 Linux 架构的库：

```sh
mkdir -p payload/lib
cc -shared -fPIC -I contract/node ei/native/demo_stage.c -o payload/lib/custom.so
sha256sum payload/lib/custom.so
```

此命令以仓库检出作为源码参考；独立软件包可保存公开头文件并编写自己的实现。库导出 `isos_node_v1`；`create` 接收准入配置，`start` 进入就绪状态，`health` 报告状态，`stop` 必须在销毁前停止所有活动。本类型没有端口，因此不会使用示例的回显回调。

```json
{
  "contract": "isos.package@v1",
  "schema_version": "0.2.2",
  "id": "vendor/custom",
  "kind": "component",
  "version": "1.0.0",
  "source_commit": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "node_contributions": {
    "libraries": [
      {
        "path": "lib/custom.so",
        "sha256": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"
      }
    ],
    "node_types": [
      {
        "id": "ei.cognition.custom.filter@v0.2",
        "core": "ei",
        "layer": "cognition",
        "group": "custom",
        "kind": "software",
        "description": "Community filter lifecycle example",
        "lifecycle": "internal",
        "capabilities": [],
        "settings": [],
        "inputs": [],
        "outputs": [],
        "implementation": {
          "kind": "native_plugin",
          "abi": "isos_node_v1",
          "library": "lib/custom.so"
        }
      }
    ]
  },
  "assets": [
    {
      "os": "linux",
      "arch": "x86_64",
      "url": "https://github.com/vendor/custom/releases/download/v1.0.0/custom.tar.gz",
      "size_bytes": 1,
      "sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
    }
  ]
}
```

将示例提交和摘要替换为真实源码提交与编译产物摘要。发行清单即使用于本地链接，也必须至少声明一个匹配宿主的资源。将示例 URL、大小和归档摘要替换为真实发行元数据，并按目标架构填写，而不是固定假设 `x86_64`。按[软件包操作][doc:packages]中的 CLI 清单/载荷选项链接或安装验证后的发行版。本地库变化后需要重新链接，直接编辑已链接载荷不会授权新字节。

验证后，在已有图的 `nodes` 映射中加入下列条目，并保留必需的机器人和 EOS 实例外层结构：

```json
{
  "ei/cognition/custom/filter": {
    "node_type": "ei.cognition.custom.filter@v0.2",
    "label": "Custom filter",
    "package": {
      "id": "vendor/custom",
      "version": "1.0.0"
    }
  }
}
```

这是 `nodes` 片段，不是完整图。映射键就是实例身份，不要再写冗余 `id`。软件包固定版本精确选择声明的发行版。IsOS 在准入前检查 EI 读取器、库字节、实现支持、位置和设置。完整结构与迁移规则见[节点配置][doc:sdk.node.node-profile-in-the-saved-graph]。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [软件包与扩展 SDK][doc:sdk]

**深入阅读：**

- [P01 冻结验证用例][doc:crates.isos.tests.fixtures.package-verification]
- [读取器特性用例][doc:crates.isos.tests.fixtures.reader-features]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：api/sdk</summary>

浏览本目录的文档及下级目录。

- [上级目录](../README_cn.md)
- 同级文档：
  - [EOS 节点与技能 SDK](eos_cn.md)
  - [IsOS 共享基础](foundation_cn.md)
  - [共享 CPU 桥接基础设施](infra_cn.md)
  - [IsOS 节点 SDK 与外部工作进程](isos_cn.md)
  - [原生插件 C ABI](native_cn.md)
  - [节点编写、图配置与注册](node_cn.md)
- 下级目录：
  - [ei/](ei/)
  - [eos/](eos/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:crates.isos.tests.fixtures.package-verification]: <../../../crates/isos/tests/fixtures/package_verification/README_cn.md>
[doc:crates.isos.tests.fixtures.reader-features]: <../../../crates/isos/tests/fixtures/reader_features/README_cn.md>
[doc:design.isos.pkg]: <../../core/isos/pkg_cn.md>
[doc:interfaces.server.isos.bound-package-process-handoff]: <../server/isos_cn.md#doc-interfaces-server-isos-bound-package-process-handoff>
[doc:interfaces.server.isos.packages-http-api]: <../server/isos_cn.md#doc-interfaces-server-isos-packages-http-api>
[doc:packages]: <../../package_cn.md>
[doc:packages.qualification-and-publication]: <../../package_cn.md#doc-packages-qualification-and-publication>
[doc:project]: <../../../README_cn.md>
[doc:sdk]: <../sdk_cn.md>
[doc:sdk.eos]: <eos_cn.md>
[doc:sdk.isos]: <isos_cn.md>
[doc:sdk.native]: <native_cn.md>
[doc:sdk.node.graph-edges]: <node_cn.md#doc-sdk-node-graph-edges>
[doc:sdk.node.namespaces]: <node_cn.md#doc-sdk-node-namespaces>
[doc:sdk.node.node-data-types]: <node_cn.md#doc-sdk-node-node-data-types>
[doc:sdk.node.node-profile-in-the-saved-graph]: <node_cn.md#doc-sdk-node-node-profile-in-the-saved-graph>
[doc:sdk.node.type]: <node_cn.md#doc-sdk-node-type>
[doc:sdk.node.versioned-node-extensions]: <node_cn.md#doc-sdk-node-versioned-node-extensions>
[doc:sdk.package.generic-package-resources:en]: <../../../docs/api/sdk/package.md#doc-sdk-package-generic-package-resources>
[doc:sdk.package.generic-process-contribution:en]: <../../../docs/api/sdk/package.md#doc-sdk-package-generic-process-contribution>
[doc:sdk.package.package-release-contract:en]: <../../../docs/api/sdk/package.md#doc-sdk-package-package-release-contract>
[doc:sdk.package.verified-package-admission:en]: <../../../docs/api/sdk/package.md#doc-sdk-package-verified-package-admission>
[doc:sdk.package:en]: <../../../docs/api/sdk/package.md>
<!-- doc-links:end -->
