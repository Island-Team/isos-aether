# 原生插件 C ABI

`isos_node_v1`、`isos_node_v2` 与 `isos_node_v3` 是共享库中 C ABI 入口表的字面导出符号。`isos_` 前缀标识共享 ABI，不表示 IsOS 核心提供原生插件宿主。宿主支持范围见 [SDK 实现表][doc:sdk.choose-an-implementation]。C 回调、注册图类型 ID 与载荷 ID 属于不同[命名空间][doc:sdk.node.namespaces]。

[SDK 总览][doc:sdk] · [节点声明][doc:sdk.node.custom-node-registry-v023] · [EOS 贡献][doc:sdk.eos] · [English][doc:sdk.native:en]

Linux 原生插件通过已验证软件包内的相对 `.so` 路径导出不可变 C 函数表。归属核心在调用前检查精确发行版本、库路径和 SHA-256、导出符号、ABI 身份、表大小与必需回调。插件接收准入的实例配置，不能任意访问 IsOS、EI、EOS 内存与服务。[v1 头文件](../../../contract/node/isos_node_v1.h)和 [v2 头文件](../../../contract/node/isos_node.h)定义 v1/v2 二进制布局。[v3 头文件](../../../contract/node/isos_node_v3.h)定义观测／软件媒体布局。

<a id="doc-sdk-native-choose-the-abi"></a>

## 选择 ABI

| 边界 | `isos_node_v1` | `isos_node_v2` |
| --- | --- | --- |
| 导出 | `const isos_node_api_v1 *isos_node_v1(void)` | `const isos_node_api_v2 *isos_node_v2(void)` |
| 表前缀 | `abi_version: 1`、`struct_size` | `abi_version: 2`、`struct_size` |
| 句柄 | 不透明 `isos_node_handle *` | 不透明 `isos_node_v2_handle *` |
| 创建 | 有界 JSON 配置、宿主表、输出句柄 | 含运行、修订、实例与私有服务端点的有界 JSON、宿主表、输出句柄 |
| 处理 | `input(handle, bytes, length)` | `observe(handle, bytes, length)` 和 `command(handle, bytes, length)` |
| 停止 | `stop(handle)` | `stop(handle, bytes, length)` 及绑定运行的宿主证明 |
| 宿主回调 | `emit`、`log` | `emit`、`log`、`stop_proof` |
| 当前用途 | EI 原生阶段和 EOS 软件节点 | EOS 服务绑定观测/执行器适配器 |

v2 是不同接口，并非 v1 的通用替代。它区分观测和经 Dispatcher 准入的命令，没有通用软件输入回调。选中核心支持 `input` 路径的软件节点继续使用 v1。仅修改 ABI 声明而不实现新函数表和核心协议是无效的。

<a id="binary-media-abi-v3"></a><a id="doc-sdk-native-binary-media-abi-v3"></a>

## 二进制媒体 ABI v3

EOS 相机和软件贡献可选择 `implementation.abi: "isos_node_v3"`。v1/v2 保持兼容。v3 仅接纳精确的 `image_frame@v0.2` 端口，拒绝执行器种类、命令端口、其他核心和安全适配器声明，不提供 Dispatcher 或命令权限。Apply 拒绝 v3 实例的运动设置和普通输入图边。v3 消费者通过获准的池资源接收图像；类型可声明兼容的图像输入供资源解析使用。v3 来源仍可通过宿主写入器的图输入向其发布。

导出 `const isos_node_api_v3 *isos_node_v3(void)` 返回不可变函数表，含 `abi_version: 3` 和精确的 `struct_size`。必须提供 `create`、`start`、`observe`、`input`、`health`、`stop` 和 `destroy`。`observe` 接收有界 JSON 采集请求；`input` 接收小型 JSON 图信封及单独的不可变原始图像字节段。不使用的处理回调返回失败状态。`create`、健康及零值成功约定与 v1 相同。`stop(handle)` 返回零前必须停止所有回调；v3 没有执行器停止证明。

宿主对每个 v3 实例串行调用生命周期与处理函数。宿主回调必须由进入插件的调用线程同步执行，插件自行创建的线程不得调用宿主回调。

