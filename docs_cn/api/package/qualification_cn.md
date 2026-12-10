# 源码构建与检查发布

从源码构建，经实际归属方运行时验证精确归档，并准备检查发布。

[English][doc:sdk.package.qualification:en] · [软件包概览][doc:sdk.package]

[脚手架入门][doc:sdk.package.scaffolds] · [操作流程][doc:packages.qualification-and-publication] · [重放机制][doc:design.isos.pkg]

<a id="source-build"></a>

1. 准备源码构建入口和精确发行元数据。
2. 保存候选图，提供所声明的配置及各归属方的探测文件。
3. 运行 `pkg check` 并保留资格证据与隔离存储。
4. 使用 `pkg release --checked` 发布同一候选。

<a id="doc-packages-qualification-and-publication"></a>

## 开发与发布软件包

1. **声明并构建。** 用 `pkg new` 创建脚手架，或使用自己的构建工具。脚手架读取 `isos-package.json`。自定义构建可自行组织源码目录，并输出符合相同契约的归档和 `release.json`。记录软件包 ID、精确发行版本、GitHub 仓库、许可证、贡献及兼容范围。构建工具在支持时推导发行 URL，并从暂存文件和归档计算摘要。
2. **本地检查。** 使用干净检出、预期图和所需部署 TOML 运行 `pkg check`。IsOS 构建并验证归档、检查引用文件，再验证选中的归属方与服务。按[当前发布规则][doc:versions.current-version-identities]选择下一个未使用的版本。
3. **发布通过检查的发行版。** 登录后，把检查目录交给 `pkg release --checked`。IsOS 请求官方中心预检，准备 GitHub 发行版，验证下载字节并再次执行资格验证，然后提交同一份已检查清单。中心检查发布权限、清单元数据、仓库与发行 URL 的一致性及精确依赖。开发者提交通过后可直接获批，会员提交须经独立审核。
4. **发现已批准的发行版。** 中心将符合条件的已批准发行版加入在线目录和签名索引。用 `pkg search`、`pkg info` 在线查找，或用 `pkg index update SOURCE` 刷新已配置的签名来源。安装时选择精确引用，下载宿主资产并按清单验证。这与刷新软件包仓库列表类似。发布者提交发行版，列表由中心维护。

```sh
isos pkg check --source /absolute/package-checkout --version CANDIDATE_VERSION \
  --output /absolute/empty-check-directory --graph /absolute/candidate.nodes.json \
  --package-config /absolute/local.toml
isos auth login
isos pkg release --checked /absolute/empty-check-directory
```

候选清单声明软件包配置或运行服务时，传入 `--package-config`。当前模式的清单两者都未声明时，省略该选项。

```mermaid
flowchart TD
    A["使用候选图离线运行 pkg check"] --> B["保留已检查的归档与证据"]
    B --> C["pkg release --checked 重放暂存归档"]
    C --> D{"Center 已有精确记录？"}
    D -->|否| E["官方 Center 发布预检"]
    E -->|就绪| F["准备或验证 GitHub 发行资产"]
    E -->|拒绝或不可用| X["在写入 GitHub 前停止"]
    D -->|是| F
    F --> G["验证下载字节并重放归档"]
    G --> H["需要时发布 GitHub 草稿"]
    H --> I["缺少精确记录时向 Center 提交"]
```

带依赖的候选应在运行 Check 前将精确依赖归档安装到选中的软件包存储。使用签名 Center 时，先将精确的依赖闭包安装到 UUID 存储，并为 Check 添加 `--center SOURCE`，以解析该 Center 的名称及已验证历史名称。为检查发布保留检查目录及其中的 `isolated-store`。依赖凭据绑定的内容见[软件包契约][doc:sdk.package.verified-package-admission]。

目录缺少精确记录时，`pkg release --checked` 会在创建或更新 GitHub 发行版前，向官方 Package Center 确认当前登录的发布者能否提交这份清单。首次使用 UUID 时，请先由 Center 登记人员核验归档并登记发布者与仓库。若 Center 报告依赖不可用，请先在该 Center 发布或恢复精确的依赖版本，再重试。Center 会在实际提交时再次验证。预检被拒绝或接口不可用时，命令会在向 GitHub 写入前停止。本地 `pkg check` 仍可离线验证候选版本。

