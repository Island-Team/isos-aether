# 测试与基准结果

本页保存已完成开发运行中的精选结果。验证新检出时使用[开发检查][doc:contributing.verify-the-changed-boundary]；这些带日期的结果不代表后续源码、实体硬件或已发布版本的资格。公开接口定义仍归所属指南。

[English][doc:testing:en]

## 已验证边界

| 日期 | 源码／变更 | 观察结果 | 能证明的范围 |
| --- | --- | --- | --- |
| 2026-11-29 | `957200df0`，五份扁平所有者配置 | 完整 EI：1,376 通过，一项已有预期失败；布局兼容矩阵：54 通过。打包：41 项及 75 个子测试；EI 暂存：23 通过。Rust 配置／UI／安装：27 通过；CLI 指南：七项；生成准入：27 项；版本元数据：两项。严格 Clippy、Ruff、Pyright、九个导入契约及格式化／检查通过。 | `config/` 仅保留 `ei.toml`、`prompt.toml`、`eos.toml`、`isos.toml`、`ui.toml`。干净检出可加载两个模式与资源根。当前格式的真实 Validate／Apply 使用实际 EI/EOS 设置适配器通过；有界快照排除 UI／管理器／auth／图文件，无关 UI 编辑保持生成不变。未执行部署 Run 或物理动作。 |
| 2026-11-29 | `349945416`，运行时 TOML 合并 | 完整 EI：1,366 通过，一项已有预期失败；定向提示／配置：47 通过。打包：41 项及 74 个子测试；EI 暂存：23 通过；资源选择：六项通过；脚本运行时：五项通过。Ruff、Pyright、九个导入契约及格式化／检查通过。 | 七份共享运行时 TOML 减为三份。操作默认值保持注释，生效提示数据移入 `[prompts]`，保留唯一资源映射。提示正文／数组顺序及本地 live／fleet 有效配置精确保留。四份冗余本地 EI 文件已归档为私有备份。仅受跟踪文件的检出无需本地覆盖即可加载两个模式。 |
| 2026-11-29 | `8937d08c2`，内置默认值与注释式设置参考 | 完整 EI：1,363 通过，一项已有预期失败。定向 EI 配置：66 通过。Rust 配置／UI／安装：26 通过；打包／策略／缓存：41 通过及 73 个子测试。严格 Clippy、Ruff、Pyright、九个导入契约及完整格式化／检查通过。 | 两份设置 TOML 均解析为空文档。默认值由代码提供，显式覆盖仍生效，无效 profile 被拒绝。与不可变旧源码比较，live／fleet、模型绑定及 Unix socket 设置保持一致。TCP 默认字段不会渗入显式 Unix socket 端点。提示／资源数据仍生效，私有文件仍被排除。 |
| 2026-11-29 | `47eab8066`，源码开发 `.env` 覆盖 | 引导加载器：三项通过；EI dotenv：六项通过。打包／安装器：41 通过及 73 个子测试；EI 暂存：23 通过。Ruff、实现 Pyright 与完整格式化／检查通过。 | 源码脚本将仓库根目录 `.env` 作为后备来源，不执行 shell 展开。已导出的变量（包括空值）不会被文件替换。开发准备保留其他条目，仅写入 `ISOS_MODE=dev`；安装启动器不发现工作目录中的 `.env`。受版本管理的 TOML 值保持不变。 |
| 2026-11-29 | `c3927515a`，直接可用的 IsOS 配置 | Rust 配置／UI／安装：26 通过。打包／策略／缓存：39 通过及 65 个子测试。EI 后端／暂存：23 通过。机器人图组合器：12 通过；脚本运行时：五项通过。 | 一个生效且带注释的 `isos.toml` 供源码和安装版管理器／UI／安装器使用，无需复制示例。共享及消费者专属选择器优先级、未知节拒绝、私有文件排除及包内精确内容通过。Git 检查未发现任何符合忽略规则的受跟踪文件。 |
| 2026-11-28 | `9fbbef134`，标准配置（PR 595） | 完整 EI 套件：1,348 通过，一项预期失败。Rust 配置／UI／安装：26 通过。打包／策略／缓存：37 通过及 54 个子测试。脚本运行时：五项通过。 | 合并默认值、部分覆盖、旧覆盖优先级与畸形来源拒绝。干净检出可加载两个 EI 模式与安装默认值；带标记的私有文件不会进入包，安装往返通过。七个已有私有配置文件保持原样且被忽略。 |
| 2026-11-28 | `57d627559`，统一身份（PR 594） | Foundation：51 通过；管理器身份：三项；日志收集器：15 项；定向 EI：194 项。原生绑定冒烟检查通过。 | 规范语法／索引处理、所有者范围、收集器查询与机器人请求／命令关联。关联不代表实体任务成功。 |
| 2026-11-27 | Foundation 集成（PR 588，合并 `0aa70f249`） | 构建平台 wheel 并安装到隔离目标；检出目录外的隔离 Python 加载原生库并验证 ABI 1、宿主时钟及精确 JSONL 追加。C 客户端及整数／深度／边界夹具通过。 | 打包原生加载与共享原语兼容。仿真对齐仍是库 API；未进行仿真器或硬件资格验证。 |

