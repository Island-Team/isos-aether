<a id="isos-节点-sdk-运行时"></a>

# 内置节点发现与外部工作进程托管

[图部署与进程监督][doc:design.isos] · [节点编写][doc:sdk.isos] · [外部工作进程][doc:sdk.isos] · [English][doc:design.isos.sdk:en]

IsOS 将编译后的节点声明、通用生命周期基础设施和所有者服务分离。`crates/isos-node/<layer>/<group>/<node>.rs` 下的内置叶模块拥有设置、端口和节点专属行为。`crates/isos-node-sdk/` 将共享 Rust 节点基础设施适配到 IsOS 声明及外部 UI 工作进程协议。`crates/isos/` 继续负责保存图、已验证软件包、Apply、运行身份、HTTP/WebSocket 传输及直接子进程监督。

## 发现与所有权

内置构建脚本确定性发现可信源码叶文件，生成模块接线与编译清单。新增普通叶节点不需要第二份目录条目或中央构造器修改。发现验证身份与放置位置，不在运行时扫描软件包目录。检查编译声明，不启动工作进程或获取资源。

Button 与 Vision 保持现有注册身份、端口和工作台适配器。Button 通过现有 EI/EOS 路由将已准入的操作意图转换为激活。Vision 消费已准入图像用于呈现。节点拥有的绑定描述受支持操作；SDK 元数据或相同载荷均不授权额外路由。服务端处理器保留修订、路径、活动运行及调用方准入检查。

## 共享基础设施与工作进程托管

`crates/node-sdk/` 拥有可复用的类型声明、schema 编译、注册表验证、有界发布及本地生命周期托管。IsOS 与 EOS SDK 提供所属所有者适配。EI 通过 Python SDK 使用相同编写形状。这种共同形状不意味着传输或调度可互换。

外部 IsOS SDK 宿主绑定选中的私有 Unix 套接字，实现现有带围栏的 health/input/read/stop 交换。设置与载荷先验证再调用应用回调。读取暴露已声明输出值，独立 HTTP 输入仍受管理器现有准入约束。贡献的外部节点不会因本地 SDK 发布而获得通用图投递。工作进程 Stop 回复仅是部分证据：管理器仍须确认子进程退出后才能报告完成。

每个工作进程是所属管理器的直接子进程。运行失败、畸形数据、过期身份和清理失败仍表现为可观察拒绝或未确认生命周期结果。SDK 宿主状态不能替代管理器就绪、持久运行回执或 Stop 证明。生命周期回调必须配合关闭；同步本地 API 不启动隐含计时器或任务执行器。

管理器有界收集各外部 UI 工作进程的标准输出和标准错误，并使用启动回执中的节点及运行身份写入轮换日志。SDK 在标准错误中发送结构化严重性、事件、消息及可选端口。普通标准输出记为信息，普通标准错误记为警告。每个流在一秒采集窗口内最多记录 16 条完整行，并报告超出限额丢弃的行数。工作进程提供的身份字段不能将记录归入其他运行或节点。

所属核心独立复查每个活动工作进程的健康状态并记录变化。每次健康检查的总时限为 500 ms。超时后，下一次成功检查可恢复可用状态。失败或结果不确定的操作直接返回调用者，不重放。退出的工作进程在本次 Run 内保持不可用。即使某个进程的 Stop 未确认，Stop 也继续停止其他工作进程。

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
  - [IsOS 构建与部署准备](init_cn.md)
  - [日志聚合设计](logs_cn.md)
  - [IsOS 节点 SDK 与外部工作进程](node-sdk_cn.md)
  - [软件包管理器设计](packages_cn.md)
  - [模型控制仿真机器人](robot_cn.md)
  - [工作台设计](workbench_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.isos]: <../isos_cn.md>
[doc:design.isos.sdk:en]: <../../../../docs/specs/core/isos/node-host.md>
[doc:project]: <../../../../README_cn.md>
[doc:sdk.isos]: <node-sdk_cn.md>
<!-- doc-links:end -->