检查 Python EI worker 软件包时，使用选择了精确 EI 候选引用的 Mock EOS 保存图。提交脚手架生成的探测文件，在 worker 行为变化时更新探测。仅当清单要求配置时传入 `--package-config`。可多次传入 `--graph` 以覆盖所有贡献的 worker 类型。[SDK 软件包契约][doc:sdk.package.qualification]定义探测和归属方证据。检查发布仍要求精确归档、成功的 Apply 和托管重放，以及确认 Stop。

验证 EOS 原生软件包时，使用 Mock EOS 图并选择精确原生节点及包引用。通过该软件节点的 `debug_inputs` 准入探测端口，将探测文件与源码一起提交。C++ 脚手架附带计数器探测，期望第一次输入的计数结果为一。

验证 Rust IsOS 外部 UI 软件包时，在 Mock 图中选择精确包引用。提交脚手架附带的探测文件，并将图中的缩放设置调整到与探测一致。对于服务或动作节点，提供端点用例，并在图的 `debug_endpoints` 中准入所声明的端点。用例字段见 [SDK 软件包契约][doc:sdk.package.qualification]。

对于包含多种软件贡献的软件包，可以传入一个包含所有贡献节点组的图，也可以多次传入 `--graph` 使用不同的图。提交各归属方的探测文件并覆盖全部贡献的类型。[SDK 软件包契约][doc:sdk.package.qualification]定义探测隔离和发布所需证据。

如果软件包还包含托管 EOS 硬件，可在同一次 Check 中传入一个共享图，也可分别传入服务图和 Mock 软件图。部署 TOML 只需传入一次。若要验证共享图中从服务相机到 EOS 软件节点的数据投递，请在归档中提供视觉池路由探测。[SDK 软件包契约][doc:sdk.package.qualification]定义必需的预设覆盖和证据。

编写变更时遵守 [SDK 软件包契约][doc:sdk.package.qualification]与[仓库贡献流程][doc:contributing]。

<a id="authentication"></a>

## 发布认证

`isos auth login` 使用 GitHub OAuth Device Flow，请求 `user:email`，并将临时 GitHub 令牌交换为 Island-port 访问与刷新凭据。GitHub 令牌不持久化；Island-port 凭据保存在 IsOS 配置目录仅所有者可读的 `auth.json`。`isos auth whoami` 读取账户，`isos auth logout` 撤销刷新会话并删除本地凭据。发布资格由 Island-port 决定。目录批准完整的开发者提交后，CLI 会报告已发布。已认证的预检和提交使用官方 HTTPS 来源。客户端拒绝登录、会话刷新、登出和发布过程中的 HTTP 重定向。登录不授予仓库写权限，也不替代本地服务端 Host/Origin 准入。

## 源码构建

存在 `isos-package.json` 时，`pkg install --source`、`pkg add-path`、`pkg check` 和检查发布回放均使用内置 SDK 构建器。[源码入口][doc:sdk.package.scaffolds] 选择构建输入，无需包装脚本。

自定义构建或旧脚手架在根目录提供常规可执行文件 `build.sh`。IsOS 在该目录运行脚本并传入 `--output <absolute-directory>`。选择精确版本时传入 `--version <exact-version>`。Check 始终传入两项。旧包装脚本可用 `ISOS_CLI` 指定 CLI，默认使用调用构建的可执行文件。两种方式均生成 `release.json` 与宿主归档，归档文件名须匹配资产 URL，路径及摘要须匹配归档内容。

开发源码安装接受无 Git 的普通源码目录，构建磁盘当前内容。选择 `source` 时不传 `--version` 构建参数；输出清单仍提供数值构建版本和格式有效的 `source_commit`，开发安装不将其与 HEAD 比较。源码安装经过普通归档验证后才发布本地回执。检查发布仍更严格：`pkg check` 要求干净 Git 检出，构建前后保持相同且干净的 HEAD，且 `source_commit` 匹配。资格检查构建输出放在源码外或正确忽略的目录。开发构建失败保留旧候选。

## 检查与重放

源码和发行 URL 标识软件包仓库及精确的不可变标签。当前发布与配置的兼容范围见[根 README][doc:versions.current-version-identities]。`pkg check` 要求空的绝对输出目录，记录 `build.log`，在隔离存储验证并安装归档，并在所需 ABI、准入和运行回放通过后输出证据。回放图须覆盖声明的运行时服务和归属方贡献。

