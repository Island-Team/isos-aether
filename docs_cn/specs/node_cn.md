# 内置节点

内置节点是 IsOS 随附的图组件。先按用途选择节点，再查阅可用性、输入输出、设置和 Stop 行为，最后连线。下列目录分别说明哪些节点由哪个组件托管。

- [工作台控件与监视器][doc:nodes.isos]涵盖操作员触发、文本目标、相机画面和模型结果。
- [认知与任务执行][doc:nodes.ei]涵盖上下文组装、模型推理、任务选择，以及将结果转换为命令提案。
- [硬件、观测与命令分发][doc:nodes.eos]涵盖模拟硬件、资源池、传感数据处理与执行器准入。

要将节点加入图，请先了解[保存的实例如何选择类型和输入][doc:sdk.node.saved-node-instance]。[共享载荷参考][doc:types]定义端口传输的数据。按节点参考确认所支持的路由后，即可[验证并运行图][doc:isos.first-use]。要提供新的实现，请从[软件包与节点开发][doc:sdk]开始。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [运行时实现规格][doc:design]

**深入阅读：**

- [认知与任务执行][doc:nodes.ei]
- [硬件、观测与命令分发][doc:nodes.eos]
- [工作台控件与监视器][doc:nodes.isos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs</summary>

浏览本目录的文档及下级目录。

- [上级目录](../README_cn.md)
- 同级文档：
  - [核心模块](core_cn.md)
- 下级目录：
  - [core/](core/)
  - [node/](node/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design]: <../specs_cn.md>
[doc:isos.first-use]: <../start_cn.md>
[doc:nodes.ei]: <node/ei_cn.md>
[doc:nodes.eos]: <node/eos_cn.md>
[doc:nodes.isos]: <node/isos_cn.md>
[doc:project]: <../../README_cn.md>
[doc:sdk]: <../api/node/authoring_cn.md>
[doc:sdk.node.saved-node-instance]: <../api/node/saved-instances_cn.md#doc-sdk-node-saved-node-instance>
[doc:types]: <../api/type_cn.md>
<!-- doc-links:end -->
