<a id="isos-运行时设计"></a>

# 图准入与部署生命周期

[图部署与进程监督][doc:design.isos] · [目标架构][doc:system.overview.isos] · [服务契约][doc:interfaces.server.isos]

## 准入与状态归属

**EOS 部署拓扑。** IsOS 当前每个部署只允许一个 EOS 实例。未来 EOS 实例之间的布局和布线属于节点图分层之上的独立部署拓扑。每个 EOS 保留自己的节点与端口图。多 EOS 规划预留，调用时返回 `multi_eos_not_implemented`。

应用层解析本地请求，领域层决定图和软件包准入，运行时层串行化变更并拥有活动进程。传输处理器只映射一次有类型错误。共享接口值是交换记录，不是另一份权威状态。

manager 的独立套接字读取线程限制未完成连接，并将完整请求排队交给串行分派。前一个领域操作执行时仍继续接收；排队等待不消耗接收截止时间。关闭时会在返回前释放读取线程与排队连接。[manager 传输契约][doc:interfaces.server.isos.manager-ipc-v1] 定义容量与截止时间数值。

运行时使用已应用的图修订和为选中归属方生成的配置。输入与 Apply 发布流程见[构建与部署准备][doc:design.isos.init]。

Run 重新检查保存图、可用归属方身份、源码安装包、生成输入和所选归属方能力。在写入运行回执或启动软件包服务前再次检查归属方。监管器创建运行身份并绑定应用修订。复查可发现 Apply 后的变化，但会产生文件系统及目录检查开销；Run 使用已验证的安装包文件，不重新构建源码包。IsOS 尚未将全部准入决定编译为[目标架构][doc:system.overview.isos]中的单一可移植计划。

<a id="doc-design-isos-runtime-deployment-id"></a>

管理器新签发的部署标识通过现有 `run_id` 字段传递，格式为 `rYYYYMMDDTHHMMSSmmmZ-id1_<32 位小写十六进制字符>`。UTC 时间戳记录分配时间，便于调试。随机后缀区分同一毫秒内或时钟调整后的多次分配。所有者准入仍检查活动运行及其绑定的图修订。

**核心会话。** IsOS 在 Run 前为自身及每个选定归属方分配一个采用共享格式的 `id1_…` 标识。持久化的 `core_sessions` 映射以配置的归属方实例为键，例如 `isos`、`ei` 或 `eos-primary`。管理器重新接入时沿用该映射。新运行分配新会话。会话标识一次运行时激活，机器人和已保存节点的标识仍各有独立作用域。

**升级。** 切换到要求数据交换核对核心会话的构建之前，先 Stop 当前部署。仅支持生命周期会话的旧归属方无法确认数据隔离。仍可使用已记录的会话完成生命周期 Stop。使用配套的 IsOS、EI、EOS 和契约资源重新启动后，即可使用归属方数据路由。

**预检：** Run 仅执行一次完整图准备，再校验已保存修订与渲染快照。EOS 与 EI 设置并行执行，渲染采用相同划分。图准入前按稳定所属进程顺序合并结果。已验证的 V2 生成记录已检查当前启动路径与文件摘要，因此 Run 不再通过单独的启动输入检查重复选择该生成记录；旧快照保留独立验证。所选 EOS 实例的包配置及本机外部依赖都进入 Apply 指纹；缺少依赖时 Apply 拒绝，变更后须重新 Apply。所属进程启动、持久运行回执及 Stop 顺序仍受生命周期边界的串行约束。 渲染比较在每次请求内只采集一次软件包、默认值和 EI 启动链清单并复用，同时保留已保存二进制摘要和快照文件检查。 写入启动回执前，Run 在持有软件包存储锁时重新检查所绑定的图库路径及确切的保存修订。具名 profile 切换待恢复时，在设置前和持有存储锁后均禁止 Start 和 Restart。[切换恢复][doc:packages.configure-and-compose]期间仍可使用 Stop 和状态查询。

**初始设置恢复。** 管理器串行处理所属服务启动请求，复用已就绪的服务。启动失败时，操作员可根据报错修复后重试。发生故障的服务保持停止，直到再次请求启动服务或部署。

## 控制与观测数据流

当前按钮链为 UI 激活 → EI 输入和认知 → EOS 入口和技能 → EOS Dispatcher → 模拟机械臂。接受的事件具有持久身份与最终结果；重复事件不会重复运动。IsOS 验证图路由，但不替代 EOS 执行器决策。

模拟观测器向 EOS 本地状态池写入。IsOS 读取所选新鲜快照用于展示，无需 EI 返回链。视觉流沿相机 → EOS 传输 → IsOS 监控器流动。观测路由使用运行／修订围栏与有界传递，执行器本地安全观测不依赖缓慢 UI。端口模式、速率和设置归[节点契约][doc:nodes.isos]所有。

