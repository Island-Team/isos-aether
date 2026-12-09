<a id="eos-网关"></a>

# 网关传输与请求隔离

EOS 当前通过私有 Unix 套接字交换归属方请求。有界的回环 HTTP 桥接将已授权的浏览器请求转发给 Dispatcher。下文所述公开 gRPC 网关为目标设计。

[English][doc:design.eos.gateway:en] · [EOS 总览][doc:design.eos]

## 浏览器请求与结果路由

[所有者控制契约][doc:interfaces.server.eos.authorized-browser-result] · [历史变更][doc:versions.retired-dispatcher-docs]

浏览器通过 IsOS 获取已保存和活动的图修订，并通过 loopback HTTP bridge 发送有界 `primitive_typed` 请求。EOS 在 Dispatcher 准备 journal 记录前验证运行范围授权、唯一活动目标、类型化负载、健康和修订。浏览器无法直接访问执行器，也无法读取其他调用方的结果。

<a id="browser-提交与结果"></a><a id="提交与结果"></a>

**提交与结果。** 受管理浏览器请求返回 `InProgress` 前，Dispatcher 先持久写入 `Prepared` 记录。一个有界工作线程经过现有释放门、写入 `Releasing`、调用适配器一次，并保存终态结果。受管理浏览器运动最多占用八个工作槽。相同 ID 且签名一致的请求读取已保存结果；签名变化则拒绝。终态持久写入失败会使该 ID 不可读、抑制运动并保留容量，直到封存或恢复。恢复时 `Prepared` 记录被取消且不会物理重放；`Releasing` 记录被归为不确定。

bridge 对公开长度提示和解析后的请求体施加 16 KiB 上限。私有字节数由 bridge 的紧凑 JSON 序列化生成，EOS 校验精确私有字节数。JavaScript 与 Rust 对数值的等价 JSON 表示因此可互通，同时保持负载上限。<a id="browser-检查浏览器原语结果"></a>

<a id="检查浏览器原语结果"></a>

**检查浏览器原语结果。** IsOS 报告部署运行后，检查保存与活动修订以及 EOS 实时就绪。在 EOS 面板选择一个**活动原语绑定实例**。面板显示注册类型和实例描述、唯一图目标、运动类型与单位，以及所有者报告的目标健康。草稿绑定或相同显示名不能自行授权命令。经回环 bridge 获取 EOS 单调时间，携活动保存字节修订及新的命令 ID 提交类型化 `primitive_typed` 载荷；EOS 返回该 ID 和状态前，本地保持 `sending`。浏览器不能提供私有授权或独立硬件目标。

`InProgress` 确认必须发生在 `Prepared` journal 记录持久化之后，也可能早于适配器释放。它只证明 EOS 已保留命令 ID；EOS 在确认前检查类型化运动限制。若提交回复丢失，保留该 ID 并使用受保护的只读查询；绝不再次发送运动命令。EOS 同时最多接纳八条此类浏览器提交；有效的新 ID 遇到满载时获得持久化的 `Rejected` 结果。结果待定时仍可通过 IsOS 使用 Stop。

bridge 在收到有效私有响应后，把脱敏结果事件写入当前运行。已发布的浏览器命令 ID 仍接受 1–128 字节 UTF-8。符合日志标识语法的命令 ID 原样写入 `correlation_id`，包括旧的 `ui-<UUID>` ID 和 Foundation 事件 ID。不符合该语法或以保留前缀 `h_` 开头的 ID 按[事件契约][doc:interfaces.server.eos.eos-local-jsonl-log-contract]映射成确定性令牌。普通轮转段仍在保留期时，查询 `GET /api/isos/v1/runtime/logs?view=current&source=bridge&correlation_id=<token>`。页面不受筛选的锚点是首条就绪或故障事件，不是命令结果。缺失日志行或收集缺口不改变 EOS Dispatcher 日志结果。

<a id="browser-q01-浏览器命令事件设计"></a><a id="浏览器命令事件"></a>

**浏览器命令事件。** 事件写入器发生非阻塞错误后会停止写入。同一桥接进程不重试丢失的诊断行，也不改变命令响应。缺失的关联日志表示可观测性缺口，不能用来推断命令结果。

桥接器将类型化浏览器控制和经授权的结果查询转发至私有运行时 IPC，验证成功响应的身份和状态，并发出脱敏事件。IsOS 对 `bridge_primitive_result` 使用专用准入规则，校验关联值、消息和状态字段，再将其纳入运行日志。

