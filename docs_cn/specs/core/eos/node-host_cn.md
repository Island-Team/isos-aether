<a id="eos-节点-sdk-运行时"></a>

# 硬件节点发现与构造

[硬件资源与命令准入][doc:design.eos] · [节点编写][doc:sdk.eos] · [池][doc:design.eos.pools] · [English][doc:design.eos.sdk:en]

EOS 分离节点行为、通用节点宿主和所有者服务。`eos/node/<layer>/<group>/<node>.rs` 拥有各内置声明和具体算法；层、组复用使用同名文件，复杂节点辅助文件使用节点名前缀。`crates/node-sdk/` 编译类型化设置和载荷、创建通用工厂、验证值并提供显式本地路由。`eos/lib/node/` 保留为 EOS 门面并拥有原生适配器；IsOS 通过 `isos-node-sdk` 使用相同基础。`eos/core/` 保留图准入、所有者/工作进程组合、broker 资源、provider 传输、Dispatcher 和关闭权限。已安装的 Cargo 包、可执行文件及共享库名称保持兼容。

## 发现与构造

节点构建脚本按确定顺序遍历受信任源码层和组，在 Cargo 输出目录生成模块连接、声明/工厂清单、节点自有宿主绑定及专用直接调用/推理集合。叶文件的 `compiled()` 提供可执行 SDK 工厂；专用 `declaration()` 保留现有目录和宿主绑定。收集检查身份、放置与源码路径一致，拒绝重复和类型冲突，不新增运行时目录扫描或未验证包加载。没有入口函数的辅助文件只是编译模块，不注册为图节点。

Core profile 从编译清单注册，不维护另一份内置目录。本地 SDK 数据类型先于节点类型注册，规范描述符保持精确身份和 schema。现有仅直接调用条目保留图拒绝。所有者组合根据节点自有宿主绑定选择专用工作进程。硬件准入仍由 Core 负责，不从发布者载荷类型推断权限。

通用工厂在不构造应用资源的情况下编译。设置默认值、schema 验证和 Rust 解码先于节点构造；组合宿主创建运行时身份及输出句柄。发现和检查不调用 `start`。应用资源由生命周期钩子管理；声明阶段不得执行设备、模型或网络 I/O。

## 执行边界

显式本地路由为每个目标提供一个有界 FIFO，合并多个生产者。发布先验证载荷，再在同一期限内逐个准入目标；消费者获得自有值。Stop 关闭发布、唤醒阻塞准入并清空队列。部分广播可被观察，不具备原子性，也不自动重放。调用者驱动宿主通过可变 API 串行执行回调；框架不启动隐藏定时器或任务线程。

EOS 工作进程 SDK 适配器将同步软件回调接入现有 `NativeGraph` 投递和验证路径，关闭失败回调准入、检查健康并报告未确认清理。启动发布和不支持的池依赖会被拒绝，不声明缺失传输。它不声明 `publication_router_v1`；本地 FIFO 不代表所有原生、媒体和跨所有者载体都具备同样语义。原生包软件通过 v1 ABI 适配器和已验证库选择复用同一编译声明。

现有专用源、推理、适配器和 Dispatcher 宿主保留调度、期限及服务交接。直接调用 camera/features/guard、Stop、记录和 manifest 的具体行为位于对应声明旁，profile 模块保留兼容外观。推理叶文件拥有能力描述及具体请求/结果规则，层辅助文件拥有可复用处理。mock 设备采样和写入仍属于节点；通用追加/重放持久化位于 foundation，所有者准入及日志保留权限。

## 池组合

池 broker 拥有不可变代次、预留、历史、租约/复制授权和取消；节点文件拥有 writer/export 声明及变换。共享 profile/runtime 从这些声明进行准入和记账。通用节点队列不保留硬件观察历史，也不替代池存储。

本地 SDK 节点可声明具名池需求并接收所有者注入的类型化能力。所有者必须通过能力本身执行资源身份、作用域、字节配额、选择支持和撤销；已克隆句柄仍须通过 broker 代次和租约检查。通用 SDK/原生图宿主拒绝不支持的需求。现有池消费者、writer alias、export 和 ABI3 媒体保持 broker 路径、预算、新鲜度和 Stop 证明。存储算法见[池设计][doc:design.eos.pools]，精确字段见[池契约][doc:sdk.eos.pools]。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [硬件资源与命令准入][doc:design.eos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/core/eos</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [EOS 硬件适配器](adapters_cn.md)
  - [命令准入与分派](dispatcher_cn.md)
  - [网关传输与请求隔离](gateway_cn.md)
  - [硬件工作进程的就绪与关闭](hardware-runtime_cn.md)
  - [硬件适配器选择与采样](hardware_cn.md)
  - [EOS 直接调用节点库](library_cn.md)
  - [EOS 节点与技能 SDK](node-sdk_cn.md)
  - [EOS 池资源与导出节点](pool-sdk_cn.md)
  - [观测存储、租约与新鲜度](pools_cn.md)
  - [推理请求与取消](providers_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.eos]: <../eos_cn.md>
[doc:design.eos.pools]: <pools_cn.md>
[doc:design.eos.sdk:en]: <../../../../docs/specs/core/eos/node-host.md>
[doc:project]: <../../../../README_cn.md>
[doc:sdk.eos]: <node-sdk_cn.md>
[doc:sdk.eos.pools]: <pool-sdk_cn.md>
<!-- doc-links:end -->