服务资格重放使用保存格式 `0.2.1`，每个重放图恰有一个 EOS 实例。重放验证所选服务预设的完整设备集合，Apply 规范保存字节，并将就绪、观测、命令及日志请求路由到该实例。就绪、观测及命令回执均须确认管理器运行记录中选定的 EOS 核心会话。每个重放图可选择该 EOS 实例上的多项服务。纳入每项已选服务的全部预设设备，并让依赖方与提供方处于同一图中。重复 `--graph` 以覆盖所有声明服务。旧 schema `0.2.0` 进程重放保留 `0.2.1` 归属方投影，不构成服务资格。

## 软件探测

编写直接软件探测时，使用端口声明的精确数据类型 ID。每种软件包自有描述符须由图选中的已验证软件包提供，包括候选软件包，且不得复用规范 ID。对输入、输出及已声明的端点反馈使用 `json_v1`。输入和预期值须符合对应描述符及字节上限，`invalid_input` 须违反输入描述符。实际归属方必须返回预期值并拒绝无效输入。软件包自有载荷与规范载荷使用同一探测格式。

包含 EI Python 外部 worker 的软件包可使用带 Mock EOS 实例的保存图进行资格检查。在 EI 中选择精确候选引用，并通过各个图覆盖其贡献的每种 worker 类型。软件包归档包含作者提供的 `qualification/ei-worker.json`，它是大小不超过 64 KiB 的普通 JSON 文件，包含 `schema_version: 1` 和最多 64 项的 `cases` 数组。每项声明 `node_type`、`input_port`、`input`、`output_port`、`expected_output` 和 `invalid_input`。Python 脚手架附带默认回显探测。如果图自定义了回显前缀，请相应更新预期输出。

IsOS 验证 Apply 与 Run，通过所选 EI 归属方会话验证输入和输出，要求拒绝无效与过期输入，并确认 Stop。资格证明对每个图绑定已验证探测文件及 EI 归属方构建。检查发布验证该绑定，并分别使用暂存归档和重新下载的归档重放。

原生 EOS 软件包可使用 Mock EOS 图进行资格检查。归档包含 `qualification/eos-software.json`，使用相同的探测字段。在软件节点上选择精确包引用，并在该节点的 `debug_inputs` 中声明探测输入端口。C++ 脚手架为计数器提供默认探测。托管 EOS 重放要求软件调试输入的回复包含预期的类型输出，并通过重新读取进行验证。重放验证无效与过期输入被拒绝，并确认 Stop。EOS 资格证明绑定探测文件，在两次发布重放中重新验证。

使用 `isos.ui.external.v1` 和 `unix-socket-v1` 的 Rust IsOS 外部 UI 节点可通过工作台的输入和读取操作进行资格检查。脚手架提供采用相同用例字段的 `qualification/isos-ui.json`。在 Mock 图中选择精确包引用，并将 `settings.scale` 设为 `2` 以使用脚手架的探测，或修改用例以匹配图设置。探测预期结果必须不同于首次读取输出端口时已有的启动值。IsOS 验证精确运行的子进程和类型化输出，拒绝无效和过期输入，并确认 Stop、子进程退出及 socket 移除。检查发布验证归档的探测文件并重新运行重放。

对于 IsOS UI 的服务和动作端点，提交 `qualification/isos-ui-endpoints.json`，并在对应图节点的 `debug_endpoints` 中列出每个已声明的端点。文件使用 `schema_version: 1`，包含 1 至 64 项 `cases`，大小上限为 64 KiB。每个用例填写 `node_type`、`endpoint`、类型化的 `input`、`expected_output`，以及应被所声明输入类型拒绝的 `invalid_input`。动作还需提供类型化的 `cancel_input`，且该操作必须保持活动以便取消。声明反馈端口的动作需填写非空的类型化 `expected_feedback`。以下是无反馈动作示例。

```json
{
  "schema_version": 1,
  "cases": [{"node_type": "isos.ui.pkg-vendor-scale.scale@v0.2", "endpoint": "scale_later", "input": {"value": 3}, "expected_output": {"value": 6.0}, "invalid_input": {"value": "three"}, "cancel_input": {"value": 4}}]
}
```

重放在同一次已 Apply 的运行中通过 `call` 验证服务，并通过 `action_send`、`action_status` 和 `action_cancel` 验证动作。服务调用时限为 5 秒，每次等待动作状态最多 8 秒。重放要求产生指定的类型化结果，在另一个动作 ID 上确认取消，并验证无效输入、过期请求和 Stop 后的隔离。如果节点同时公开普通的输入与输出操作，还需提供输入／读取探测。检查凭据绑定每份适用探测文件的精确字节。

