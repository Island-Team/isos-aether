<a id="eos-dispatcher-节点"></a>

# 对机器人硬件命令执行准入检查

Dispatcher 在命令到达绑定硬件之前执行准入检查。用一个 `part` 实例绑定一路硬件输入，或用一个 `control` 实例管理同一机器人上的多个具名部件。

## 本节节点

- [Dispatcher 部件节点][doc:node.eos-dispatcher.parts]

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [硬件、观测与命令分发][doc:nodes.eos]

**深入阅读：**

- [Dispatcher 部件节点][doc:node.eos-dispatcher.parts]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/node/eos</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [控制与观测模拟机械臂](hardware_cn.md)
  - [在 EOS 中执行视觉、音频与语言推理](inference_cn.md)
  - [接收命令并导出 EOS 观测](interface_cn.md)
  - [在 EOS 池中写入与读取有类型的样本](pool_cn.md)
  - [根据模拟机械臂激活事件生成关节目标](skill_cn.md)
- 下级目录：
  - [dispatcher/](dispatcher/)
  - [hardware/](hardware/)
  - [inference/](inference/)
  - [interface/](interface/)
  - [pool/](pool/)
  - [skill/](skill/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:node.eos-dispatcher.parts]: <dispatcher/parts_cn.md>
[doc:nodes.eos]: <../eos_cn.md>
[doc:project]: <../../../../README_cn.md>
<!-- doc-links:end -->
