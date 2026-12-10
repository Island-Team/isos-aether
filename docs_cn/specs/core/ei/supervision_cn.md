# EI Agent 运行时的监督与恢复

EI Agent 只通过 IsOS 保存图、Check、Apply 和 Run 启动。EI System owner 是节点实例、连接、运行身份和直接子进程的唯一组合入口。旧 `core.launch`、独立北向 Agent 管线和进程内 StageRuntime 已删除；`ei --mode live` 不再启动另一套 Agent。

## 当前执行链

Robot Context 聚合已准入观测并持有目标和有限任务回合，经模型节点生成决策，再通过 Robot Bridge 与 EOS Dispatcher 下发。匹配回执返回任务控制器；启用效果验证时，再等待合格的新观测。每个节点的端口、设置与 Stop 由其节点接口定义。

Cognition 负责模型与上下文，Mission 提供任务记录与可复用领域算法，Bridge 负责外部交换，System 负责组合与进程监督。Robot Context 当前仍承载排队、规划回合和效果验收的具体编排。保留的 Mission 队列、规划、记忆和操作服务是可复用库，owner 不会自动启动旧决策循环或记忆后台任务。尚不可用的 Mission planner 节点不会成为隐式后备执行器。

## Run、准入与 Stop

IsOS Apply 生成的图对 EI 只读。owner 按已验证声明创建节点与连接，绑定 run/revision，启动节点并监督直接子进程。`ei --managed --health-only` 只是 owner 的存活子进程；它不创建模型、Mission 或设备连接。独立启动与缺少 owner 的普通 managed 启动均拒绝。

owner 的输入、跨 owner 数据和调试入口检查当前运行身份与生命周期。节点仍经 SDK 发布和接收有类型数据，设备命令仍经过 EOS Dispatcher。Stop 关闭准入并结束节点与直接子进程；任务取消、命令结果和物理停止各自保留其证据，不能互相替代。确认结果以匹配 Run 的 owner Stop 回执为准。

## 任务失败与恢复

当前 Robot Context 仍区分规划、执行、验证、完成、失败和取消。模型预算准备错误不会永久关闭任务入口；其他失败仍可能触发 `task_blocked`。删除旧编排没有改变该策略，也没有增加结果未知时自动重放。完整的下发确定性分类、恢复范围与任务状态机仍需在节点和共享契约处实现。

## 时钟、诊断与存储

使用共享 foundation 的时间和诊断机制，并保留 EI 注入与事件策略。局部耗时使用同一时钟域；来源样本保留其原始时钟。owner 日志与数据会话由 `owner_logs.py`、`owner_bridge.py` 和 `owner_transport.py` 负责；节点配置在创建前解析。旧 `ei.toml` 的管线设置不再启动后台 Agent，实际任务行为由保存图中的节点设置控制。

## 验证

从仓库根目录运行 `ei/.venv/bin/python -m pytest -c ei/pyproject.toml ei/tests/ei/test_launch_routing.py ei/tests/ei/test_owner_transport.py ei/tests/ei/test_owner_bridge.py ei/tests/ei/test_robot_tasks.py ei/tests/ei/test_robot_commands.py`。覆盖旧入口拒绝、owner 数据准入、节点任务和 Stop。局部测试不构成 MuJoCo 现场复测或发布资格证明。

**整合验证。** 从仓库根目录运行 `ei/.venv/bin/python scripts/check.py --scope ei --output data/test/ei-graph-pr650/ei-checks`。2026-12-10，该命令通过格式、Ruff、Pyright、全部九项导入契约及 1,577 项测试，另有六项跳过。`cargo test -p isos-foundation --locked` 通过 62 项测试，`cargo clippy -p isos-foundation --all-targets --locked` 通过。证据保留在被忽略的 `data/test/ei-graph-pr650/` 目录。

**本地部署复测。** 软件演示在全新的 IsOS 主目录中通过 Check、Apply、Run 和 Stop。在另一个主目录中，通过 `isos graph new demo --template mock` 创建的图通过 Check 和 Apply。启动该图后，使用 `isos demo activate mock-probe` 和 `isos demo result mock-probe` 验证按钮事件经过 EI 和 EOS Dispatcher 的路径。两个 owner 都确认了该次 Run 的 Stop，管理器拒绝了 Stop 后的再次激活请求。

<a id="ei-运行时设计"></a><a id="架构"></a><a id="所属模块"></a><a id="数据流"></a><a id="运行条件"></a><a id="相关文档"></a><a id="doc-design-ei-runtime-runtime-local-clock-foundation"></a><a id="doc-design-ei-runtime-runtime-event-mapping-and-durable-recovery"></a><a id="映射和顺序"></a><a id="持久操作恢复"></a><a id="supervisor"></a><a id="注册与状态"></a><a id="启动与就绪"></a><a id="失败与重启"></a><a id="停止与边界条件"></a>

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/core/ei</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [外部服务发现与观测准入](bridge_cn.md)
  - [上下文与提示词组装](context_cn.md)
  - [决策：从 Mission 语义到原语执行](decision_cn.md)
  - [模型客户端与推理生命周期](inference_cn.md)
  - [EI 库接口](library_cn.md)
  - [记忆与召回](memory_cn.md)
  - [任务调度与生命周期](mission-queue_cn.md)
  - [Python 节点发现与本地路由](node-host_cn.md)
  - [EI 节点编写与发现](node-sdk_cn.md)
  - [EI worker 与宿主接口](worker_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->

<!-- doc-links:end -->
