# 语言推理节点

<a id="inferencelanguage-分组"></a>

`eos.inference.language.vlm@v0.2` 调用能力 `vision.vlm`。`request` 输入类型为 `inference_vlm_request@v0.2`，`result` 输出类型为 `inference_vlm_result@v0.2`，采用[共享契约][doc:nodes.eos.inference.envelope]。语言分组支持文本及明确提供的图像上下文，不采集相机、不读取资产 URI、不调用技能，也不控制硬件。

规范字段及嵌套 schema：[请求](../../../../../contract/schemas/models/vlm_request.v1.json)和[响应](../../../../../contract/schemas/models/vlm_response.v1.json)。

| 字段 | 类型／单位 | 用途、校验及缺省行为 |
| --- | --- | --- |
| `request.messages` | array／对话 | 必需 1–8 条消息，各有 `system`、`user` 或 `assistant` 角色，以及最多 4096 字符的非空内容。 |
| `request.input` | object／编码 JPEG | 可选规范 `{data_b64,media_type:"image/jpeg"}`。校验实际 JPEG 字节；图像请求须含 user 消息。不提供 input 时仅使用文本。 |
| `request.temperature` | number／— | 可选 [0,2]；缺省时使用提供方默认值。 |
| `request.max_tokens` | integer／tokens | 可选 1–128000；缺省时使用提供方默认值。 |
| `request.reasoning` | boolean／— | 可选的提供方无关推理偏好，不暗含传输行为。 |
| `request.stream` | boolean／— | 可选 false；true 被拒绝。 |
| `result.text` | string／— | 响应 schema 定义的必需生成文本，不执行提供方专用工具动作。 |

提供方端点须直接接收此规范 JSON 请求。Gemma 专用转换、目标姿态分类及 `ReadVlmImage` 辅助接口尚未实现。生产者须明确提供自己的有界图像及来源。无效请求、提供方失败及无效响应均不产生结果；模型响应不能绕过 EI 治理或 EOS Dispatcher 准入。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [在 EOS 中执行视觉、音频与语言推理][doc:nodes.eos.inference]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/node/eos/inference</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [音频推理节点](audio_cn.md)
  - [视觉推理节点](vision_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:nodes.eos.inference]: <../inference_cn.md>
[doc:nodes.eos.inference.envelope]: <../inference_cn.md#doc-nodes-eos-inference-envelope>
[doc:project]: <../../../../../README_cn.md>
<!-- doc-links:end -->
