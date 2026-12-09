# 内置描述符目录

<a id="data_types--隔离节点库与场景描述符身份"></a>

## 隔离节点库与场景描述符身份

隔离节点库使用归属核心配置表示 `0.2.1` 和节点类型后缀 `@v0.2`；保存图仍为 `0.2.1`，起始图既有数据含义保持不变。新增的 JSON v1 描述符使用准确 ID；归属接口定义字段及可执行的验证。新增隔离处理器的输入端口是可选声明；归属方直接调用不会创建图边或路由。下列场景描述符没有处理器或端口。

| 归属方 | 既有注册 ID | 新增 ID |
| --- | --- | --- |
| EI | `resource_bundle@v0.2`、`observation_set@v0.2`、`context_snapshot@v0.2`、`selected_mission@v0.2`、`primitive_proposal@v0.2`、`health_update@v0.2` | `language_instruction@v0.2`、`vla_input@v0.2`、`grounded_goal@v0.2`、`motion_proposal@v0.2`、`prediction@v0.2`、`memory_reference@v0.2` |
| EOS | `image_frame@v0.2`、`joint_state@v0.2` 以及下文既有的硬件和机械臂类型 | `sample_request@v0.2`、`physical_event@v0.2`、`device_status@v0.2`、`stop_request@v0.2`、`stop_latch@v0.2`、`evidence_record@v0.2`、`episode_reference@v0.2`、`gap_record@v0.2`、`manifest_request@v0.2`、`dataset_manifest_reference@v0.2` |
| 仅 EOS 场景数据 | — | `depth_frame_ref@v0.2`、`segmentation_mask_ref@v0.2`、`point_cloud_ref@v0.2`、`physical_detection@v0.2`、`imu_sample@v0.2`、`force_torque_sample@v0.2`、`tactile_sample@v0.2`、`contact_event@v0.2`、`audio_chunk_ref@v0.2` |

这些名称表示不同含义，不是别名。EI 拥有认知和提案语义；EI 运动提案绝不是 EOS 命令。EOS 拥有测量、物理状态、证据来源和 Dispatcher 准入。直接处理器的验证、不可用状态和 Stop 行为见 [EI 隔离库][doc:sdk.ei.library.isolated-ei-cognition-nodes]及 [EOS 隔离库][doc:sdk.eos.library.isolated-eos-node-library]。仅描述符类型及其限制见 [EOS 场景数据契约][doc:types.scene.eos-physical-scene-data]。

mock 图使用 JSON v1 [激活][doc:types.button-activation]和[关节位置命令][doc:types.hardware.jointpositioncommandv02]描述符。命令准入见 [EOS 机械臂控制][doc:interfaces.server.eos.eos-demo-arm-activation]。

通用 EOS 硬件声明新增 `image_frame@v0.2`、`base_state@v0.2`、`joint_state@v0.2`、`base_twist_command@v0.2` 和 `joint_position_command@v0.2`。它们使用 JSON v1 描述符和准确的边类型身份。其语义及命令准入边界见 [EOS 通用硬件契约][doc:sdk.eos.hardware.general-eos-hardware-declarations]。

<a id="doc-types-button-activation"></a>

## 激活事件

`button_activation@v0.2` 在图中传递一次激活。接收方通过事件 ID 将投递与结果关联。JSON 对象只接受以下两个字段，均为必填。

| 字段 | 取值 |
| --- | --- |
| `event_id` | 长度为 1–64 个字符的字符串，可用 ASCII 字母、数字、下划线、英文句点或连字符。每次独立激活使用新的 ID。 |
| `kind` | 固定字符串 `"activate"`。 |

```json
{
  "event_id": "click-1",
  "kind": "activate"
}
```

注册的 JSON v1 编码上限为 1,024 字节。详见[载荷模式定义](../../../contract/schemas/node/button_activation.v0.2.schema.json)和[按钮投递及重复事件处理][doc:nodes.isos.ui.input.button-group-interface]。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [数据类型接口][doc:types]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：api/type</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [EI 共享认知数据类型](cognition_cn.md)
  - [数据类型描述符与注册](descriptors_cn.md)
  - [共享硬件载荷](hardware_cn.md)
  - [场景数据类型](scene_cn.md)
- 下级目录：
  - [hardware/](hardware/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../server/eos_cn.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:nodes.isos.ui.input.button-group-interface]: <../../specs/node/isos/ui/button_cn.md#doc-nodes-isos-ui-input-button-group-interface>
[doc:project]: <../../../README_cn.md>
[doc:sdk.ei.library.isolated-ei-cognition-nodes]: <../../specs/core/ei/library_cn.md#doc-sdk-ei-library-isolated-ei-cognition-nodes>
[doc:sdk.eos.hardware.general-eos-hardware-declarations]: <../../specs/core/eos/adapters_cn.md#doc-sdk-eos-hardware-general-eos-hardware-declarations>
[doc:sdk.eos.library.isolated-eos-node-library]: <../../specs/core/eos/library_cn.md#doc-sdk-eos-library-isolated-eos-node-library>
[doc:types]: <../type_cn.md>
[doc:types.button-activation]: <catalog_cn.md#doc-types-button-activation>
[doc:types.hardware.jointpositioncommandv02]: <hardware/manipulator_cn.md#doc-types-hardware-jointpositioncommandv02>
[doc:types.scene.eos-physical-scene-data]: <scene_cn.md#doc-types-scene-eos-physical-scene-data>
<!-- doc-links:end -->
