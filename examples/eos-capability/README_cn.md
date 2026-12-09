# 构建类型化硬件能力

[Protobuf 包数据类型][doc:sdk.node.protobuf] · [English][doc:examples.eos-capability:en]

这个仅执行 Build 的示例在 [posture.proto](proto/posture.proto) 中声明 `robot.posture.set`，参数支持 `stand` 与 `prone`。它不包含实机驱动、部署端点或凭证。按[生成器流程][doc:sdk.node.protobuf]在 `data/build/posture-contracts` 下生成描述符，不在 Git 中维护生成 JSON。

适配器包将生成的描述符数组放入 sidecar，并实现准确类型化的命令输入。按 [EOS 命令注册][doc:sdk.eos.hardware.protobuf-commands]选择命令载体、安全适配器、Dispatcher part 和快照绑定。实测姿态输出必须通过完成检查声明的资源别名提供相同姿态字符串。新增枚举值需要新的数据类型身份；直接修改已注册 Schema 会拒绝。

仓库测试编译该源码，经 EOS profile 准入注册结果，从所选命令端口生成模型视图，再以模拟观测通过 EI Context／Bridge 执行两种姿态。适配器拥有的检查会覆盖故意错误的模型检查。这些是模拟集成验证，不是实机资格证明。可复现验证命令归[贡献指南][doc:contributing.verify-the-changed-boundary]所有。

[gait.proto](proto/gait.proto)通过同一生成器与运行接口新增独立的 `robot.gait.set` 示例，使用示意的 walk／trot 选项，不表示某个实际机器人支持这些选项。真实 EOS owner／worker 集成测试构建临时 native v2 适配器，经 Dispatcher 执行两种姿态，拒绝冲突 ID 和错误参数，检查生成快照并要求 base Stop 证明。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [Protobuf 包数据类型][doc:sdk.node.protobuf]
<!-- doc-reading:end -->

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../docs_cn/contributing_cn.md#doc-contributing-verify-the-changed-boundary>
[doc:examples.eos-capability:en]: <README.md>
[doc:project]: <../../README_cn.md>
[doc:sdk.eos.hardware.protobuf-commands]: <../../docs_cn/specs/core/eos/adapters_cn.md#doc-sdk-eos-hardware-protobuf-commands>
[doc:sdk.node.protobuf]: <../../docs_cn/api/node/protobuf_cn.md>
<!-- doc-links:end -->
