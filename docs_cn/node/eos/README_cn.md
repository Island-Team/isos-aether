# EOS 内置节点

EOS 内置节点负责硬件观测、资源与 Dispatcher 准入。执行链为接口 → 技能（可选）→ Dispatcher → 硬件；观测与资源导出不授予执行权限。

| 功能 | 参考 |
| --- | --- |
| 执行器准入 | [dispatcher][doc:nodes.eos.dispatcher] |
| 模拟机械臂与状态 | [hardware][doc:nodes.eos.hardware] |
| 视觉、音频与语言 | [inference][doc:nodes.eos.inference] |
| 输入与只读输出 | [interface][doc:nodes.eos.interface] |
| 资源写入与导出 | [pool][doc:nodes.eos.pool] |
| 演示目标准备 | [skill][doc:nodes.eos.skill] |

包提供的相机、底盘、机械臂、夹爪、躯干与云台不属于内置节点；其扩展契约见 [SDK][doc:sdk.eos].

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [内置节点][doc:nodes]

**深入阅读：**

- [EOS Dispatcher 节点][doc:nodes.eos.dispatcher]
- [EOS 内置硬件][doc:nodes.eos.hardware]
- [EOS 推理节点][doc:nodes.eos.inference]
- [EOS 接口节点][doc:nodes.eos.interface]
- [EOS 资源节点][doc:nodes.eos.pool]
- [EOS 演示技能][doc:nodes.eos.skill]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：node/eos</summary>

浏览本目录的文档及下级目录。

- [上级目录](../README_cn.md)
- 同级文档：
  - [EOS Dispatcher 节点](dispatcher_cn.md)
  - [EOS 内置硬件](hardware_cn.md)
  - [EOS 推理节点](inference_cn.md)
  - [EOS 接口节点](interface_cn.md)
  - [EOS 资源节点](pool_cn.md)
  - [EOS 演示技能](skill_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:nodes]: <../README_cn.md>
[doc:nodes.eos.dispatcher]: <dispatcher_cn.md>
[doc:nodes.eos.hardware]: <hardware_cn.md>
[doc:nodes.eos.inference]: <inference_cn.md>
[doc:nodes.eos.interface]: <interface_cn.md>
[doc:nodes.eos.pool]: <pool_cn.md>
[doc:nodes.eos.skill]: <skill_cn.md>
[doc:project]: <../../../README_cn.md>
[doc:sdk.eos]: <../../api/sdk/eos_cn.md>
<!-- doc-links:end -->
