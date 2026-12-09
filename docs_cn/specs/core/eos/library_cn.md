# EOS 直接调用节点库

<a id="isolated_library_cn"></a><a id="isolated_library_cn--eos-隔离节点库"></a><a id="doc-sdk-eos-library-isolated-eos-node-library"></a>

## EOS 隔离节点库

EOS 目录包含六个可通过库接口直接调用的内建类型。它们列于 `catalog.direct_only_types`，不列于 `identity.supported_node_types`；普通图设置以 `isolated_node_graph_runtime_unavailable` 拒绝它们。每个输入在注册类型中均为可选，仅声明类型且没有目录路由。直接调用使用夹具测试所调用的 Rust 库 API。运行时所有者尚未提供调用路由。这些类型不出现在当前 9 节点起始图中。

直接调用者为每个处理器提供可信的 `run_id`。三个 `IsolatedNode` 处理器及注入的 Stop 处理器还接收以纳秒计的当前单调时间；这些值都不是图设置。Rust 处理器依据准确注册的 JSON v1 数据类型验证输入。无效调用返回有界错误且不产生输出。已停止的实例拒绝输入。提供 `read` 方法的处理器可返回最近的类型化输出，且不访问硬件。

三个 `IsolatedNode` 处理器提供 `health_at`；当其最近源时间超过一秒时，它报告 `degraded` 和 `sample_stale`。Stop、记录器和清单处理器提供 `health`，不进行此新鲜度检查。`stop` 对本地非执行器处理器确认静止；紧急锁存状态由注入的 EOS Stop 服务保持。

| 类型 ID | 设置 | 输入 → 输出 | 行为 |
| --- | --- | --- | --- |
| `eos.hardware.mock.camera@v0.2` | 必需 `frame_id` | `sample: sample_request@v0.2` → `frame: image_frame@v0.2` | 输出固定的 2×2 RGB8 夹具，`clock:monotonic`；节点身份标记它为模拟，不声称为物理摄像头。 |
| `eos.perception.physical.features@v0.2` | 必需 `frame_id` | `state: joint_state@v0.2` → `event: physical_event@v0.2` | 任一关节位置绝对值 ≥3.0 rad 时报告 `detected`，否则报告 `clear`。 |
| `eos.safety.device.guard@v0.2` | 必需 `frame_id` | `state: joint_state@v0.2` → `status: device_status@v0.2` | 超过 3.14 rad 时报告 `inhibited`，否则为 `ready`。Dispatcher 仍在写入时检查物理限位。 |
| `eos.safety.device.estop@v0.2` | 无图设置 | `stop: stop_request@v0.2` → `latch: stop_latch@v0.2` | 一次性委托给注入的 EOS Stop 服务；缺少服务时不可用。本地 Stop 不清除锁存。 |
| `eos.evidence.episode.recorder@v0.2` | 无图设置 | `record: evidence_record@v0.2` → `gap: gap_record@v0.2`；Stop → `episode: episode_reference@v0.2` | 将有界元数据写入所有者提供的只追加本地存储。超出字节预算时产生缺口。 |
| `eos.dataset.export.manifest@v0.2` | 无图设置 | `request: manifest_request@v0.2` → `manifest: dataset_manifest_reference@v0.2` | 仅解析所有者授权的 episode ID，并写入含源摘要和策略 ID 的确定性清单。 |

所有设置拒绝未知键。`frame_id` 是 1–128 个 ASCII 字母、数字、下划线、连字符或点。

三个 `IsolatedNode` 处理器拒绝坐标系不符、未来源时间或超过一秒的输入；Stop 处理器检查源时间新鲜度，但不检查坐标系。记录器与清单输入检查运行及负载语义，不依据调用者当前时间检查新鲜度。传感节点还拒绝未递增的源时间；关节输入要求 `sample.clock:monotonic`。关节处理器拒绝关节名称、位置和速度向量长度不一致的输入。这些处理器解释调用者提供的样本；它们不证明样本来自实测硬件。

### 数据负载

