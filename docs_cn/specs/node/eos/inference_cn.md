<a id="eos-推理节点"></a>

# 在 EOS 中执行视觉与音频推理

[English][doc:nodes.eos.inference:en] | [系统架构][doc:system.overview] > 在 EOS 中执行视觉与音频推理

EOS 推理节点将来源观测或显式请求交给配置的提供方，供图中消费者使用返回的类型化结果。视觉和音频各自形成独立的处理链。

视觉节点可从兼容的相机或池获取帧，也可接收已准入的类型化请求。每个节点分别调用配置的检测或识别能力，并将结果交给匹配的消费者。音频节点按需接收语音识别、语音活动检测或语音合成请求，返回各自类型的结果。需要组合处理时，由图中生产者或处理节点完成请求转换和接线。[视觉][doc:node.eos-inference.vision]、[音频][doc:node.eos-inference.audio]

<a id="eos-推理节点-1"></a>

## 共同节点契约

EOS 推理节点把有类型的请求交给指定提供方，通过校验后发布结果。四个视觉节点处理图像，三个音频节点处理语音识别、语音活动检测与语音合成。更换提供方不会改变能力对应的节点身份。非模型处理、Dispatcher 准入及紧急 Stop 仍由原归属方负责。

<a id="频率与载体"></a>

### 频率与载体

推理由输入驱动，没有周期请求或默认结果频率。请求输入采用声明的 Unix socket 桥，结果输出采用 `in_process`；视觉帧输入使用视觉节点声明的载体。节点仅在输入已准入或选中资源样本时执行。节点超时（默认 1000 ms）限制工作，不代表采样周期。下列共享设置原样适用于七种节点。

<a id="注册与生命周期"></a>

### 注册与生命周期

内置推理定义与工厂同位于 [eos-builtin-nodes](../../../../crates/eos-builtin-nodes/inference/inference.rs)。配置注册表导入这些声明，EOS Setup 和工作进程使用相同类型查找来校验和构造实例。已安装软件包声明仍单独验证。不扫描文件夹，也不由提供方注册节点。这七个类型可在图中运行；已有六个隔离库类型在单独完成验证前仍仅支持直接调用。

保存图 `0.2.2` 的实例路径为 `eos/<instance>/inference/<group>/<name>`；EOS 所有者投影使用本地 `eos/inference/<group>/<name>`。这些是软件节点，没有硬件适配器、运动限制或执行器输入，使用通用工作进程生命周期及运行栅栏。Setup 拒绝无效设置、缺少提供方或能力不匹配。Start 仅创建选定实例；输入在调用所选提供方前校验精确端口及类型。Stop 封闭实例，之后的输入被拒绝。失败调用不伪造结果。

| 设置 | 类型／单位 | 校验与用途 | 默认值 |
| --- | --- | --- | --- |
| `provider_id` | string／— | 1–128 个 ASCII 字母、数字、`_`、`-` 或 `.`；选择明确配置且提供精确能力的提供方。 | 必需。 |
| `timeout_ms` | integer／ms | 1–1000；单次调用的最长时间，受图输入剩余推理预算限制。 | 1000。 |

未知设置被拒绝。URL、bearer token 和厂商请求模板不是图设置。Apply 前配置[提供方][doc:design.eos.providers]。提供方配置变化后须重新 Apply 才能 Run。

<a id="共享请求与结果信封"></a><a id="doc-nodes-eos-inference-envelope"></a>

### 共享请求与结果信封

每个节点都有通过明确声明的 Unix 套接字桥接的可选 `request` 输入，以及本地进程内 `result` 输出。外部 EI／IsOS 生产者须已声明且类型兼容；端点本身不授予输入路线。缺少图输入不会自动生成请求。四个视觉节点还有 `frame` 输入，见[视觉契约][doc:node.eos-inference.vision]。端口载荷 ID 为 `inference_<name>_request@v0.2` 和 `inference_<name>_result@v0.2`，其中 `<name>` 为 `objects`、`humans`、`pose`、`faces`、`asr`、`vad` 或 `tts`。注册 schema 拒绝未知字段。载荷须符合图的注册字节上限；当前 HTTP 提供方还对请求及响应施加更小的 1 MiB 上限。直接所有者输入及其传输信封须符合所有者请求上限。

