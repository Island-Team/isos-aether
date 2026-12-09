# 共享 CPU 桥接基础设施

[SDK 总览][doc:sdk] · [EI 服务][doc:interfaces.server.ei] · [EOS 服务][doc:interfaces.server.eos] · [English][doc:sdk.infra:en]

`isos-foundation` 提供可复用的 Rust 传输机制；`isos_foundation.transport` 实现匹配的 Python CPU 传输。实现归[共享基础][doc:sdk.foundation]所有；`isos-infra` 保留给 ML 基础设施，不承担传输职责。它们不是第四个核心、资源管理器或物理执行权限来源。所属核心的适配层仍负责路由准入、运行身份、配额、监督及领域行为。Python 认知层不会因使用原生基础设施而成为 EOS 的服务。

**私有 HTTP 交换：** `isos-foundation::http` 提供 IsOS 调用 owner 所用的有界 Unix HTTP 客户端。单一单调时钟截止时间覆盖建连、请求写入、响应头和响应体。响应头独立限制为 8192 字节，响应体遵循调用方预算。响应必须包含一个有效的 `Content-Length`；缺失或重复长度、传输编码、响应体截断及超限回复都会使交换失败。响应体完整后立即返回，无需等待对端关闭。套接字饱和在截止时间内失败，失败或结果不确定的交换绝不自动重放。状态码、身份和领域准入检查仍由调用方负责。

## 已实现边界

在 Linux 上，EI 与 EOS 在 `<owner-socket>.bridge` 暴露持久 Unix `SOCK_STREAM` 数据端点。原有 owner socket 保持生命周期与控制端点职责。桥接传输原有 `/v1/input` JSON 请求；载荷结构和允许的图路由仍由 [EI][doc:interfaces.server.ei] 与 [EOS][doc:interfaces.server.eos] 服务契约定义。它不开放新的通用二进制图路由，也不绕过 EOS Dispatcher 准入。

owner 要求 Unix 对端凭据的 UID 与自身相同，并以 `0600` 权限创建 socket。每个监听器最多允许四个活动连接；每个通道最多一个未完成请求。已建立的空闲会话占用有界 socket/线程槽，但不持有生命周期锁，也不预留硬件操作。HELLO 必须在两秒内到达；已建立连接出现可读数据后，每个完整入站帧有两秒截止时间。owner 分发和回复也具有有界等待；这些是资源限制，不是实时保证。Stop 隔离数据通道并关闭会话，生命周期端点独立保留。

## 帧格式

头部整数均使用大端序。固定头部为 24 字节，与 Python `!4sBBHIIQ` 匹配；其后为元数据，只有未设置 SHM 标志时再跟随内联载荷字节。

| 字段 | 宽度 | 含义与边界 |
| --- | --- | --- |
| `magic` | 4 字节 | 固定 ASCII `AIB1` |
| `version` | 无符号 8 位 | 固定 `1` |
| `kind` | 无符号 8 位 | `1` HELLO、`2` DATA、`3` ACK、`4` CLOSE、`5` ERROR |
| `flags` | 无符号 16 位 | 内联固定为 `0`，CPU SHM 固定为 `1`；其他位拒绝 |
| `metadata_length` | 无符号 32 位 | UTF-8 元数据字节数，含边界 `0..65536` |
| `payload_length` | 无符号 32 位 | 逻辑载荷字节数，通用编解码层含边界 `0..67108864` |
| `sequence` | 无符号 64 位 | HELLO 为 `0`；后续请求逐次加一；回复回显请求序号 |

通用帧层将元数据视为 UTF-8 字节；生产 owner 会话要求 JSON 对象。协议不交换 Python pickle、可执行对象反序列化内容或原始进程指针。非法版本、类型、标志、长度、描述符数量及延迟到达的辅助数据会关闭连接。载荷分配或映射前先检查边界。

通用编解码上限不会扩大 owner 预算。当前 owner DATA 输入最多 1 MiB（1,048,576 字节），EI 回复最多 4 MiB（4,194,304 字节），EOS 回复最多 24 MiB（25,165,824 字节）。当前 EI 出站通道即使连接 EOS，也只接受最多 4 MiB 的回复载荷；EOS 出站通道同样接受 EI 的 4 MiB 回复。这些是固定传输预算，与 EOS pool broker 的分配和借用配额分开。超过通道接收预算会拒绝连接，不会部分消费领域回复。

## 会话与 owner 消息

HELLO 使用内联帧、无载荷、序号 `0`，元数据必须恰好包含以下字段：

| 字段 | 类型 | 必须值 |
| --- | --- | --- |
| `schema_version` | JSON 整数 | `2` |
| `core` | JSON 字符串 | 发送 owner：`"ei"` 或 `"eos"` |
| `receiver` | JSON 字符串 | 另一 owner |
| `run_id` | JSON 字符串 | 当前已应用运行身份的精确值 |
| `revision` | JSON 字符串 | 当前已应用图修订的精确值 |
| `contract_digest` | JSON 字符串 | 固定 `contract/manifest.lock.json` 的 SHA-256 |

接收方按根 schema 校验会话，要求固定 manifest 摘要相同，并验证运行仍为当前运行且开放数据通道。会话版本 2 要求 EI/EOS 配套构建；帧头保持版本 1。接受 HELLO 后回复序号 `0` 的 ACK，载荷为空，元数据精确为 `{ "schema_version": 2, "core": "<接收owner>", "run_id": "<运行>", "revision": "<修订>", "memory": ["inline", "cpu_shm"], "contract_digest": "<manifest-sha256>" }`。内存能力是明确的支持集合，不是自动连接任意端口的许可。非法会话通过 ERROR 或关闭连接拒绝；客户端不能从连接建立推断领域请求已被接受。

