# 软件包发行清单

[English][doc:sdk.package.manifest:en] · [软件包概览][doc:sdk.package]

从这里开始声明精确发行版及其资产、来源和依赖。

<a id="release"></a><a id="release--软件包发行契约"></a><a id="doc-sdk-package-package-release-contract"></a>

`isos.package@v1` 是活动的 IsOS 贡献身份。发行模式 `0.2.4` 支持带 UUID 的依赖。官方 Package Center 仅交换模式 `0.2.4` 的清单。本地验证和独立来源仍可读取较早受支持的 `0.2.3`、`0.2.2`、`0.2.1`、`0.2.0` 和 `0.1.0`，并保留其原有锁定语义。`node_contributions` 声明注册节点类型、Linux `.so` 库、外部接口、路由、进程、资源、数据类型和节点集。IsOS 仅通过精确 `{id,version}` 锁定读取发行包。选中的软件包类型在 Apply、Run 或 Restart 前必须由该已验证发行包声明；运行时服务的类型列表本身不会注册类型。含有通用 EOS 硬件名称的历史发行包仍可读取，但 Apply 需要实际的已验证类型声明。

含节点扩展类型的发行版必须使用清单 schema `0.2.2` 至 `0.2.4`，并在 `compatibility.required_owner_capabilities` 中为每个受影响类型核心要求 `node-extensions-v1`。schema `0.2.2` 要求严格节点扩展准入，旧管理器在忽略未知声明字段之前就会因不支持清单 schema 而拒绝。能力检查进一步阻止新配置契约交付给不支持的归属方，见[节点扩展][doc:sdk.node.versioned-node-extensions]。旧部署保留原精确 pin。

| 字段 | 类型 / 单位 | 用途与验证 | 缺省值 |
| --- | --- | --- | --- |
| `contract` | 字符串 / 身份 | 必须为 `isos.package@v1`。 | 必填。 |
| `schema_version` | 字符串 / 版本 | 带 UUID 的依赖使用 `0.2.4`。较早受支持的模式为 `0.2.3`、`0.2.2`、`0.2.1`、`0.2.0` 和 `0.1.0`。 | 必填。 |
| `id`, `version` | 字符串 / 精确软件包锁定 | 规范包 ID 和精确发行版本；不推断最新版。 | 必填。 |
| `kind` | 字符串 / 目录类别 | 用于发现的有界稳定描述符；仅为元数据，不选择行为或解析器。 | 必填。 |
| `source_commit` | 40 位十六进制字符串 / Git 提交 | 发布来源；独立于载荷摘要。 | 必填。 |
| `description`, `license`, `source_url`, `release_url` | 字符串 / 显示文本或 URL | 仅用于目录元数据；不能授予运行时能力。 | 可选，缺省为空。 |
| `contracts` | 字符串数组 / 身份 | 声明外部能力；所有者准入仍需验证。 | 可选，缺省空数组。 |
| `compatibility` | 对象 / 适配边界 | `isos_min_inclusive` 与 `isos_max_exclusive` 是 SemVer 边界；`required_owner_capabilities[]` 包含唯一的 `{owner,capability}` 对，所有者为 `isos`、`ei` 或 `eos`。IsOS 拒绝不兼容的已安装构建；选中的所有者须在启动前声明所需能力。 | 既有发行包可省略。 |
| `node_contributions` | 对象 / 声明 | 类型、库、进程、数据类型、路由、桥接和节点集；IsOS 验证结构与所有权。 | Apply/Run 必需。 |
| `assets` | 数组 / 候选工件 | 按主机匹配的有界下载候选，包含 URL、字节长度和 SHA-256。 | 归档安装必需。 |

**依赖。** 模式 `0.2.3` 最多接受 256 个精确的 `{id,version}` 锁定。模式 `0.2.4` 要求所有依赖均使用 `{id,version,uuid}`，其中版本为精确的 SemVer，UUID 为小写规范 UUIDv4。父发行版在 `contracts` 中声明自身 UUID，并包含由摘要绑定的谱系文件。IsOS 拒绝重复的依赖 ID 或 UUID、自依赖、循环及版本冲突。对于带 UUID 的依赖，IsOS 复用谱系匹配的已验证本地发行版，或从选定的软件包中心签名索引解析。缺失的 UUID 锁定不会触发源码构建，也不会从旧目录下载。依赖数组缺省为空。通过签名 Center 安装到 UUID 存储时，历史 ID 须由所选第 2 版 Center 提供与声明的 UUID 和版本相符的签名名称绑定及发行版绑定。管理器在父包的安装回执中记录规范目标，发行清单保留原始依赖声明。