| 请求字段 | 类型／单位 | 含义、校验及缺省行为 |
| --- | --- | --- |
| `sample` | object／来源时钟 | 必需的 `{source_time_ns,clock,sequence,frame_id}` 来源信息；遵循通用观测 schema，纳秒非负、序列号非负、坐标系非空。节点按同一获准来源及样本时钟／坐标系拒绝非递增序列号；独立请求与相机生产者使用各自的重放栅栏；最多保留 64 个来源域，超限的新域会被拒绝，不淘汰旧重放状态，不把模拟来源时间当作主机单调时钟。 |
| `request_id` | string／— | 必需的有界非空关联 ID，由生产者提供。自动帧调用从样本序列号派生。 |
| `request` | object／能力专用 | 必需的规范提供方请求，传输前按所属能力 schema 及语义规则校验。 |

所有者／工作进程交付信封还必须包含活动 `run_id` 和图 `revision`；缺失或不同的运行／修订在推理前被拒绝。结果载荷保留来源样本身份：

| 结果字段 | 类型／单位 | 含义、校验及缺省行为 |
| --- | --- | --- |
| `sample`、`request_id` | object、string／来源时钟及关联 | 必需，复制获准请求中的值。 |
| `capability` | string／身份 | 必需，选定定义中的精确能力。 |
| `provider_id` | string／身份 | 必需，所选提供方 ID，不含端点或凭据。 |
| `source_node` | string／节点路径 | 必需，产生结果的推理节点在 EOS 所有者投影中的路径。 |
| `run_id`、`revision` | strings／活动运行及 SHA-256 | 必需的执行栅栏，与来源样本时钟独立。 |
| `result` | object／能力专用 | 必需的规范响应，经所属响应 schema 及语义规则校验。 |

TTS 请求载荷示例：

```json
{
  "sample": {
    "source_time_ns": 1000000000,
    "clock": "monotonic",
    "sequence": 1,
    "frame_id": "speech"
  },
  "request_id": "speech-1",
  "request": {
    "text": "The update is complete.",
    "stream": false
  }
}
```

<a id="失败与验证"></a>

### 失败

输入无效、提供方能力不匹配、不支持的流模式、媒体格式错误、提供方响应无效、超时或传输失败均不产生结果。模型失败不能释放执行器命令。输出是类型化软件数据；下游动作仍需要明确的命令生产节点及 Dispatcher 准入。模型健康观测不授予命令权限。

可选的 `frame` 池资源支持最新样本和更新样本选择。Apply 拒绝自动历史窗口绑定，因为这些标量回调每次推理只消费一幅图像。经过准入的池导出节点可将有界历史窗口逐条导出为带类型的帧。

## 本节节点

<a id="doc-node-eos-inference-language"></a>

视觉语言推理由 EI [模型节点][doc:nodes.ei.cognition.model]执行。使用旧 EOS VLM 节点的保存图需要在 Check 和 Apply 前改用 EI 模型节点，并按其契约连接输入和输出。

**验证。** 配置测试确认七种服务类型可用，并拒绝已移除的 EOS 语言类型。所有者回放验证音频输入准入、提供方响应和 Stop。在仓库根目录运行 `cargo test --locked -p eos-profile --test inference` 和 `cargo test --locked -p eos-runtime --test inference_graph`。

<!-- doc-links:start -->
[doc:design.eos.providers]: <../../core/eos/providers_cn.md>
[doc:node.eos-inference.audio]: <inference/audio_cn.md>
[doc:node.eos-inference.vision]: <inference/vision_cn.md>
[doc:nodes.ei.cognition.model]: <../ei/cognition/model_cn.md>
[doc:nodes.eos.inference:en]: <../../../../docs/specs/node/eos/inference.md>
[doc:system.overview]: <../../../architecture_cn.md>
<!-- doc-links:end -->