软件包可以组合上述任意软件贡献。在 `isos-package.json` 中为同一个软件包 UUID 声明 SDK 目标，并为每个归属方提供探测文件。组合脚手架时，为描述符不同的载荷类型分配不同的 ID。可在一个 Mock 图中选择所有节点，也可多次传入 `--graph` 使用不同的图。所有图合起来必须选择精确包引用并覆盖每种贡献的节点类型。候选探测节点与图连边隔离，使每个预期结果均可归因于所选归属方。如果同一个图选择了多个归属方，IsOS 会分别为每个归属方运行该图，并确认每次运行的 Stop。检查发布要求每个已声明归属方的资格凭据。

同时包含受支持的软件贡献、原生 ABI v2 EOS 硬件及运行服务的发行版，可使用一个共享图或多个独立图。在共享图中，服务和软件 worker 必须在同一次运行中就绪。IsOS 执行各归属方的探测，记录共享运行和已验证回执，并对整个部署确认一次 Stop。常规软件探测节点必须与图连边隔离。独立的软件图使用随产品提供的 Mock 硬件。

## EOS 路由数据

路由用例在同一个 EOS 实例中跟踪样本。重放将池游标和原始发布身份关联到同一次运行中的类型化输出。

```mermaid
flowchart LR
    subgraph EOS["同一个 EOS 实例与运行"]
        Producer["观测生产方"] -->|有类型的样本| Pool["状态池或视觉池"]
        Pool -->|更新的样本| Export["类型化池导出"]
        Export -->|进程内事件| Software["原生软件节点"]
    end
    Pool -->|游标和发布身份| Replay["资格验证重放"]
    Software -->|类型化输出| Replay
```

验证路由数据投递时，只给 ABI v1 EOS 原生软件节点连接一个输入，并将资源绑定、调试输入和调试端点授权留空。资格验证图须只有一个 EOS 实例，由该实例承载生产节点、池、导出节点和软件节点。绑定导出节点的 `data` 资源时，使用 `selection: newer` 和 `access: copy`。

**共享图中的相机路由。** ABI v1 EOS 软件节点可以从同一个 EOS 实例的 `eos.pool.vision.export@v0.2` 节点的 `data` 输出接收 `image_frame@v0.2` 事件。使用读取 ABI v2 相机 `frame` 输出的视觉池，该相机由同一精确软件包发行版声明的服务提供支持。将 `max_sample_bytes` 设为不超过 512 KiB。

**Mock 图中的机械臂状态路由。** 使用产品自带的 `eos.hardware.mock.arm_observer@v0.2` 节点的 `observation` 输出作为 `status` 池的来源，池的数据类型为 `arm_monitor_state@v0.2`。将 `max_sample_bytes` 设为不超过 4 KiB。导出节点的 `max_copy_bytes` 还需容纳 JSON 解码时临时分配的内存，Mock 状态夹具设为 256 KiB。将已绑定的 `eos.pool.status.export@v0.2` 节点的 `data` 输出连接到原生软件节点的同类型输入，将其声明为进程内观测事件。[C++ 封装][doc:sdk.native]提供此端口声明。

**共享图中的关节状态路由。** 使用 ABI v2 `eos.hardware.manipulator.device@v0.2` 节点的 `observation` 输出，该设备由同一精确软件包发行版中已选的服务支持。将该输出绑定到 `joint_state@v0.2` 类型的 `status` 池，并将 `max_sample_bytes` 设为不超过 16 KiB。将同一实例的 `eos.pool.status.joint_export@v0.2` 节点的 `data` 连接到原生软件节点的 `joint_state@v0.2` 观测事件输入。硬件重放检验设备的服务预设及 Dispatcher 准入。 将机械臂的 `observation.max_rate_hz` 设为该路由所支持的采样频率。资格检查要求不同的源观测在同一次运行中到达消费者。

在归档中添加 `qualification/eos-pool-route.json`，为每个需要验证的路由软件类型及输入添加一个用例。以下用例验证摘要节点的 `frame` 输入。

```json
{
  "schema_version": 1,
  "cases": [{"node_type": "eos.software.pkg-vendor-camera.digest@v0.2", "input_port": "frame", "output_port": "witness"}]
}
```

见证输出使用软件包自有的 JSON 描述符。相机和 Mock 路由的载荷上限为 4 KiB，服务关节路由的上限为 16,400 字节，包含外层记录。选择不含 `image`、`audio` 或 `video` 的数据类型 ID，使 EOS 调试读取返回完整 JSON 载荷。

