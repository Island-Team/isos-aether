# EI Agent 运行时的监督与恢复

[English][doc:design.ei.runtime.runtime:en] | [上下文、推理与任务执行][doc:design.ei] > EI Agent 运行时的监督与恢复

IsOS 管理器在保存的图通过 Check 和 Apply 后启动 EI Agent。Run 期间只有 EI System 归属方负责组合节点实例、连接、运行身份和直接子进程。旧版 `core.launch`、独立北向 Agent 流水线和进程内 StageRuntime 已移除。`ei --mode live` 无法启动并行 Agent。

## 当前执行链

在 [MuJoCo 图][doc:design.isos.robot] 中，EI 归属方根据已应用图启动 Context、Mission、Plan、Execute、System Transfer 和 Memory。当前记录直接进入 Memory。Workbench 将每条跨平面连线显示为一对紧凑的单端口引脚。Environment 读取排队反馈与 EOS 池，构建后续模型轮次。

owner 按图中连线绑定 Run 内状态。各节点负责自己的端口、设置和 Stop 行为。Mission 队列、规划和记忆库只由显式配置的消费者调用。

## Run、准入与 Stop

IsOS Apply 生成的图对 EI 只读。owner 按已验证声明创建节点与连接，绑定 run/revision，启动节点并监督直接子进程。`ei --managed --health-only` 只是 owner 的存活子进程；它不创建模型、Mission 或设备连接。独立启动与缺少 owner 的普通 managed 启动均拒绝。

owner 的输入、跨 owner 数据和调试入口检查当前运行身份与生命周期。节点仍经 SDK 发布和接收有类型数据，设备命令仍经过 EOS Dispatcher。Stop 关闭准入并结束节点与直接子进程；任务取消、命令结果和物理停止各自保留其证据，不能互相替代。确认结果以匹配 Run 的 owner Stop 回执为准。

## 任务失败与恢复

失败的模型请求或 Python 单元不产生可执行的编辑。[Execute][doc:nodes.ei.bridge.command] 根据已应用配置档检查所选步骤与实时证据，并读取匹配的 Dispatcher 结果。Memory 记录错误供下一轮使用。释放结果不确定时 Execute 在 Stop 前禁止继续提交，Mission 仍可处理上下文。

## 时钟、诊断与存储

使用共享 foundation 的时间和诊断机制，并保留 EI 注入与事件策略。局部耗时使用同一时钟域；来源样本保留其原始时钟。owner 日志与数据会话由 `owner_logs.py`、`owner_bridge.py` 和 `owner_transport.py` 负责；节点配置在创建前解析。旧 `ei.toml` 的管线设置不再启动后台 Agent，实际任务行为由保存图中的节点设置控制。

## 验证

从仓库根目录运行 `ei/.venv/bin/python -m pytest tests/ei/ei/test_launch_routing.py tests/ei/ei/test_owner_transport.py tests/ei/ei/test_owner_bridge.py tests/ei/ei/test_mission_cutover.py`。覆盖旧入口拒绝、owner 数据准入、节点任务和 Stop。局部测试不构成 MuJoCo 现场复测或发布资格证明。

**整合验证。** 从仓库根目录运行 `ei/.venv/bin/python scripts/check.py --scope ei --output data/test/ei-graph-pr650/ei-checks`。2026-12-10，该命令通过格式、Ruff、Pyright、全部九项导入契约及 1,577 项测试，另有六项跳过。`cargo test -p island-foundation --locked` 通过 62 项测试，`cargo clippy -p island-foundation --all-targets --locked` 通过。证据保留在被忽略的 `data/test/ei-graph-pr650/` 目录。

**本地部署复测。** 软件演示在全新的 IsOS 主目录中通过 Check、Apply、Run 和 Stop。在另一个主目录中，通过 `isos graph new demo --template mock` 创建的图通过 Check 和 Apply。启动该图后，使用 `isos demo activate mock-probe` 和 `isos demo result mock-probe` 验证按钮事件经过 EI 和 EOS Dispatcher 的路径。两个 owner 都确认了该次 Run 的 Stop，管理器拒绝了 Stop 后的再次激活请求。

<a id="ei-运行时设计"></a><a id="架构"></a><a id="所属模块"></a><a id="数据流"></a><a id="运行条件"></a><a id="相关文档"></a><a id="doc-design-ei-runtime-runtime-local-clock-foundation"></a><a id="doc-design-ei-runtime-runtime-event-mapping-and-durable-recovery"></a><a id="映射和顺序"></a><a id="持久操作恢复"></a><a id="supervisor"></a><a id="注册与状态"></a><a id="启动与就绪"></a><a id="失败与重启"></a><a id="停止与边界条件"></a>

<!-- doc-links:start -->
[doc:design.ei]: <../ei_cn.md>
[doc:design.ei.runtime.runtime:en]: <../../../../docs/specs/core/ei/supervision.md>
[doc:design.isos.robot]: <../isos/robot_cn.md>
[doc:nodes.ei.bridge.command]: <../../node/ei/mission/command_cn.md>
<!-- doc-links:end -->