各字段与验证收集在下文，模拟相机契约位于硬件 SDK：[模拟相机][doc:sdk.eos.hardware.direct-only-mock-camera]、[物理特征](library_cn.md#direct-only-physical-features)、[设备安全](library_cn.md#direct-only-device-safety)、[证据记录](library_cn.md#direct-only-episode-recorder)及[清单导出](library_cn.md#direct-only-manifest-export)。

<a id="isolated_library_cn--验证"></a>

### 验证

直接调用验收覆盖负载校验、依赖不可用、来源新鲜度、存储失败与 Stop。按 [EOS 开发检查][doc:contributing.verify-the-changed-boundary]复现相关检查；完整命令输出保存在被忽略的 `data/test/`。

<a id="direct-only-physical-features"></a>

## 隔离物理特征

每个新描述符使用 `version:0.2`、`media_type:application/json`、`codec:json_v1` 和 16,384 字节的负载上限；未知字段被拒绝。

`eos.perception.physical.features@v0.2` 要求 `frame_id` 设置及 `joint_state@v0.2` 输入。输入含必填 `sample`；`sample.clock` 必须为 `monotonic`，关节名称、位置和速度向量长度必须相同。输出 `physical_event@v0.2` 必须含 `run_id`、`source_time_ns`、`frame_id`、`source_sequence`、`event:joint_limit_proximity`、`state`（`detected`、`clear` 或 `unknown`）、`provenance:input_joint_state` 和 `rule_version:1`。任一关节绝对位置达到 3.0 rad 即报告 `detected`，否则为 `clear`。处理器不证明输入来自实测硬件。

### 输出 Schema：`physical_event@v0.2`

以下字段均必填；未知字段被拒绝。[注册表 Schema](../../../../eos/core/profile/src/registry.rs) 为准。

| 字段 | 类型及约束 |
| --- | --- |
| `run_id`、`frame_id` | 非空字符串，各不超过 128 字符。 |
| `source_time_ns` | 非负整数，单位 ns。 |
| `source_sequence` | 非负整数。 |
| `event` | 固定为 `joint_limit_proximity`。 |
| `state` | `detected`、`clear` 或 `unknown`。 |
| `provenance` | 固定为 `input_joint_state`。 |
| `rule_version` | 固定字符串 `1`。 |

关节状态达到邻近阈值时，一个有效输出为：

```json
{
  "run_id": "run-001",
  "source_time_ns": 1000000000,
  "frame_id": "arm_base",
  "source_sequence": 7,
  "event": "joint_limit_proximity",
  "state": "detected",
  "provenance": "input_joint_state",
  "rule_version": "1"
}
```

输入 `joint_state@v0.2` 的结构和示例见[共享机械臂类型][doc:types.hardware.jointstatev02]。

<a id="direct-only-device-safety"></a>

## 隔离设备安全

每个新描述符使用 `version:0.2`、`media_type:application/json`、`codec:json_v1` 和 16,384 字节的负载上限；未知字段被拒绝。

`eos.safety.device.guard@v0.2` 要求 `frame_id` 设置和 `joint_state@v0.2` 输入；关节绝对位置超过 3.14 rad 时输出 `inhibited`，否则为 `ready`。`device_status@v0.2` 必须含 `run_id`、`source_time_ns`、`frame_id`、`source_sequence`、`state`（`ready`、`degraded` 或 `inhibited`）及可空 `reason`。`eos.safety.device.estop@v0.2` 的 `stop_request@v0.2` 必须含 `run_id`、`reason` 和 `source_time_ns`；`stop_latch@v0.2` 返回 `run_id`、`latched:true` 和 Stop 服务的有界 `proof_ref`。生产归属方须注入运行绑定 Stop 服务。服务错误不产生证明；本地 Stop 不清除锁存。

### 负载 Schema 与有效示例

[注册表 Schema](../../../../eos/core/profile/src/registry.rs) 要求下列字段全部存在，并拒绝未知字段；数值必须为有限值。

### `device_status@v0.2`

| 字段 | 类型及校验 | 单位 | 用途 | 缺省及兼容规则 |
| --- | --- | --- | --- | --- |
| `run_id, frame_id` | nonempty string ≤128 | — | 运行与观测坐标系 | 必填；无默认值 |
| `source_time_ns` | integer ≥0 | ns | 源采样时间 | 必填；无默认值 |
| `source_sequence` | integer ≥0 | samples | 源序号 | 必填；无默认值 |
| `state` | `ready`, `degraded`, or `inhibited` | — | 设备准入状态 | 必填；无默认值 |
| `reason` | string ≤64 or null | — | 非就绪原因 | 必填；允许显式 null |

`run_id`、`frame_id`：非空字符串，各不超过 128 字符；`source_time_ns`、`source_sequence`：非负整数；`state`：`ready`、`degraded` 或 `inhibited`；`reason`：不超过 64 字符的字符串或 null。

有效 JSON 负载：

```json
{
  "run_id": "run-001",
  "source_time_ns": 1000000000,
  "frame_id": "arm_base",
  "source_sequence": 7,
  "state": "inhibited",
  "reason": "joint_limit"
}
```

### `stop_request@v0.2`

| 字段 | 类型及校验 | 单位 | 用途 | 缺省及兼容规则 |
| --- | --- | --- | --- | --- |
| `run_id, reason` | nonempty string ≤128 | — | 运行围栏及停止原因 | 必填；无默认值 |
| `source_time_ns` | integer ≥0 | ns | 请求源时间 | 必填；无默认值 |

`run_id`、`reason`：非空字符串，各不超过 128 字符；`source_time_ns`：非负整数，单位 ns。

有效 JSON 负载：

```json
{
  "run_id": "run-001",
  "reason": "operator_stop",
  "source_time_ns": 1000000000
}
```

### `stop_latch@v0.2`

| 字段 | 类型及校验 | 单位 | 用途 | 缺省及兼容规则 |
| --- | --- | --- | --- | --- |
| `run_id, proof_ref` | nonempty string ≤128 | — | 运行围栏及停止证明身份 | 必填；无默认值 |
| `latched` | true | — | 已锁定停止的证明 | 必填；无默认值 |

`run_id`、`proof_ref`：非空字符串，各不超过 128 字符；`latched`：固定为 `true`。

有效 JSON 负载：

```json
{
  "run_id": "run-001",
  "latched": true,
  "proof_ref": "stop-proof-001"
}
```

<a id="direct-only-episode-recorder"></a>

## 隔离 Episode 记录器

每个新描述符使用 `version:0.2`、`media_type:application/json`、`codec:json_v1` 和 16,384 字节的负载上限；未知字段被拒绝。

`eos.evidence.episode.recorder@v0.2` 的 `evidence_record@v0.2` 必须含 `run_id`、`record_id`、`source_time_ns`、`kind`（`sample`、`command`、`event`、`intervention`）及 `source_ref`；只携带元数据。重复 ID 或其他运行被拒绝。确认刷盘后，`episode_reference@v0.2` 返回运行、episode ID、记录数量和只追加 JSONL 字节的 SHA-256。`gap_record@v0.2` 报告运行、episode、正数丢失计数及 `byte_budget` 或 `write_failure`。写入失败降低健康状态并返回可见缺口。存储根目录和字节预算由归属方注入，不是图设置。

### 负载 Schema 与有效示例

[注册表 Schema](../../../../eos/core/profile/src/registry.rs) 要求下列字段全部存在，并拒绝未知字段；数值必须为有限值。

### `evidence_record@v0.2`

| 字段 | 类型及校验 | 单位 | 用途 | 缺省及兼容规则 |
| --- | --- | --- | --- | --- |
| `run_id, record_id, source_ref` | nonempty string ≤128 | — | 运行、记录和来源身份 | 必填；无默认值 |
| `source_time_ns` | integer ≥0 | ns | 源时间戳 | 必填；无默认值 |
| `kind` | `sample`, `command`, `event`, or `intervention` | — | 记录类别 | 必填；无默认值 |

`run_id`、`record_id`、`source_ref`：非空字符串，各不超过 128 字符；`source_time_ns`：非负整数，单位 ns；`kind`：`sample`、`command`、`event` 或 `intervention`。

有效 JSON 负载：

```json
{
  "run_id": "run-001",
  "record_id": "record-001",
  "source_time_ns": 1000000000,
  "kind": "sample",
  "source_ref": "sample-001"
}
```

### `episode_reference@v0.2`

| 字段 | 类型及校验 | 单位 | 用途 | 缺省及兼容规则 |
| --- | --- | --- | --- | --- |
| `run_id, episode_id` | nonempty string ≤128 | — | 运行与已刷盘片段身份 | 必填；无默认值 |
| `record_count` | integer ≥0 | records | 已刷盘记录数 | 必填；无默认值 |
| `sha256` | 64 lowercase hex characters | — | 追加式 JSONL 字节摘要 | 必填；无默认值 |

`run_id`、`episode_id`：非空字符串，各不超过 128 字符；`record_count`：非负整数；`sha256`：64 位小写十六进制字符串。

有效 JSON 负载：

```json
{
  "run_id": "run-001",
  "episode_id": "episode-001",
  "record_count": 1,
  "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
}
```

### `gap_record@v0.2`

| 字段 | 类型及校验 | 单位 | 用途 | 缺省及兼容规则 |
| --- | --- | --- | --- | --- |
| `run_id, episode_id` | nonempty string ≤128 | — | 运行与受影响片段身份 | 必填；无默认值 |
| `lost_count` | integer ≥1 | records | 丢失记录数 | 必填；无默认值 |
| `reason` | `byte_budget` or `write_failure` | — | 缺口原因 | 必填；无默认值 |

`run_id`、`episode_id`：非空字符串，各不超过 128 字符；`lost_count`：正整数；`reason`：`byte_budget` 或 `write_failure`。

有效 JSON 负载：

```json
{
  "run_id": "run-001",
  "episode_id": "episode-001",
  "lost_count": 1,
  "reason": "byte_budget"
}
```

<a id="direct-only-manifest-export"></a>

## 隔离清单导出器

每个新描述符使用 `version:0.2`、`media_type:application/json`、`codec:json_v1` 和 16,384 字节的负载上限；未知字段被拒绝。

`eos.dataset.export.manifest@v0.2` 的 `manifest_request@v0.2` 必须含 `run_id`、一个或多个包含 `episode_id`、`record_count`、`sha256` 的引用，以及 `split_policy_id` 和 `label_policy_id`。导出器检查归属方授权集合、记录运行与模式、字节摘要和数量，生成确定性的 `train` 或 `test` 分组。`dataset_manifest_reference@v0.2` 返回运行、清单 ID、episode 数量和 SHA-256。相同输入得到相同的字节和引用。策略 ID 只记录标签来源；不会生成标签或上传数据。

### 负载 Schema 与有效示例

[注册表 Schema](../../../../eos/core/profile/src/registry.rs) 要求下列字段全部存在，并拒绝未知字段；数值必须为有限值。

### `manifest_request@v0.2`

| 字段 | 类型及校验 | 单位 | 用途 | 缺省及兼容规则 |
| --- | --- | --- | --- | --- |
| `run_id` | nonempty string ≤128 | — | 已授权运行身份 | 必填；无默认值 |
| `episodes` | array of 1–128 unique objects | episodes | 已验证片段选择 | 必填；无默认值 |
| `episodes[].episode_id` | nonempty string ≤128 | — | 片段身份 | 每项必填；无默认值 |
| `episodes[].record_count` | integer ≥0 | records | 预期记录数 | 每项必填；无默认值 |
| `episodes[].sha256` | 64 lowercase hex characters | — | 预期片段摘要 | 每项必填；无默认值 |
| `split_policy_id, label_policy_id` | nonempty string ≤64 | — | 划分与标签来源策略 ID | 必填；无默认值 |

`run_id`：非空字符串，不超过 128 字符；`episodes`：1–128 个互不重复的对象，每个对象包含非空 `episode_id`（不超过 128 字符）、非负 `record_count` 和 64 位小写十六进制 `sha256`；`split_policy_id`、`label_policy_id`：非空字符串，各不超过 64 字符。

有效 JSON 负载：

```json
{
  "run_id": "run-001",
  "episodes": [{"episode_id": "episode-001", "record_count": 1, "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}],
  "split_policy_id": "default",
  "label_policy_id": "unlabelled"
}
```

### `dataset_manifest_reference@v0.2`

| 字段 | 类型及校验 | 单位 | 用途 | 缺省及兼容规则 |
| --- | --- | --- | --- | --- |
| `run_id, manifest_id` | nonempty string ≤128 | — | 运行与已写入清单身份 | 必填；无默认值 |
| `episode_count` | integer ≥1 | episodes | 所含片段数 | 必填；无默认值 |
| `sha256` | 64 lowercase hex characters | — | 已写入清单摘要 | 必填；无默认值 |

`run_id`、`manifest_id`：非空字符串，各不超过 128 字符；`episode_count`：正整数；`sha256`：64 位小写十六进制字符串。

有效 JSON 负载：

```json
{
  "run_id": "run-001",
  "manifest_id": "manifest-001",
  "episode_count": 1,
  "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
}
```

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [硬件资源与命令准入][doc:design.eos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/core/eos</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [EOS 硬件适配器](adapters_cn.md)
  - [命令准入与分派](dispatcher_cn.md)
  - [网关传输与请求隔离](gateway_cn.md)
  - [硬件工作进程的就绪与关闭](hardware-runtime_cn.md)
  - [硬件适配器选择与采样](hardware_cn.md)
  - [硬件节点发现与构造](node-host_cn.md)
  - [EOS 节点与技能 SDK](node-sdk_cn.md)
  - [EOS 池资源与导出节点](pool-sdk_cn.md)
  - [观测存储、租约与新鲜度](pools_cn.md)
  - [推理请求与取消](providers_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../../contributing_cn.md#doc-contributing-verify-the-changed-boundary>
[doc:design.eos]: <../eos_cn.md>
[doc:project]: <../../../../README_cn.md>
[doc:sdk.eos.hardware.direct-only-mock-camera]: <adapters_cn.md#doc-sdk-eos-hardware-direct-only-mock-camera>
[doc:types.hardware.jointstatev02]: <../../../api/type/hardware/manipulator_cn.md#doc-types-hardware-jointstatev02>
<!-- doc-links:end -->