宿主表提供 `emit_media` 和脱敏 `log`。`emit_media(context, metadata, metadata_length, data, data_length)` 传递 UTF-8 JSON `{port,payload:{sample,width_px,height_px,encoding}}` 以及原始 `rgb8` 或 `jpeg` 字节。元数据最多 65536 字节，不含 `payload.data`；拒绝未知字段。来源样本、尺寸、编码和原始长度保持[图像契约][doc:types.hardware.imageframev02]：RGB 长度必须等于宽 × 高 × 3；JPEG 标记及尺寸必须一致。完整宿主数据包须落在获准的有限输出上限内。宿主返回零前复制两个字节段；拒绝返回负值。插件不可保留、修改输入字节段，也不可在 Stop/销毁后调用宿主回调。

`input` 元数据是宿主图信封（运行/修订、来源/目标路由标识、`port` 及去掉 `data` 的 `payload`）；第二段是原始图像。此同步借用视图由宿主拥有，仅在回调返回前有效。未单独认证的原生插件仍通过获准的拥有副本读取资源；选择 v3 不授予长期池租约或指针保留权限。内部不可变存储可供来源、写入器与导出共享。JSON 消费者仅在兼容边界生成 base64。私有数据包不是公开网络协议；v3 不新增 Vision WebSocket 格式或 GPU 句柄支持。

## 调用、归属和错误

归属核心按 `create` → `start` → 处理/`health` → `stop` → `destroy` 调用。`create` 通过输出参数返回不透明句柄；插件拥有其分配，并在 `destroy` 释放。API 表在 `dlclose` 前始终有效。配置、输入和回调字节段仅在本次调用期间借用；如需保留，先复制。宿主在 `emit` 返回前复制输出。不可保留借用载荷指针，也不可在销毁后调用宿主回调。

生命周期和处理调用返回有界整数状态，适用处零表示成功。`health` 以 `1` 表示就绪、`0` 表示降级、负值表示失败。创建/启动失败是核心可见失败，不是成功的空节点。Stop 必须停止工作和回调；仅销毁不能证明执行器已停止。宿主验证、运行边界、输出模式和字节限制同样适用于回调数据。

v1 `emit` 携带宿主有界 JSON 信封，`log` 携带有界脱敏 UTF-8。v2 `emit` 携带声明输出上限内的 JSON `{port,payload}`；`command` 接收 Dispatcher 准入信封。v2 `stop_proof` 复制最多 16 KiB 的 JSON 证明。[适配器协议][doc:sdk.eos]定义创建、观测、命令和证明的字段及服务代检查。

v1 Stop 返回零确认静止状态和适用的核心 Stop 证明。v2 Stop 返回零还要求通过 `host.stop_proof` 发出匹配运行的证明。非零返回或缺失/无效证明都不能确认执行器可安全卸载。核心仍负责失败就绪、未知 Stop、工作进程清理和状态报告。

SDK 通过原生日志回调传递的级别为 `1` Debug、`2` Info、`3` Warn 和 `4` Error。Rust v1 适配器只在所属进程的同步调用内转发诊断记录。

日志可含标识和紧凑状态，不得含秘密、原始图像/命令或任意载荷。宿主回调不提供任意核心查询、通用网络客户端或执行器旁路。原生插件在核心进程中执行，C ABI 本身不提供内存隔离。需要进程隔离时应使用受支持的外部工作进程。

## 构建和验证

使用匹配导出符号的公开头文件，为核心架构构建 Linux 共享库。[EI 示例](../../../ei/native/demo_stage.c)展示 v1 生命周期。在 `node_contributions.libraries` 中只声明一次 `.so` 并填写真实 SHA-256；`implementation.library` 引用相同安全相对路径，同时声明 `implementation.kind: "native_plugin"` 与准确 `abi`。

[SDK 示例][doc:sdk.package.minimal-native-release-example]将这些要素串联起来。在核心边界测试创建、处理、无效/超大输入、健康失败与 Stop。复制 `.so`、成功解析符号或通过直接调用测试均不能证明图路由支持。[软件包准入][doc:sdk.package.verified-package-admission]与[注册准入][doc:sdk.node.custom-node-registry-v023]独立适用。

ABI3 二进制来源（包括经写入器或导出转发的来源）的图像导出资源仅支持 `latest`/`newer`。Apply 显式拒绝该来源链的 `history` 自动导出；旧 JSON 来源已认证的历史导出保持支持。ABI3 来源的普通输出图边仅可连接宿主池写入器。