配置运行还通过严格 Clippy、Ruff、Pyright、全部九个导入契约及完整格式化／检查，包括 211 个文档页面，无过时引用或失效链接。预期失败是已声明的密集 JSON 规范宿主复制配额基准，不计作通过。测试套件耗时不是运行时性能基准。

2026-11-29 运行还通过严格管理器 Clippy、Ruff、Rust 格式及完整格式化／检查，覆盖 213 个文档页面。只读 demo 审计比较编译后的 EI 节点设置／端口与当前内置载体连线，无需迁移内置图。运行时操作身份由节点分配，不作为图字段保存。此次审计未进行外部硬件软件包准入，也未启动仿真器／模型服务。现有组合器回归命令为 `ei/.venv/bin/python -m pytest -q scripts/test_robot_graph.py`。

**复现：** [配置验收][doc:contributing.verify-the-changed-boundary]拥有定向配置命令。完整 EI 运行使用 `(cd ei && .venv/bin/python -m pytest -q)`。身份边界在准备好的仓库根目录运行：

```sh
EI_PYTHON=ei/.venv/bin/python cargo test -p isos-foundation
EI_PYTHON=ei/.venv/bin/python cargo test -p isos --bin isos runtime::manager::identity_tests
cargo test -p isos --bin isos runtime::logs
ei/.venv/bin/python -m pytest -q ei/tests/ei/test_foundation_identity.py ei/tests/ei/test_unified_evidence.py ei/tests/ei/test_robot_identity.py
```

这些定向命令覆盖选定边界，并不重现每个历史套件总数。[Foundation 契约][doc:sdk.foundation]拥有 ABI 与绑定要求。[贡献指南][doc:contributing]记录模拟服务器、节点调试、图 profile 与软件包准入的验证方法。

## 启动耗时样本

2026-11-27 的一次前后运行比较使用相同的已保存 demo 修订，未重建软件包。变更共享进行中的选定目录验证，并重叠执行独立准备工作；机制归 [IsOS 运行时设计][doc:design.isos.runtime]所有。

| 边界 | 之前 | 之后 |
| --- | ---: | ---: |
| Run HTTP 请求 | 59.661 s | 35.346 s |
| 图准备 | 42.473 s | 16.578 s |
| 启动选择 | 未单独测量 | 3.144 s |
| 软件包服务冷启动 | 未单独测量 | 12.725 s |
| EOS 所有者启动 | 未单独测量 | 0.806 s |
| EI 所有者启动 | 未单独测量 | 0.128 s |

最终样本经过已确认 Stop、管理器重启和一次显式 Run，同时存在独立浏览器读取。一次并发 GET 突发测得全局目录 1.686 s、图 5.648 s、选定目录 5.660 s。这些观察不是百分位、最大容量、发布阈值或硬件执行证明。阶段值不涵盖全部 HTTP 耗时。保留证据未定义可重复的硬件／负载配置，因此不能据此声称跨机器提速。

**重复方法：** 使用[首次使用的 Apply／Run／Stop 流程][doc:isos.first-deployment]，显式选择 home 和 API origin。固定已保存图修订、软件包版本、组件二进制与配置。重启管理器前确认 Stop，等待所有者空闲就绪，再用该精确修订围绕一次 `POST /api/isos/v1/runtime/control` Run 请求测量单调耗时。验证回复与所有者状态，通过[服务器日志接口][doc:interfaces.server.isos]收集图准备、启动选择、软件包服务和各所有者的 `deployment_run_stage` 记录。记录冷／热条件与竞争读取。新的基准需要重复试验及资源／负载元数据；旧单次诊断脚本已退役。

## 图检查耗时样本

2026-11-29，`fix/graph-check-performance` 变更将本机 demo 的 Check 中位耗时从 8.512 秒降至 3.557 秒，减少 58.2%。测量在 Linux x86-64、Intel Core i5-12490F、Rust 1.98.1 上比较原有开发二进制与重新构建的管理器，使用一个 EOS 实例、EI 及约 37 MB 的已安装模拟器载荷。每个二进制执行三次成功的热态试验，在同一检出目录、相同图、软件包和所属进程服务下测量只读命令 `target/debug/isos config validate config/graph-pool/demo.nodes.json`。基线为 8.807、8.512、8.499 秒；优化后为 3.551、3.566、3.557 秒。另一次成功的 `strace -f -e trace=openat` 试验显示，同一未变更载荷文件的重复打开次数从 38 降至 2。剩余读取分别覆盖所选图和单独检查的已应用图。这些本机样本证明重复验证减少，不代表尾延迟、跨机器目标或硬件执行证明。[运行时设计][doc:design.isos.runtime]定义请求内复用机制。