上文描述无核心会话的版本 2 HELLO 元数据。 受管对等方使用版本 `3` 的 HELLO 模式，并添加 `source_session_id` 和 `target_session_id`。IsOS 在 Run 移交中提供两个标识；接收归属方核对已选对等方会话及自身当前会话。ACK 反向返回相同的会话对，因为接收归属方在回复中成为发送端。以版本 3 准入的连接在关闭前绑定这两个会话。无核心会话的对等方仍可使用版本 2。已选版本 3 的对等方缺少桥接端点时请求失败；HTTP 输入回退仅适用于无核心会话的对等方。

DATA 从序号 `1` 开始。元数据精确为 `{ "run_id": "<运行>", "revision": "<修订>" }`。载荷是接收方原有 `/v1/input` 边界接受的完整 UTF-8 JSON 请求，其中运行、修订与接收核心必须匹配。owner 执行该边界原有的图边、端口、载荷及运行检查。既有节点设置与语义契约不变。

完成的领域交换返回相同序号的 ACK，元数据为 `{ "status": <整数状态> }`，载荷为原有 JSON 回复。因此 ACK 可以携带非成功领域状态：ACK 确认本次交换已经处理，不代表节点行为成功、执行器释放、物理完成或任务成功。owner 在发送 ACK 前释放所接收的 SHM 映射。当前 owner 回复使用内联帧。

CLOSE 使用下一个序号；正常关闭收到载荷为空、元数据为 `{}` 的 ACK，随后断开。Stop 或故障仍可直接关闭连接。序号不符、会话或运行过期、帧非法或交换结果不确定时关闭通道；传输层不重试、不重放执行器操作。新通道必须重新 HELLO。无核心会话的客户端可在建立会话前发现 `.bridge` 路径不存在时回退到 owner 的 `/v1/input` 端点。握手失败或 DATA 结果不确定时，绝不自动降级或重放。

## 不可变 CPU SHM

当前 owner 发送方对序列化后至少 64 KiB（65,536 字节）的 DATA 载荷选择 SHM；较小请求内联。此阈值是传输实现默认值，不是节点速率或 pool 配置。通用 API 允许调用方明确选择内联或 SHM。

SHM 帧恰好在头部第一个字节附带一个 `SCM_RIGHTS` 描述符。socket 上元数据后不再跟随载荷字节。描述符必须指向非空普通 memfd，大小精确等于 `payload_length`，且具备 `F_SEAL_WRITE | F_SEAL_GROW | F_SEAL_SHRINK | F_SEAL_SEAL` 封印。接收方先验证不可变封印，再验证大小，以只读方式映射并关闭收到的描述符。延迟到达、额外或缺失的描述符、辅助数据截断、无封印缓冲区及大小不符均拒绝。失败时关闭所有收到的描述符。

发送方将字节复制到新分配的空间，封印后发布。接收方拥有自己的映射；发送方关闭描述符或生产进程退出，不会使该映射失效。Python 借用方必须在 `Frame.close()` 前释放所有导出的 memoryview；仍有视图存活时保留可见的 `BufferError`。Rust 借用切片不能超出其载荷所有者生命周期。当前没有可变槽复用、对借用存储的超时回收，也不会隐式确认尚未归还的借用。

这是不可变共享传输，不是 owner 执行的端到端零拷贝。当前 owner 适配层复制或读取映射字节、解码 JSON，再调用既有 owner 代码。大型 JSON 信封可以避免 socket 载荷传输，但不会因此成为原始张量或图像接口。评估生产流时，基准必须包含分配、封印、转换和解析成本。

## CPU 范围与后续工作

当前仅实现内联 CPU 字节和不可变 CPU SHM。GPU/CUDA 分配、设备句柄、异步 ready/done 事件、可复用原生环及通用二进制张量/图像图传递都属于后续资格验证工作，不在 HELLO 能力中公布。新增内存后端必须明确同步、分配生命周期、设备身份及故障恢复契约；CPU ACK 不能替代 GPU 完成证明。

使用通用基础设施比较载体与数据布局，同时保留 owner 准入和物理权限。运行算法和基准证据属于对应核心指南；本页定义桥接帧与会话契约。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [编写节点与软件包扩展][doc:sdk]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：api/node</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [编写节点与软件包扩展](authoring_cn.md)
  - [节点端口连接](data-and-connections_cn.md)
  - [节点声明](declaration_cn.md)
  - [IsOS 共享基础](foundation_cn.md)
  - [原生插件 C ABI](native_cn.md)
  - [Protobuf 包数据类型](protobuf_cn.md)
  - [节点注册表与检查](registry-and-inspection_cn.md)
  - [保存的节点实例](saved-instances_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:interfaces.server.ei]: <../server/ei_cn.md>
[doc:interfaces.server.eos]: <../server/eos_cn.md>
[doc:project]: <../../../README_cn.md>
[doc:sdk]: <authoring_cn.md>
[doc:sdk.foundation]: <foundation_cn.md>
[doc:sdk.infra:en]: <../../../docs/api/node/infra.md>
<!-- doc-links:end -->