### C++ 软件节点封装

[C++ 封装](../../../eos/lib/node/include/isos_node_v1.hpp)使用 EOS 已有的 v1 软件回调。对支持嵌套记录和同类型数组的封闭 JSON 记录，使用[生成的软件包绑定][doc:sdk.package.generated-payload-bindings]。其他记录的载荷描述符与 JSON 编码器放在节点旁。用同一套 `Input<T>` 与 `Output<T>` 句柄绑定节点声明与回调。空载荷模式引用 EOS 中已注册的描述符。节点自有载荷声明精确的对象模式与字节上限。节点接收借用的 JSON 输入信封。使用生成的绑定时，在已声明的输入句柄上调用 `sample.decode(envelope)` 以获得拥有数据的值。结果为空表示端口不匹配或载荷无效。自定义回调仍可读取借用的 JSON 信封中的路由元数据。封装通过 `Host::emit` 编码类型化输出，EOS 宿主按已注册的约束与上限检查发出的图数据，再进行路由。

实现节点构造函数与 `input` 回调。例如，输入与输出使用同一生成载荷类型时，可以转发解码后的值。

```cpp
std::int32_t input(std::string_view envelope) {
  const auto value = sample.decode(envelope);
  return value ? host_.emit(measured, *value) : -1;
}
```

继承 `SoftwareNode` 可使用同步启动、健康检查和 Stop 的默认实现，也可显式提供这些回调。封装将 C++ 异常映射为原生回调失败。每个目标调用一次 `ISOS_EOS_NATIVE_NODE`。[软件包脚手架][doc:sdk.package.scaffolds]从同一份源码构建声明和 C ABI 库。默认使用事件投递。将类型化 `Input<T>` 或 `Output<T>` 的第三个字段设为 `DataClass::Image`，即可用精确的已注册数据类型声明图像事件端口。使用 `DataClass::Observation` 声明进程内观测事件端口，例如使用已注册 `arm_monitor_state@v0.2` 数据类型的输入端口。EOS 负责保存图的路由准入和投递载荷的校验。专用硬件和 Dispatcher 准入使用各自的归属接口。

运行 `cargo test --locked -p isos --test package_cpp_authoring_cli` 验证脚手架与离线安装。若要验证已安装归档的类型化投递，将 `ISOS_TEST_EOS_BIN_DIR` 设为兼容的 `aether-profile` 和 `aether-runtime` 二进制文件所在目录。运行 `cargo test --locked -p isos --test package_cpp_authoring_cli -- --ignored installed_cpp_archive_enters_eos_catalog_and_processes_events`。真实 EOS 宿主测试验证两个同步原生节点、必填及可选的可空字段、旧修订拒绝和确认 Stop。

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
  - [共享 CPU 桥接基础设施](infra_cn.md)
  - [Protobuf 包数据类型](protobuf_cn.md)
  - [节点注册表与检查](registry-and-inspection_cn.md)
  - [保存的节点实例](saved-instances_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:project]: <../../../README_cn.md>
[doc:sdk]: <authoring_cn.md>
[doc:sdk.choose-an-implementation]: <authoring_cn.md#doc-sdk-choose-an-implementation>
[doc:sdk.eos]: <../../specs/core/eos/node-sdk_cn.md>
[doc:sdk.native:en]: <../../../docs/api/node/native.md>
[doc:sdk.node.custom-node-registry-v023]: <registry-and-inspection_cn.md#doc-sdk-node-custom-node-registry-v023>
[doc:sdk.node.namespaces]: <declaration_cn.md#doc-sdk-node-namespaces>
[doc:sdk.package.generated-payload-bindings]: <../package/bindings_cn.md#doc-sdk-package-generated-payload-bindings>
[doc:sdk.package.minimal-native-release-example]: <../package/native-example_cn.md#doc-sdk-package-minimal-native-release-example>
[doc:sdk.package.scaffolds]: <../package/scaffolds_cn.md>
[doc:sdk.package.verified-package-admission]: <../server/package-admission_cn.md#doc-sdk-package-verified-package-admission>
[doc:types.hardware.imageframev02]: <../type/hardware/camera_cn.md#doc-types-hardware-imageframev02>
<!-- doc-links:end -->
