# EOS 源码

[English][doc:eos:en]

EOS 与 EI 采用相同的声明／编译器／注册表／宿主分离方式。从[节点 SDK][doc:sdk.eos]、[运行时设计][doc:design.eos.sdk]和[池契约][doc:sdk.eos.pools]开始阅读。

| 源码 | 职责 |
| --- | --- |
| `node/<layer>/<group>/<node>.rs` | 节点声明及具体内置行为；同名层／组文件保存复用逻辑。 |
| `lib/node/` | 通用类型化编写、编译、本地运行时、FIFO 路由及原生软件适配器。 |
| `lib/foundation/` | 时钟、诊断、有界 I/O 和日志基础。 |
| `lib/skill/` | 受限技能可执行文件 SDK。 |
| `core/profile/` | 图／软件包准入及兼容直接调用门面。 |
| `core/system/` | 归属方／工作进程编排、provider 传输和池 broker。 |
| `core/server/` | 网关及服务端传输。 |
| `core/runtime/` 和 `core/hal/` | 已安装可执行文件／库的兼容入口。 |

Cargo 包名、二进制名、公开图 ID 与 ABI 身份保留各自的兼容规则。池仍由 EOS Core 拥有及准入，节点 SDK 队列不能替代它们。生成的源码集合属于 Cargo 构建输出。

现有测试媒体资源保留原始路径，由源码模块显式解析。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [EOS 首次使用][doc:eos.first-use]
<!-- doc-reading:end -->

<!-- doc-links:start -->
[doc:design.eos.sdk]: <../docs_cn/specs/core/eos/node-host_cn.md>
[doc:eos.first-use]: <../docs_cn/start/cli/eos_cn.md>
[doc:eos:en]: <README.md>
[doc:project]: <../README_cn.md>
[doc:sdk.eos]: <../docs_cn/specs/core/eos/node-sdk_cn.md>
[doc:sdk.eos.pools]: <../docs_cn/specs/core/eos/pool-sdk_cn.md>
<!-- doc-links:end -->