桥接器保持已发布的 128 字节 UTF-8 浏览器 ID 接受规则。安全 ID 原样用作 事件关联值；其他有效 ID 使用确定性不透明令牌，因此既保留同一运行的后续查询，也不记录任意文本。收到私有响应后，仅当 `ok` 为 true、结果 ID 与请求 ID 相同、状态属于已发布的 Dispatcher 枚举时，才发出结果事件。不能从 HTTP 200 或请求正文推断状态。有界的 1024 项状态缓存抑制重复的 `InProgress` 轮询及终态读取，同时保留提交结果和首次观察到的终态转换。共享的非阻塞事件写入器对客户线程的有界写入进行串行化；写入失败是诊断损失，不改变命令结果，也不能成为重放运动的理由。[归属方事件契约][doc:interfaces.server.eos.eos-local-jsonl-log-contract]定义令牌映射、全部字段和安全响应边界。

边界测试使用私有运行时桩，覆盖立即终态、`InProgress` 后 `Completed`、错误 ID 或状态、缺失授权、同一运行中 128 字节或非 ASCII ID、重复后续查询、持续轮询、缓存逐出、并发调用及事件写入失败。跨所有者集成验证对照原始桥接事件、IsOS 规范化日志行、当前运行日志页面、UI 显示 ID 和 EOS 单条日志结果。日志证明脱敏归属事件的关联和接纳；Dispatcher 日志仍是结果权威。

## 公开 gRPC 目标

**目标。** 此处保留此前的公开网关设计。当前归属方 API 使用前述私有 Unix 套接字与回环 HTTP 路径。

