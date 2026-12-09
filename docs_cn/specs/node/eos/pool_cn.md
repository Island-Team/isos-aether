<a id="eos-资源节点"></a>

# 在 EOS 池中写入与读取有类型的样本

ingest writer 将已准入的图数据发布到池；vision、status 与 point-cloud export 提供只读的类型化访问。

<a id="eos-资源导出层"></a>

## EOS 资源导出层

池层将已接纳资源中的样本导出为类型化只读输出。它不采集传感器、不变换坐标、不执行推理，也不授予命令权限。源节点拥有域载荷；EOS 核心拥有存储、生命周期和租约。

资源声明、选择、配额和自定义扩展接口见 [SDK][doc:sdk.eos.pools]. 运行机制见 [pool design][doc:design.eos.pools].

## 本节节点

- [池写入节点][doc:node.eos-pool.ingest]
- [只读池导出节点][doc:node.eos-pool.export]

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [硬件、观测与命令分发][doc:nodes.eos]

**深入阅读：**

- [池写入节点][doc:node.eos-pool.ingest]
- [只读池导出节点][doc:node.eos-pool.export]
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
[doc:design.eos.pools]: <../../core/eos/pools_cn.md>
[doc:node.eos-pool.export]: <pool/export_cn.md>
[doc:node.eos-pool.ingest]: <pool/ingest_cn.md>
[doc:nodes.eos]: <../eos_cn.md>
[doc:project]: <../../../../README_cn.md>
[doc:sdk.eos.pools]: <../../core/eos/pool-sdk_cn.md>
<!-- doc-links:end -->
