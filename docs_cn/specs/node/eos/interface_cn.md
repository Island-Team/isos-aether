<a id="eos-接口节点"></a>

# 接收命令并导出 EOS 观测

入口节点沿已声明的路由将激活、命令或虚拟相机控制事件引入 EOS。出口节点向选定的消费者交付相机帧和只读快照。例如，监控界面经 `camera_flow` 接收画面，EI 则经 `image_snapshot` 读取推理用图像。

## 本节节点

- [EOS 入口节点][doc:node.eos-interface.ingress]
- [EOS 出口节点][doc:node.eos-interface.egress]

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [硬件、观测与命令分发][doc:nodes.eos]

**深入阅读：**

- [EOS 入口节点][doc:node.eos-interface.ingress]
- [EOS 出口节点][doc:node.eos-interface.egress]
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
[doc:node.eos-interface.egress]: <interface/egress_cn.md>
[doc:node.eos-interface.ingress]: <interface/ingress_cn.md>
[doc:nodes.eos]: <../eos_cn.md>
[doc:project]: <../../../../README_cn.md>
<!-- doc-links:end -->