**完整图。** 模式 `0.2.3` 与 `0.2.4` 支持可选的 `graphs` 数组，缺省为空。`graphs[]` 最多 64 项，包含唯一且符合部署名规则的 `id`、`description`（最多 1024 个 UTF-8 字节）、包内相对 `path` 和 64 位十六进制 `sha256`。路径必须指向包内普通文件，不含符号链接、空分量、`.` 或 `..`。导入验证摘要、受支持图格式和软件包引用，图最大 1 MiB。完整图作为草稿贡献，与复用节点集分开；导入保留原字节，不覆盖现有池名称，也不授予 Apply/Run 权限。

**可选谱系声明。** 发行版可以在 `contracts` 中声明 `isos.package-lineage.v1`，并在每个资产的根目录包含 `package-lineage.json`。该 JSON 对象仅包含 `contract`（同一身份）、`id`、数字 `version`（两者与发行版匹配）及 `uuid`（跨发行版保留的小写规范 UUIDv4）。清单通过所选归档的 SHA-256 绑定该文件。本地链接则由验证回执中的载荷指纹绑定。IsOS 验证文件并在已安装清单中提供 `package_uuid`。刷新已记录 UUID 的源码槽位时要求该 UUID 一致。保存图仍使用精确的 `{id,version}` 锁定。模式 `0.2.4` 还会校验各依赖的 UUID。发布者授权与目录信任独立于此声明。没有声明的现有发行版保留原有行为，旧版读取器仍可使用相同的发行清单信封。

新生成的模板还会在 `contracts` 中声明 `isos.package-uuid.<uuid>`。IsOS 将其与绑定摘要的谱系文件比对。支持登记的 Package Center 可在发布前将声明的 UUID 与发布者绑定比对。只声明原有谱系令牌的已安装归档仍可读取。验证发行闭包的绑定见[图谱系绑定][doc:sdk.node.requirements]。

**旧发行版回执。** 接纳经过审查的旧清单时，安装 schema 4 UUID 回执并保留原发行版字节。回执新增 `historical_attestation_sha256`，记录由管理器保存的 `historical-attestation.json` 文件摘要。该辅助文件保存精确签名的审查证明及 Center 公钥。离线核对证明签名和精确引用时，比对已存 UUID 授权、回执及清单。若旧载荷内含 UUID 声明，必须与经审查的 UUID 一致。接纳保留原发行版模式、归档内容和具名回执。获取和迁移流程见[软件包操作][doc:packages]。

**Center 授权连续性。** `isos.package-origin-transfer@v1` 签名载荷除 `contract` 外，还包含 `uuid`、正整数 `sequence`、`previous_sha256`、`from`、`to` 和 `releases`。每个授权对象包含来源 ID 与 `key_id`，后者是原始 Ed25519 公钥的小写 SHA-256 摘要。发行版映射将每个已发布的精确版本关联到经验证的规范清单 SHA-256。保留所有此前承诺的发行版及其原摘要，并包含交出授权的 Center 所发布的全部发行版。IsOS 对兼容的签名索引清单返回 `receipt_manifest_sha256`，已安装回执中对应字段为 `release_sha256`。首次序号为 1，前序为空。后续载荷使用上一次已接受证明的摘要及下一个序号。

移交经审查的旧发行版时使用 `isos.package-origin-transfer@v2`，保留原有字段并增加必需的 `historical_reviews` 映射。键为已出现在 `releases` 中的精确版本。值是紧凑且按键排序的 JSON 的小写 SHA-256，JSON 仅包含获批绑定中的 `id`、`version`、`uuid`、`manifest_sha256`、`review_id` 和 `evidence_sha256`。原清单由其摘要覆盖。后续交接均须保留已接受的映射。第 1 版读取器拒绝第 2 版，不含审查承诺的交接仍可使用第 1 版。

