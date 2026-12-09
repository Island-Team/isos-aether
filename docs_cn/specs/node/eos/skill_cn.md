<a id="eos-演示技能"></a>

# 根据模拟机械臂激活事件生成关节目标

一次激活为模拟机械臂准备一个目标。演示技能读取六个关节的当前快照，加上固定偏移量，将所得的绝对关节位置提交给 Dispatcher 准入。

## 本节节点

- [演示技能节点][doc:node.eos-skill.demo]

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [硬件、观测与命令分发][doc:nodes.eos]

**深入阅读：**

- [演示技能节点][doc:node.eos-skill.demo]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/node/eos</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [对机器人硬件命令执行准入检查](dispatcher_cn.md)
  - [控制与观测模拟机械臂](hardware_cn.md)
  - [在 EOS 中执行视觉、音频与语言推理](inference_cn.md)
  - [接收命令并导出 EOS 观测](interface_cn.md)
  - [在 EOS 池中写入与读取有类型的样本](pool_cn.md)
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
[doc:node.eos-skill.demo]: <skill/demo_cn.md>
[doc:nodes.eos]: <../eos_cn.md>
[doc:project]: <../../../../README_cn.md>
<!-- doc-links:end -->