## 启动、就绪与重连

管理器启动后开放本地监听器，并发启动空闲的 EI 和 EOS 设置服务。EOS 使用绑定图中受支持的实例；没有实例图时使用旧版 EOS 端点。管理器记录启动失败并继续处理请求。Run 启动部署工作进程，并可请求部署所选的设置服务。缺少 UI 包时 API 与 manager 仍可用。快速归属方健康及身份检查与昂贵的目录、图就绪评估分离。监听器可用不等于部署就绪。

同一图及 IsOS 路径的相同所选目录读取共享一个尚未完成的验证，避免分别占用目录执行名额。完成后移除共享读取，不缓存成功结果或故障。后续读取重新检查软件包及所属进程状态，命令准入独立验证。取消某个 HTTP 消费者不会取消仍服务其他消费者的工作。[运行时日志接口][doc:interfaces.server.isos]定义阶段耗时记录，以分别诊断 Run 准备、服务启动与所属进程启动。

CLI 复用通过私有 manager 比较服务身份与 API 来源；开发模式还比较运行程序路径和摘要。仍活动的孤立套接字阻止启动替代 manager。启动超时仅说明未观察到就绪，不证明子进程死亡。

EI 与 EOS 所有者服务可在 IsOS 退出后继续运行。manager 持久保存回执，探测存活归属方，并仅在运行身份匹配时重新附着。身份冲突或归属方遗忘运行会使部署降级并阻止准入。部署状态并发检查归属方及所选子进程，再按稳定顺序展示。缓存程序身份避免状态读取反复计算整个程序摘要。

**时钟归属：** [基础契约][doc:sdk.foundation] 定义共享时间与仿真时钟对齐的库机制。运行时截止时间、watchdog 和 Stop 使用主机单调时间；暂停仿真不能暂停它们。观测来源时间戳保留原有时钟域及身份。对齐估计不会修改主机时钟、使图路由合格或创建新的运行时时钟源。

## 停止与故障限制

Stop 关闭准入、请求归属方停止、记录证明并回收 IsOS 直接子进程。未知归属方证明或仍存活的已记录子进程继续保持未知，并阻止新 Run。Restart 保持先 Stop 的顺序。命令结果、HTTP 断开或启动超时不能代替停止证据。manager 不会向已复用 PID 的无关进程发送信号。对应的已尝试启动 EOS 归属方未确认 Stop 时，保留软件包服务及其回执；已有多实例运行的局部 Stop 只回收已确认归属方的服务。后续 Stop 使用同一运行围栏重试未确认归属方。准备期间已启动但尚未交付归属方的服务，仍可在启动回滚中回收。旧版部署对单一 `eos` 归属方遵循同一规则。

活动归属方路由须有明确受支持实现；端口类型匹配不能自行建立通用传输。当前进程边界是 Linux 私有 Unix 套接字。跨平台启动、等效停止语义、通用外部节点桥接和单一编译运行计划仍是目标。

## 直接子进程监督

[图部署与进程监督][doc:design.isos] · [服务定义契约][doc:sdk.isos]

独立服务位于图外，仅在显式 manager 操作后启动，manager 关闭时停止。软件包服务则跟随所选部署生命周期。

### 已选包服务

`0.2.1` 发布模式可以为 EOS 硬件节点声明包运行服务。Apply 只读取已选的 `adapter.package` 与 `adapter.settings.service_instance` 组合，校验部署本地包配置，并将其精确摘要写入不可变生成清单。Run 与 Restart 在启动前比较该摘要。IsOS 按包 ID、版本和服务实例合并节点，在独立会话中将每个已验证入口作为直接子进程启动，并在报告就绪前记录带运行栅栏的收据。EOS 获得按节点路径索引的私有套接字交接信息。旧 `0.2.0` 进程节点继续使用原有生命周期。

Apply 验证每个 EOS 实例所选服务的依赖计划。Run 在启动前使用已验证发行版和保存图重新解析计划。对于每条声明的依赖，IsOS 先启动提供方并等待绑定代次的健康状态，再于启动依赖方及返回归属方交接数据前复查提供方。启动回滚及 Stop 按启动顺序的逆序执行。依赖声明控制排序与就绪，各服务沿用独立的私有套接字交接。

选中的软件包声明检查器时，如果检查器、解析后的配置值、已验证的软件包回执、所选服务及外部输入均一致，Apply 可以复用通过的选择检查回执。否则，Apply 会将已保存的配置和排序后的服务选择发送给检查器。若配置被拒绝或检查失败，则无法发布新代次。Run 和 Restart 重新验证已记录的输入，包括原始保存 TOML 的摘要。草稿检查有独立范围及结果。

在图 `0.2.1` 中，每个 EOS 实例有独立的服务收据、套接字及子进程命名空间。服务配置仍从部署的精确软件包版本读取，与 Apply 校验并计算指纹的命名空间一致；实例命名空间不选择另一份配置模板。

