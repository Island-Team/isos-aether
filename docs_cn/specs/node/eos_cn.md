# 硬件、观测与命令分发

<a id="eos-内置节点"></a>

EOS 托管观测硬件和准入执行器命令的节点。在命令路径上，接口接收输入，可选的技能准备目标，Dispatcher 决定是否将命令交给硬件。

- 在 EOS 接口[接收命令并提供只读的相机或状态输出][doc:nodes.eos.interface]。
- 使用演示技能[准备关节位置目标][doc:nodes.eos.skill]。
- 通过部件和控制节点[检查执行器命令并分发已准入的操作][doc:nodes.eos.dispatcher]。
- 通过内置硬件适配器与状态池[观测模拟机械臂并读取最近状态][doc:nodes.eos.hardware]。
- 通过池节点[写入样本并导出只读资源][doc:nodes.eos.pool]。
- 使用已配置提供方的软件推理节点[处理视觉、音频或语言请求][doc:nodes.eos.inference]。

由软件包提供的相机、底盘、机械臂、夹爪、躯干与云台，请参阅[硬件适配器扩展接口][doc:sdk.eos.hardware]。

## 节点层

- [Dispatcher][doc:nodes.eos.dispatcher]
- [Hardware][doc:nodes.eos.hardware]
- [Inference][doc:nodes.eos.inference]
- [Interface][doc:nodes.eos.interface]
- [Pool][doc:nodes.eos.pool]
- [Skill][doc:nodes.eos.skill]

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [内置节点][doc:nodes]

**深入阅读：**

- [对机器人硬件命令执行准入检查][doc:nodes.eos.dispatcher]
- [控制与观测模拟机械臂][doc:nodes.eos.hardware]
- [在 EOS 中执行视觉、音频与语言推理][doc:nodes.eos.inference]
- [接收命令并导出 EOS 观测][doc:nodes.eos.interface]
- [在 EOS 池中写入与读取有类型的样本][doc:nodes.eos.pool]
- [根据模拟机械臂激活事件生成关节目标][doc:nodes.eos.skill]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/node</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [认知与任务执行](ei_cn.md)
  - [工作台控件与监视器](isos_cn.md)
- 下级目录：
  - [ei/](ei/)
  - [eos/](eos/)
  - [isos/](isos/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:nodes]: <../node_cn.md>
[doc:nodes.eos.dispatcher]: <eos/dispatcher_cn.md>
[doc:nodes.eos.hardware]: <eos/hardware_cn.md>
[doc:nodes.eos.inference]: <eos/inference_cn.md>
[doc:nodes.eos.interface]: <eos/interface_cn.md>
[doc:nodes.eos.pool]: <eos/pool_cn.md>
[doc:nodes.eos.skill]: <eos/skill_cn.md>
[doc:project]: <../../../README_cn.md>
[doc:sdk.eos.hardware]: <../core/eos/adapters_cn.md>
<!-- doc-links:end -->
