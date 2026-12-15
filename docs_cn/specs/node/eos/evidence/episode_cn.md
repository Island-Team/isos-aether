# 回合

[English][doc:node.eos-evidence.episode:en] | [系统架构][doc:system.overview] | [`recorder`](../../../../../crates/eos-builtin-nodes/evidence/episode/recorder.rs)

内置 Rust 节点 `eos.evidence.episode.recorder@v0.2` 将大小受限的运行元数据追加到由所有者提供的本地存储。

## 端口

<a id="doc-nodes-eos-evidence"></a><a id="direct-only-episode-recorder"></a>

调用方通过 Rust 库交换数据。目录端口使用 `none` / `declaration`。

**`record`**，输入，调用必需，仅声明，`evidence_record@v0.2`\
向该次运行的回合追加一条元数据记录。

**`gap`**，输出，直接返回，仅声明，`gap_record@v0.2`\
超过预算时返回累计丢失条数。

**`episode`**，输出，直接返回，仅声明，`episode_reference@v0.2`\
从 Stop 返回已刷盘的回合引用。

## 类型

所链接的契约定义 JSON v1 编码。示例使用 protobuf 文本记法展示取值。

**`record`**，`evidence_record@v0.2`，[注册载荷目录](../../../../../contract/foundation/schemas/node/payloads.json)

| 字段 | 类型及校验 | 单位 | 用途 | 缺省及兼容规则 |
| --- | --- | --- | --- | --- |
| `run_id, record_id, source_ref` | nonempty string ≤128 | — | 运行、记录和来源身份 | 必填；无默认值 |
| `source_time_ns` | integer ≥0 | ns | 源时间戳 | 必填；无默认值 |
| `kind` | `sample`, `command`, `event`, or `intervention` | — | 记录类别 | 必填；无默认值 |

```textproto
run_id: "run-001"
record_id: "record-001"
source_time_ns: 1000000000
kind: "sample"
source_ref: "sample-001"
```

**`gap`**，`gap_record@v0.2`，[注册载荷目录](../../../../../contract/foundation/schemas/node/payloads.json)

| 字段 | 类型及校验 | 单位 | 用途 | 缺省及兼容规则 |
| --- | --- | --- | --- | --- |
| `run_id, episode_id` | nonempty string ≤128 | — | 运行与受影响片段身份 | 必填；无默认值 |
| `lost_count` | integer ≥1 | records | 丢失记录数 | 必填；无默认值 |
| `reason` | `byte_budget` or `write_failure` | — | 缺口原因 | 必填；无默认值 |

```textproto
run_id: "run-001"
episode_id: "episode-001"
lost_count: 1
reason: "byte_budget"
```

**`episode`**，`episode_reference@v0.2`，[注册载荷目录](../../../../../contract/foundation/schemas/node/payloads.json)

| 字段 | 类型及校验 | 单位 | 用途 | 缺省及兼容规则 |
| --- | --- | --- | --- | --- |
| `run_id, episode_id` | nonempty string ≤128 | — | 运行与已刷盘片段身份 | 必填；无默认值 |
| `record_count` | integer ≥0 | records | 已刷盘记录数 | 必填；无默认值 |
| `sha256` | 64 lowercase hex characters | — | 追加式 JSONL 字节摘要 | 必填；无默认值 |

```textproto
run_id: "run-001"
episode_id: "episode-001"
record_count: 1
sha256: "acb41937facb649e780f9b134bbb5811c02b44b2ed4fe9fb7f956654c6197b00"
```

## 限制与安全

记录器按调用执行。图设置以 `isolated_node_graph_runtime_unavailable` 拒绝此类型。本地 Stop 成功时确认刷盘、关闭输入，并返回仅追加 JSONL 字节的摘要。

**`record`**。拒绝无效或重复的记录标识、无效的来源引用以及其他运行的记录。写入失败计入丢失条数、使健康状态降级并返回错误。

**`gap`**。会超出字节预算的记录产生 `byte_budget` 缺口。类型也允许 `write_failure`，本运行时遇到写入失败时会返回错误。

**`episode`**。刷盘或计算摘要失败时返回错误。成功的引用报告已写入的记录数。

没有图设置。调用方提供存储根目录、运行标识、回合标识和 128–16,777,216 字节的预算。

## 链接与验证

检查声明和[记录器实现](../../../../../crates/eos-builtin-nodes/evidence/episode/recorder/runtime.rs)。[Rust 直接调用库][doc:sdk.eos.library.isolated-eos-node-library]

<!-- doc-links:start -->
[doc:node.eos-evidence.episode:en]: <../../../../../docs/specs/node/eos/evidence/episode.md>
[doc:sdk.eos.library.isolated-eos-node-library]: <../../../core/eos/library_cn.md#doc-sdk-eos-library-isolated-eos-node-library>
[doc:system.overview]: <../../../../architecture_cn.md>
<!-- doc-links:end -->