使用两把密钥对确切的 UTF-8 载荷字节签名。JSON 封装中的 `payload`、`from_signature` 和 `to_signature` 使用带填充的标准 base64，`from_public_key` 和 `to_public_key` 使用小写十六进制。IsOS 报告的证明摘要按 `payload`、`from_public_key`、`to_public_key`、`from_signature`、`to_signature` 字段顺序对紧凑封装求哈希。证明不能把授权交回已退役的来源与密钥组合。IsOS 以 UUID 存储原有的信任根验证链，并将链保留在授权记录中。已交接的存储需要支持授权记录模式 2 的读取器。批准与精确图绑定恢复见[软件包操作][doc:packages]。

移动检出目录或通过克隆向上游包贡献时，请保留 UUID。独立派生的软件包使用独立的软件包 ID 和 UUID。IsOS 在私有检出绑定中记录已验证的 UUID。移动已登记检出目录的操作见[软件包操作][doc:packages]。

**磁盘上界：** 每个资产可声明无符号字节上界 `unpacked_size_bytes`，解包时强制执行。省略表示未知，不表示零。安装预览汇总下载量和可用空间；任何选中归档缺少上界时，安装及峰值空间上界均未知。源码构建空间未知。先解析依赖并展示完整下载/磁盘预览，再请求批准；批准摘要绑定所选计划。

模式 `0.2.1` 新增 `node_contributions.runtime_services[]` 和 `package_config`。每项服务声明 ID、包内相对入口、有界参数（仅展开 `${socket}`）、配置服务类型和贡献节点类型 ID。`package_config` 使用 SHA-256 摘要绑定包内相对 JSON 描述符与 TOML 模板。描述符契约为 `isos.package-config@v1`，模式为 `0.1.0`；其 `package`、`host` 和 `services.<instance>` 节包含类型化字段与中英文标签和说明。本地 TOML 按部署和精确包版本存储在已验证归档之外。配置未变化时不会生成新修订；编辑被拒绝时保留已保存的修订。HTTP `packages/config` 端点返回描述符、TOML、解析值和修订号；带修订号的 `PUT` 保存，`packages/config/validate` 只校验而不保存。

发行包可在有界的所有者扩展中包含不透明元数据。IsOS 不把这些元数据解释为场景、设备、运行库或适配器权限。所属核心在宣布就绪前验证其语义。[进程契约][doc:sdk.package.generic-process-contribution]定义通用贡献字段。

软件包 ID 是稳定的 `namespace/name`，版本是精确锁定。新版本拥有独立的收据和载荷，因此安装新版本不会替换旧锁定或改写已保存图。软件包类别与发布者名称不选择运行时解析器。贡献节点类型的核心前缀须与声明的所有者一致；托管进程位于自身核心的 `process` 层。受限支持的 IsOS 外部 UI 工作进程改用[进程贡献][doc:sdk.package.generic-process-contribution]所述的 `isos/ui` 位置。历史收据仍可读取，但跨所有者的进程位置会在准入时被拒绝。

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
  "assets": [{"os": "linux", "arch": "x86_64", "url": "https://github.com/vendor/sample-a/releases/download/v1.2.3/sample-a.tar.gz", "size_bytes": 1, "sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"}]
}
```

空列表示例只说明结构；准入还要求选中的注册类型和声明的所有者能力。[CLI 发布流程][doc:design.isos.pkg]与软件包准入分开。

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
  - [软件包贡献](contributions_cn.md)
  - [最小原生发行示例](native-example_cn.md)
  - [源码构建与检查发布](qualification_cn.md)
  - [软件包脚手架](scaffolds_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.isos.pkg]: <../../specs/core/isos/packages_cn.md>
[doc:packages]: <../../start/cli/packages_cn.md>
[doc:project]: <../../../README_cn.md>
[doc:sdk.node.requirements]: <../node/saved-instances_cn.md#doc-sdk-node-requirements>
[doc:sdk.node.versioned-node-extensions]: <../node/declaration_cn.md#doc-sdk-node-versioned-node-extensions>
[doc:sdk.package]: <../package_cn.md>
[doc:sdk.package.generic-process-contribution]: <contributions_cn.md#doc-sdk-package-generic-process-contribution>
[doc:sdk.package.manifest:en]: <../../../docs/api/package/manifest.md>
<!-- doc-links:end -->