**验证：** 使用配套所属进程二进制的串行管理器测试通过 531 项单元测试和 41 项集成测试，另有 3 项现有忽略测试。严格 Clippy 及 Rust、文档格式检查通过。初次测试使用旧所属进程二进制而未通过目录身份匹配；并行运行还触发现有队列测试的一秒期限，因此最终运行采用仓库规定的串行设置。

**复现：** 通过 `cargo build --locked --workspace --bins` 构建配套二进制，再运行 `ISOS_AETHER_BIN_DIR="$PWD/target/debug" ISOS_EI_BIN_DIR="$PWD/ei/bin" cargo test --locked -p isos -- --test-threads=1` 和 `cargo clippy --locked -p isos --all-targets -- -D warnings`。在相同配置目录和精确软件包固定版本下重复上述验证命令，记录单调时钟耗时及每次退出状态；版本比较期间保持已安装所属进程二进制和服务状态不变。完整结果保存在忽略目录 `data/test/<run-id>/`。回归用例覆盖共享及传递依赖、投影隔离、冲突及循环、下一次请求检测载荷变化，以及在目录、验证或渲染请求之前拒绝不支持的能力。

## 其他基准归属

| 测量 | 权威指南 |
| --- | --- |
| EI stage 投递、准入、竞争及探索性 IPC 比较 | [EI 基准][doc:ei.tests.benchmarks] |
| 合成图像池扇出、慢读取者、吞吐、尾延迟与 Stop 限制 | [EOS 池测量限制][doc:design.eos.pools] |
| 所有者 CPU bridge 传输及复制／时钟限制 | [CPU bridge][doc:sdk.infra] |

每个结果旁保留工作负载、投递语义、拒绝／替换计数和测量边界。回调返回、所有者确认、持久准入与物理完成测量不同事项。

## 证据保留与清理

2026-11-28 清理先提取这些摘要，再删除旧本地测试运行、运行日志和临时诊断文件。历史原始轨迹已不在此检出中；以上表格是保留摘要，并非可独立重放的数据集。已有详细基准摘要仍归所属指南。临时根目录数据类型草稿已退役；已实现载荷仍在[共享类型参考][doc:types]中，计划工作归独立路线图。

新工作在调查与评审期间将完整输出保存到新的被忽略目录 `data/test/<run-id>/`。退役该运行前，将源码身份、可复现命令、有意义结果、工作负载和重要限制写入所属测试／基准指南。未解决失败和活跃评审所需证据保留至问题解决。保存摘要后移除过时原始运行和工具缓存；保留已保存图、私有配置、软件包状态、所有者记忆及用户有意保存的备份。不要移除运行中所有者仍在使用的文件。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [贡献指南][doc:contributing]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：docs_cn</summary>

浏览本目录的文档及下级目录。

- [仓库](../README_cn.md)
- 同级文档：
  - [文档地图](README_cn.md)
  - [系统架构](architecture_cn.md)
  - [仓库变更记录](changelog_cn.md)
  - [共享契约与源码资源](contract_cn.md)
  - [贡献指南](contributing_cn.md)
  - [代码与文档规范](conventions.v2.0.1_cn.md)
  - [IsOS 软件包管理器](package_cn.md)
- 下级目录：
  - [api/](api/README_cn.md)
  - [core/](core/README_cn.md)
  - [node/](node/README_cn.md)
  - [start/](start/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing]: <contributing_cn.md>
[doc:contributing.verify-the-changed-boundary]: <contributing_cn.md#doc-contributing-verify-the-changed-boundary>
[doc:design.eos.pools]: <core/eos/pools_cn.md>
[doc:design.isos.runtime]: <core/isos/runtime_cn.md>
[doc:ei.tests.benchmarks]: <../ei/tests/benchmarks/README_cn.md>
[doc:interfaces.server.isos]: <api/server/isos_cn.md>
[doc:isos.first-deployment]: <start/isos_cn.md#doc-isos-first-deployment>
[doc:project]: <../README_cn.md>
[doc:sdk.foundation]: <api/sdk/foundation_cn.md>
[doc:sdk.infra]: <api/sdk/infra_cn.md>
[doc:testing:en]: <../docs/testing.md>
[doc:types]: <api/type_cn.md>
<!-- doc-links:end -->