[所有者契约][doc:interfaces.server.eos.grpc-r02-frozen-rust-subset] · [首次使用重放](gateway_cn.md#grpc-first-use) · [机器用例][doc:tests.fixtures.r02-grpc-gateway]

### 组合与发布

在 `aether-runtime` 增加有界 `tonic`/`prost` 服务模块，从现有 protobuf 文件生成 Rust stub。锁定生成器版本并验证 Google API 导入；以 descriptor set 对比既有 wire 身份，防止构建悄然修改字段号。私有 `aether-runtime` 进程仍由 IsOS 选择。CLI 增加默认 16200 的回环 gRPC 端口及可选、受所有者权限保护的 Unix 路径，两者均区别于现有私有 JSON 控制 socket。没有明确部署策略时拒绝通配绑定；重复或不安全 socket 路径在就绪前失败。

本进程只读已 Apply 图；新图代际需要进程重启，因此四个启动发现调用不会跨越进程内图替换。实时健康和能力可用性可改变，但 binding 身份不变。若以后支持热刷新，必须完整发布代际并提供客户端重试边界，不能在多个独立 RPC 间返回混合目录。

### 读取与有界 stream

`CaptureFrames` 一次解析已准入相机设备 ID，校验机器人名称和实时健康，从 EOS 自有两帧缓存读取 1 或 2 个不同的新鲜帧。使用已有 `VisionFrame::encode_jpeg` 或已校验 JPEG preview；检查 SOI/EOI、尺寸、时间戳及不同采集身份。响应 ≤16 MiB，每张 JPEG ≤8 MiB。缓存等待及编码均遵守截止时间和取消；超时不能留下无界任务。缓存不可用返回 `UNAVAILABLE`，响应过大返回 `RESOURCE_EXHAUSTED`。

### 操作与持久身份

将释放协调器实现为 Dispatcher 所有、写方优先的运动许可屏障，与 journal 互斥锁和紧急停止 latch 分离。运动先取得许可，在屏障下检查 inhibit/截止时间，再调用 `begin_release` 持久写入 `Releasing`，直到 adapter 调用及其终态或物理边界隔离完成才释放许可。RobotStop 原子关闭新运动许可后持久设置 inhibit；inhibit 同步完成后等待所有旧许可结束，包括已写入 `Releasing` 但在 adapter 前暂停的运动，随后才扇出。等待或调用 adapter 时不持有 journal 互斥锁。调用返回 `Accepted`、`Ambiguous` 或可能已物理释放后的错误，即使线程结束也留下未解决代次。停止路线必须获得 adapter 证明的静止且无待执行命令，或在物理写入边界隔离该代次，才可宣称终态停止；否则在有界截止时间后成为 `OUTCOME_UNKNOWN`，inhibit 持久保留，不能凭一次已停观测清除。崩溃后从 journal 重建未解决的 `Releasing` 运动，在宣布运动可用或清除任何 RobotStop inhibit 前建立 adapter 代次隔离或等价证明。独立的 `SafetyEstop` 路线仍可抢先执行，不等待该屏障。确定性测试在运动同步写入 `Releasing` 后、调用 adapter 前暂停，启动 RobotStop，确认停止扇出与清除均不能越过该运动，再释放运动并确认有序停止；另一分支使运动结果模糊，核对 inhibit 与 unknown 恢复。

在 Prepared 前校验最多 64 个目标的快照，并按每个部件 256 字节原因的上限预留有界结果空间；实际原因在返回时脱敏并截断。若 Releasing 前序列化超限，返回 `RESOURCE_EXHAUSTED`，adapter 调用数为零且不改变 inhibit。若可能已经调用后写入或结果序列化失败，保留 `OUTCOME_UNKNOWN` 和 inhibit，不重试该 ID，且只保留已持久确认的逐部件结果。并发运动在扇出中、释放前注入溢出与可能释放后注入溢出须分别测试。

通过一个纯投影将 `DispatchResult` 转为 v2 Operation 和规范 `primitive.ack`，包括匹配的 ID、primitive/version、accepted、status、sequence 和有界 result。不可从现有未区分的运动结果编造 `FAILED` 或 `TIMED_OUT`；R02 stop 命令有自己的已确认 `FAILED` 结果，R03 可增加可辨的运动原因。`WatchOperation` 先发当前记录，再最多发一个终态。watch 断开不取消或重试命令；恢复使用相同 ID `GetOperation`。`CancelOperation` 经 Dispatcher 定向取消，不能停止同设备的后续命令。显式 stop 能力和关闭路径负责钳制运动。现有同步 Dispatcher 可立即返回终态，watch 契约仍支持未来 pending adapter。

<a id="grpc-first-use"></a>

### 网关并发与取消

listener 读取有界保留的健康与状态快照；HAL 探测不在 tonic 请求线程执行。快照缺失、失败或过期时，对应设备不可用。新鲜资源和帧响应包含样本年龄元数据。十六个运动许可与受控及紧急 Stop 的保留许可分开，排队运动无法占满 Stop 路线。

待处理的 `WatchOperation` 发送当前状态；调用方截止时间前出现终态时再发送终态。到期时返回 `DEADLINE_EXCEEDED`；客户端用同一个 operation ID 调用 `GetOperation`。Submit 响应丢失、watch 取消或到期都不授权再次物理释放。

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/core/eos</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [EOS 硬件适配器](adapters_cn.md)
  - [命令准入与分派](dispatcher_cn.md)
  - [硬件工作进程的就绪与关闭](hardware-runtime_cn.md)
  - [硬件适配器选择与采样](hardware_cn.md)
  - [EOS 直接调用节点库](library_cn.md)
  - [硬件节点发现与构造](node-host_cn.md)
  - [EOS 节点与技能 SDK](node-sdk_cn.md)
  - [EOS 池资源与导出节点](pool-sdk_cn.md)
  - [观测存储、租约与新鲜度](pools_cn.md)
  - [推理请求与取消](providers_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.eos]: <../eos_cn.md>
[doc:design.eos.gateway:en]: <../../../../docs/specs/core/eos/gateway.md>
[doc:interfaces.server.eos.authorized-browser-result]: <../../../api/server/eos_cn.md#doc-interfaces-server-eos-authorized-browser-result>
[doc:interfaces.server.eos.eos-local-jsonl-log-contract]: <../../../api/server/eos_cn.md#doc-interfaces-server-eos-eos-local-jsonl-log-contract>
[doc:interfaces.server.eos.grpc-r02-frozen-rust-subset]: <../../../api/server/eos_cn.md#doc-interfaces-server-eos-grpc-r02-frozen-rust-subset>
[doc:tests.fixtures.r02-grpc-gateway]: <../../../../tests/fixtures/r02_grpc_gateway/README_cn.md>
[doc:versions.retired-dispatcher-docs]: <../../../changelog_cn.md#doc-versions-retired-dispatcher-docs>
<!-- doc-links:end -->
