# IsOS 构建与部署准备

初始化阶段为运行准备构建产物、节点目录与所选图的配置。Build 和 Apply 发布不同的产物。Run 读取已应用的部署并启动进程，见[运行生命周期][doc:design.isos.runtime]。

## Build 与目录准备

源码构建生成可执行文件与构建产物。IsOS 与 EOS 的构建脚本从可信声明生成 Rust 模块连接及编译后的内置节点清单。EI 当前在选中的 Python 宿主初始化时，从可信节点包编译其内置目录。外部软件包在自身构建流程中导出声明，管理器安装并验证后才将其纳入所选目录。参见[IsOS 发现][doc:design.isos.sdk]、[EOS 发现][doc:design.eos.sdk]与[EI 发现][doc:design.ei.runtime.sdk]。

Build 生成可复用的产物与注册输入。预构建发行版已自带产品构建产物。部署所选的配置，包括精确软件包版本、图设置与主机路径，在 Apply 时才绑定到生成代次。

## Check 与 Apply

图库是可编辑图的唯一存储。部署绑定选择一个命名条目。Apply 在图锁下检查精确保存字节修订、验证包和注册类型、验证双方归属方路由、生成归属方配置，最后更改绑定。修改保存字节会使生成状态等待 Apply。绑定缺失或格式错误会失败，不会替换为其他图。EI 与 EOS 只读应用图。

**图检查准备：** 每次 Check、Apply 或 Run 请求仅解析并验证一次所选软件包的完整依赖闭包。目录、所属进程验证和渲染在请求内复用这些已验证存储；EOS 投影的目录包含其所选闭包。仍检查配置档选择以及与运行中或已应用部署的冲突，包括单独解析这些部署的软件包闭包。准备过程保留所属进程能力检查和渲染阶段的拒绝。请求完成后丢弃验证结果，因此后续请求会重新检查软件包字节的变化。

## 当前设置服务

GUI、CLI 与 TUI 通过 IsOS 发起 Check 与 Apply。管理器使用各自的私有 EI 和 EOS 设置接口获取精确选中读取器的目录与能力，并请求归属方验证。当前 Run 仍对已应用的输入复查，并在启动时核验归属方。统一设置入口的下一阶段见[架构目标][doc:system.overview.isos]。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [图部署与进程监督][doc:design.isos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/core/isos</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [图准入与部署生命周期](deployment_cn.md)
  - [日志聚合设计](logs_cn.md)
  - [内置节点发现与外部工作进程托管](node-host_cn.md)
  - [IsOS 节点 SDK 与外部工作进程](node-sdk_cn.md)
  - [软件包管理器设计](packages_cn.md)
  - [模型控制仿真机器人](robot_cn.md)
  - [工作台设计](workbench_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.ei.runtime.sdk]: <../ei/node-host_cn.md>
[doc:design.eos.sdk]: <../eos/node-host_cn.md>
[doc:design.isos]: <../isos_cn.md>
[doc:design.isos.runtime]: <deployment_cn.md>
[doc:design.isos.sdk]: <node-host_cn.md>
[doc:project]: <../../../../README_cn.md>
[doc:system.overview.isos]: <../../../architecture_cn.md#doc-system-overview-isos>
<!-- doc-links:end -->
