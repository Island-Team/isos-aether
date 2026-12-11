# EOS 源码

[English][doc:eos:en] | [EOS 首次使用][doc:eos.first-use] > EOS 源码

EOS 将部署连接到设备与仿真器，为读取方保留类型化观测，并在执行器请求到达硬件前进行准入。EOS Rust crate 统一位于仓库根目录的 `crates/` 下。通过本页的源码地图查找节点声明、SDK 接口、图准入或归属方运行时。

[节点 SDK][doc:sdk.eos]介绍节点编写，[运行时设计][doc:design.eos.sdk]介绍节点宿主，[池契约][doc:sdk.eos.pools]介绍保留观测和资源授权。

| 源码 | 职责 |
| --- | --- |
| `crates/eos-builtin-nodes/<layer>/<group>/<node>.rs` | 节点声明及具体内置行为；同名层／组文件保存复用逻辑。 |
| `crates/eos-node-interface/` | 通用类型化编写、编译、本地运行时、FIFO 路由及原生软件适配器。 |
| `crates/eos-foundation/` | 时钟、诊断、有界 I/O 和日志基础。 |
| `crates/eos-skill/` | 受限技能可执行文件 SDK。 |
| `crates/eos-profile/` | 图／软件包准入及兼容直接调用门面。 |
| `crates/eos-owner/` | 归属方／工作进程编排、provider 传输和池 broker。 |
| `crates/eos-server/` | 网关及服务端传输。 |
| `crates/eos-runtime/` | 已安装可执行文件／库的兼容入口。 |

Cargo 包名、二进制名、公开图 ID 与 ABI 身份保留各自的兼容规则。池仍由 EOS Core 拥有及准入，节点 SDK 队列不能替代它们。生成的源码集合属于 Cargo 构建输出。

现有测试媒体资源保留原始路径，由源码模块显式解析。

<!-- doc-links:start -->
[doc:design.eos.sdk]: <../docs_cn/specs/core/eos/node-host_cn.md>
[doc:eos.first-use]: <../docs_cn/start/eos_cn.md>
[doc:eos:en]: <README.md>
[doc:sdk.eos]: <../docs_cn/specs/core/eos/node-sdk_cn.md>
[doc:sdk.eos.pools]: <../docs_cn/specs/core/eos/pool-sdk_cn.md>
<!-- doc-links:end -->