Stop 先请求所有者关闭，再终止包服务。缺少所有者证明或包子进程意外退出仍为未知结果。服务收据包含 PID 启动时间和运行身份，因此重启后的管理器不会向重用的 PID 发送信号，也不会执行过期 Stop。此路径目前支持 Linux Unix 套接字；其他平台的加载器留待后续实现。

新 Run 启动前，IsOS 仅在通过 PID 和启动时间确认旧运行记录的所有子进程均已退出时，才读取剩余输出并清除旧服务收据。仍存活的子进程会保留收据并阻止新 Run。启动失败时只清理属于该候选运行的收据。

已选服务的 stdout 和 stderr 写入权限为 `0600` 的私有文件，再以有界、已清除控制字符的 IsOS `package_service_output` 事件导入，事件带收据中的运行 ID、精确包版本、实例、输出流和代次。Status 与 Stop 读取新增字节；管理器重启后可从收据偏移量继续读取，不会断开子进程的输出描述符。Apply 代次还对声明的外部文件依赖（包括本地原生库）保存指纹，因此文件字节变化会在服务启动前阻止 Run。

包服务 Unix 套接字使用 `/tmp/isos-package-<uid>/` 下的短 Linux 运行路径。IsOS 创建并检查权限为 `0700` 的所属用户私有目录，将部署运行目录、运行 ID 和精确服务版本哈希为套接字文件名，并只在运行收据及 EOS 交接信息中记录所得路径。Stop 删除套接字和 `.stop` 伴随套接字。因此即使 `ISOS_HOME` 或验证路径很长，Unix 套接字地址也不会超过内核限制。长路径专项测试覆盖地址长度和私有目录权限。

<a id="受管理组件节点"></a>

**受管理组件节点：** 注册进程类型把 IsOS 管理的组件放在 `isos/process/component` 下。类型声明决定允许的能力、设置、端口及生命周期；实例提供稳定身份、依赖、精确软件包锁定和声明设置值。IsOS 仅解析经过验证的入口，并只监护自己的直接子进程。其他核心的软件包贡献进程交给该所有者。不接受任意图命令或按包 ID 特制的启动器。

就绪由所有者验证。就绪失败或停止不确定不能变成成功运行。

**节点调试：** CLI 通过 IsOS HTTP 服务器执行按图选择的 list/info 和带 run 围栏的 echo/pub。IsOS 检查图/类型、解析 EOS 实例，并在归属方投递后复查身份。归属方运行时拥有被动最新输出读取和类型化软件输入准入；已应用实例携带显式调试输入允许列表。观察不会触发采集、改变图路由或跨越 Stop 存活。参见[公共调试契约][doc:interfaces.server.isos.post-apiisosv1nodesdebug]及[操作命令][doc:isos.first-use.debug-graph-nodes]。

Owner 健康探测并发执行，结果保持稳定的 owner 顺序，每次探测均有超时限制；不可用实例共享一个超时窗口，不相互串行阻塞。EOS setup 身份检查使用图中每个选定实例的 socket，而非旧的单 owner socket。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [图部署与进程监督][doc:design.isos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/core/isos</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [IsOS 构建与部署准备](init_cn.md)
  - [日志聚合设计](logs_cn.md)
  - [内置节点发现与外部工作进程托管](node-host_cn.md)
  - [IsOS 节点 SDK 与外部工作进程](node-sdk_cn.md)
  - [软件包管理器设计](packages_cn.md)
  - [模型控制仿真机器人](robot_cn.md)
  - [工作台设计](workbench_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.isos]: <../isos_cn.md>
[doc:design.isos.init]: <init_cn.md>
[doc:interfaces.server.isos]: <../../../api/server/isos_cn.md>
[doc:interfaces.server.isos.manager-ipc-v1]: <../../../api/server/isos_cn.md#doc-interfaces-server-isos-manager-ipc-v1>
[doc:interfaces.server.isos.post-apiisosv1nodesdebug]: <../../../api/server/isos_cn.md#doc-interfaces-server-isos-post-apiisosv1nodesdebug>
[doc:isos.first-use.debug-graph-nodes]: <../../../start/cli/debug_cn.md#doc-isos-first-use-debug-graph-nodes>
[doc:nodes.isos]: <../../node/isos_cn.md>
[doc:packages.configure-and-compose]: <../../../start/cli/packages_cn.md#doc-packages-configure-and-compose>
[doc:project]: <../../../../README_cn.md>
[doc:sdk.foundation]: <../../../api/node/foundation_cn.md>
[doc:sdk.isos]: <node-sdk_cn.md>
[doc:system.overview.isos]: <../../../architecture_cn.md#doc-system-overview-isos>
<!-- doc-links:end -->
