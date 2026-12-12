# EOS 直接调用节点库

[English][doc:sdk.eos.library:en] | [硬件资源与命令准入][doc:design.eos] > EOS 直接调用节点库

应用程序调用方可通过 EOS 直接调用库运行隔离的节点处理器。调用方提供运行上下文，处理器依据直接调用契约验证输入。

<a id="doc-sdk-eos-library-resource-map"></a>

## 共享资源映射

EI 与 SDK 客户端从 `eos.toml` 读取以下生效的映射。路径相对于 EI 前缀。读取器拒绝缺失的根目录和重复的逻辑资源路径。源码 EI 为规范根目录纳入已准备的 EOS 模式。硬件、提供方和 Dispatcher 设置来自已保存的图和已验证的软件包。

```toml
share = ["../contract"]
```

<a id="isolated_library_cn"></a><a id="isolated_library_cn--eos-隔离节点库"></a><a id="doc-sdk-eos-library-isolated-eos-node-library"></a>

## EOS 隔离节点库

EOS 目录包含六个可通过库接口直接调用的内建类型。它们列于 `catalog.direct_only_types`，不列于 `identity.supported_node_types`；普通图设置以 `isolated_node_graph_runtime_unavailable` 拒绝它们。每个输入在注册类型中均为可选，仅声明类型且没有目录路由。直接调用使用夹具测试所调用的 Rust 库 API。运行时所有者尚未提供调用路由。这些类型不出现在当前 9 节点起始图中。

直接调用者为每个处理器提供可信的 `run_id`。三个 `IsolatedNode` 处理器及注入的 Stop 处理器还接收以纳秒计的当前单调时间；这些值都不是图设置。Rust 处理器依据准确注册的 JSON v1 数据类型验证输入。无效调用返回有界错误且不产生输出。已停止的实例拒绝输入。提供 `read` 方法的处理器可返回最近的类型化输出，且不访问硬件。

三个 `IsolatedNode` 处理器提供 `health_at`；当其最近源时间超过一秒时，它报告 `degraded` 和 `sample_stale`。Stop、记录器和清单处理器提供 `health`，不进行此新鲜度检查。`stop` 对本地非执行器处理器确认静止；紧急锁存状态由注入的 EOS Stop 服务保持。

所有设置拒绝未知键。`frame_id` 是 1–128 个 ASCII 字母、数字、下划线、连字符或点。

三个 `IsolatedNode` 处理器拒绝坐标系不符、未来源时间或超过一秒的输入；Stop 处理器检查源时间新鲜度，但不检查坐标系。记录器与清单输入检查运行及负载语义，不依据调用者当前时间检查新鲜度。传感节点还拒绝未递增的源时间；关节输入要求 `sample.clock:monotonic`。关节处理器拒绝关节名称、位置和速度向量长度不一致的输入。这些处理器解释调用者提供的样本；它们不证明样本来自实测硬件。

### 数据负载

直接调用物理特征、安全、记录及导出描述符使用 `version:0.2`、`media_type:application/json`、`codec:json_v1` 和 16,384 字节的负载上限；未知字段被拒绝。

设置与载荷详情见各节点契约：[模拟相机][doc:node.eos-hardware.mock]、[物理特征][doc:node.eos-perception.physical]、[设备安全][doc:node.eos-safety.device]、[证据记录][doc:node.eos-evidence.episode]及[清单导出][doc:node.eos-dataset.export]。

<a id="isolated_library_cn--验证"></a>

### 验证

直接调用验收覆盖负载校验、依赖不可用、来源新鲜度、存储失败与 Stop。按 [EOS 开发检查][doc:contributing.verify-the-changed-boundary]复现相关检查；完整命令输出保存在被忽略的 `data/test/`。

<a id="direct-only-physical-features"></a>

[物理特征][doc:node.eos-perception.physical]

<a id="direct-only-device-safety"></a>

[设备守护与紧急停止][doc:node.eos-safety.device]

<a id="direct-only-episode-recorder"></a>

[Episode 记录器][doc:node.eos-evidence.episode]

<a id="direct-only-manifest-export"></a>

[数据集清单导出器][doc:node.eos-dataset.export]

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../../contributing_cn.md#doc-contributing-verify-the-changed-boundary>
[doc:design.eos]: <../eos_cn.md>
[doc:node.eos-dataset.export]: <../../node/eos/dataset/export_cn.md>
[doc:node.eos-evidence.episode]: <../../node/eos/evidence/episode_cn.md>
[doc:node.eos-hardware.mock]: <../../node/eos/hardware/mock_cn.md>
[doc:node.eos-perception.physical]: <../../node/eos/perception/physical_cn.md>
[doc:node.eos-safety.device]: <../../node/eos/safety/device_cn.md>
[doc:sdk.eos.library:en]: <../../../../docs/specs/core/eos/library.md>
<!-- doc-links:end -->
