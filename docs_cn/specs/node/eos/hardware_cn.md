<a id="eos-内置硬件"></a>

# 控制与观测模拟机械臂

模拟机械臂接收关节绝对位置目标，并独立采样、发布观测。observer 节点可独立读取同一采样器，状态池节点可按需公开已准入的资源。

## 本节节点

- [Mock 硬件节点][doc:node.eos-hardware.mock]
- [硬件状态节点][doc:node.eos-hardware.status]

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [硬件、观测与命令分发][doc:nodes.eos]

**深入阅读：**

- [Mock 硬件节点][doc:node.eos-hardware.mock]
- [硬件状态节点][doc:node.eos-hardware.status]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/node/eos</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [对机器人硬件命令执行准入检查](dispatcher_cn.md)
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
[doc:node.eos-hardware.mock]: <hardware/mock_cn.md>
[doc:node.eos-hardware.status]: <hardware/status_cn.md>
[doc:nodes.eos]: <../eos_cn.md>
[doc:project]: <../../../../README_cn.md>
<!-- doc-links:end -->