- 相机路由从帧复制 `sample`、`width_px`、`height_px` 和 `encoding`，并将 `data_sha256` 设为编码后的 `data` 字符串的精确小写 SHA-256 摘要。
- 两种状态路由均返回仅含一个字段 `observation` 的封闭记录，其值为原样收到的输入类型载荷。关节状态的 `observation` 使用解析后的规范 `joint_state@v0.2` 模式。凭据保留 `sample` 中的时钟、帧 ID、序号和来源时间。

IsOS 在同一次运行中，将归属方保留的两个不同且顺序递增的样本与软件的类型化输出匹配。它同时检查所选池的游标与生产节点的原始发布身份，验证拒绝过期和停止后的请求，并封存探测文件供检查发布重放。全部通过路由用例验证的 EOS 软件贡献只需提供路由探测。

## 硬件与服务

每种贡献的硬件类型必须属于已声明的服务。设备节点及其适配器均须选择精确包引用，图中须包含所选预设的每种类型与设备 ID，并在同一个 EOS 实例中同时选择依赖方与提供方。每个设备必须通过所选归属方返回已准入的观测或完成受支持的 Dispatcher 命令。类型声明安全适配器的设备必须完成受支持的命令。按需重复传入 `--graph` 以覆盖每项贡献的服务和软件类型。传入一份 `--package-config` 文件。IsOS 为每次重放使用相同的保存字节，并根据各图所选的服务校验必需设置。资格凭据记录各图的角色、修订及所选归属方、服务和设备。检查发布根据已验证归档重新计算计划，并重新执行归属方重放。

模式 `0.2.2` 的原生资格探测读取显式实现 ABI；同一库若同时声明 v1 与 v2，则不能以单次探测冒充完整资格证明。

## 依赖证据

带依赖的模式 `0.2.4` 在验证资格前要求每项精确依赖都已通过归档安装并验证。检查会将传递依赖闭包复制到隔离存储，然后验证副本。IsOS 校验带 UUID 的边，并将已验证的闭包写入 `isos.package-qualification@v2` 的 `dependencies` 数组。各项按软件包 ID 排序，并包含 `id`、`version`、可选的已验证 `uuid`、`manifest_sha256`、`asset_sha256` 与 `payload_sha256`。依赖暂存最多 65,536 项，空间上限为 16 GB 与当前可用空间中的较小值。请将检查生成的 `isolated-store` 与其他证据一起保留。检查发布会在本地重放及下载归档后的重放中使用这些记录的副本。对于没有模式 `0.2.4` 依赖的检查，继续使用原有资格凭据 `@v1`。

使用 `pkg check --center SOURCE` 前，应从所选签名源将精确的依赖闭包安装到 UUID 存储。Check 根据已安装归档验证当前签名的名称与发行版绑定，并在隔离存储中保留原始清单、回执及 Center 授权记录。`isos.package-qualification@v3` 依赖凭据绑定源、索引修订和暂存归档及授权记录的精确摘要。检查发布的两次重放均使用这些已封存的副本，因此移除原始存储或索引缓存后仍可解析依赖。候选保留作者声明的依赖 ID。

`pkg release --checked` 使用并复查已记录的候选。命令、认证与恢复见[包操作][doc:packages.qualification-and-publication]。SDK 主入口原生示例验证本地注册，不代表发布或可运行图路线。

<!-- doc-navigation:start -->
<details>
<summary>目录：api/package</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [软件包载荷绑定](bindings_cn.md)
  - [软件包配置与检查器](configuration_cn.md)
  - [软件包贡献](contributions_cn.md)
  - [软件包发行清单](manifest_cn.md)
  - [最小原生发行示例](native-example_cn.md)
  - [软件包脚手架](scaffolds_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing]: <../../contributing_cn.md>
[doc:design.isos.pkg]: <../../specs/core/isos/packages_cn.md>
[doc:packages.qualification-and-publication]: <qualification_cn.md#doc-packages-qualification-and-publication>
[doc:sdk.native]: <../node/native_cn.md>
[doc:sdk.package]: <../../api_cn.md#doc-api-packages>
[doc:sdk.package.qualification]: <qualification_cn.md>
[doc:sdk.package.qualification:en]: <../../../docs/api/package/qualification.md>
[doc:sdk.package.scaffolds]: <scaffolds_cn.md>
[doc:sdk.package.verified-package-admission]: <../server/package-admission_cn.md#doc-sdk-package-verified-package-admission>
[doc:versions.current-version-identities]: <../../../README_cn.md#doc-versions-current-version-identities>
<!-- doc-links:end -->
