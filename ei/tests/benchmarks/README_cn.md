# EI Q03 固定归属方基准

[English][doc:ei.tests.benchmarks:en]

这些是本地证据测量，不是容量或发布门槛。在固定的源码检出中运行 uv sync --extra dev --extra vec 准备环境。JSON 及完整命令输出保存在被忽略的 data/test/&lt;run-id&gt;/ei-bench/。默认调用先预热一次，再测量五轮：

```sh
uv run python tests/benchmarks/ei_q03.py --case stage-baseline --output data/test/<run-id>/ei-bench/stage-baseline.json
uv run python tests/benchmarks/ei_q03.py --case stage-contended --output data/test/<run-id>/ei-bench/stage-contended.json
uv run pytest -q tests/benchmarks/test_ei_q03.py
```

--items 和 --runs 是诊断覆盖选项；发布证据使用 10,000 次阶段 offer 和五轮测量。阶段资源样本为 {"backend":"robot-a","reference":"robot","sample":{"eos_robot_id":"robot-a","text":"ready"}}，规范编码为 92 字节，SHA-256 为 e389fc4fa4bda35e7565b6d2d42b6c8b1625c1ba9935b4bd4f8f374f654d1955，身份从 r-00000 到 r-09999。竞争观测独立使用 {"items":[]}，为 12 字节，SHA-256 为 eef46741adfc3a9f76294d3b78f37a45f113092ac9d44ee77c7a038a88ff09a1，身份从 o-00000 到 o-09999。JSON 输出记录两类准确规范发布载荷的哈希与长度。

每个 1 ms offer 节拍先发布资源，竞争模式下再发布观测，然后准确排空一个就绪项。发布结束后的屏障每 1 ms 排空一次，直到每条活动路由均满足 delivered + overflow = offered 且没有待处理值，否则两秒后失败。阶段延迟使用入口到处理器的单调时钟耗时。单个最新值槽可以合并 offer；基准校验身份、计数及 Stop 后静默。

两个阶段用例均不发送执行器或安全流量。结果受 offer 速率限制，不表示最大容量。

## 可复用节点与数据流工具

`harness.py` 将测量与具体 case 分开。case 提供接收序号的可调用对象，闭包持有类型化输入、节点或数据流，并验证输出身份和内容。返回表示该 case 明确声明的完成边界。`AsyncHandler` 使用持久事件循环等待异步处理器；当前为顺序完成，不是并发异步执行器或通用图执行器。

`Lane` 支持直接调用、有界单消费者线程 FIFO，以及单待处理槽的 latest 替换。`measure` 按绝对单调时钟计划 offer，保留生成器迟到，不通过移动后续时间隐藏延迟；零速率表示饱和实验。已接受样本必须全部归入成功、失败或替换，不能重复、乱序或在 Stop 后残留。处理器异常成为失败回执，消费者无法退出则直接失败。传输 case 还检查对端退出状态。

报告包含 offer、接受、成功、失败、拒绝、替换计数，offer 到完成、计划到完成、处理器耗时、生成器迟到的分位数，截止时间违约、采样队列高水位、总耗时及父进程 CPU。`unsatisfied` 合计未成功 offer 与超过计划截止时间的完成样本。分位数仅包含成功样本，必须结合拒绝、替换和失败计数解读。可保存原始 offer 与回执。父进程 CPU 不包含子进程；不测量内存、分配、内部复制次数或物理延迟；采样队列高水位可能低估瞬间占用。

回调返回、接收方确认、EOS 持久准入和物理完成是不同边界。调用者绑定自己的同步或异步节点，无须改动调度和报告格式。例如：

```python
lane = Lane(lambda sequence: validate(node.handle(make_input(sequence))), capacity=64)
result = measure(lane, items=2000, rate_hz=1000, deadline_us=2000, raw=True)
```

最新状态使用 `Lane(handler, capacity=1, policy="latest")`；替换不能取消正在执行的处理器。FIFO 和 latest 的语义不同。工具不提供图路由或执行器权限，领域验证属于 case。

### 实际 EI 数据流

`node_flow.py` 使用 Q03 图 fixture，将真实 `StageRuntime` 的 resource 发布送到已绑定回调，验证身份与 Stop 后静默。包含事件构造和运行时路由，不包含感知算法、模型、EOS 跨进程交换或执行器；消费者是桩，不构成完整认知资格证明。

### 临时方法比较

`compare.py` 与 `probes.py` 仅为实验适配器，不替换 owner 协议。所有 case 使用相同六个 `float64` 数值及 padding 语义；JSON 与二进制编码长度不同。记录序号零的载荷哈希和长度。每个 case 先在同一对端上进行 100 次不计时预热，多轮确定性轮换顺序，各 case 新建对端。测量包含编码和接收验证；IPC 包含序号确认。Rust 对端验证相同向量及 padding，但运行时与分配实现不同，因此不是仅载体差异。

| case | 模式与复制 | 竞争及限制 |
| --- | --- | --- |
| Inline JSON | 调用方编码、解码、验证 | 无进程跨越，处理器可拖延生成器 |
| Queue JSON / packed | 有界线程队列后执行相同处理器 | Python 调度与对象分配，无进程跨越 |
| Unix stream JSON / packed | 持久 socket pair、长度帧、单未完成请求及确认 | socket 缓冲和顺序服务，需要处理部分读 |
| Unix sequenced packet packed | 保留消息边界、单请求及确认 | 内核缓冲，不是流水线流式实现 |
| Shared slot packed | 共享数组、进程间条件变量、读写复制及确认 | 单槽共享锁，不是无锁、零复制或 EOS 不可变池导出 |
| Unix stream Rust packed | 相同帧与向量语义、原生接收方 | 独立测试对端，不是 EOS owner 或 Dispatcher |

不能从这些具体实现推断 socket 或共享内存的普遍排名。后续候选包括流水线 socket、生成式紧凑编码、原生 SPSC ring 和独立节拍的最新状态读者。网络、middleware、多读者、远程时钟及大数据/GPU 引用需要独立适配器。

### 复现

在仓库根目录使用已准备好的 EI 开发环境；工作树缺依赖时替换工具路径：

```sh
mkdir -p data/test/ei-benchmarks
rustc --edition=2021 -O ei/tests/benchmarks/socket_peer.rs -o data/test/ei-benchmarks/socket-peer
PYTHONPATH=ei ei/.venv/bin/python -m tests.benchmarks.compare --output data/test/ei-benchmarks/comparison.json --items 1000 --runs 3 --rates 1000 0 --padding 0 4096 --raw --rust-peer "$PWD/data/test/ei-benchmarks/socket-peer"
PYTHONPATH=ei ei/.venv/bin/python -m tests.benchmarks.compare --output data/test/ei-benchmarks/latest.json --items 1000 --runs 3 --rates 1000 0 --padding 0 --policy latest --raw
PYTHONPATH=ei ei/.venv/bin/python -m tests.benchmarks.node_flow --output data/test/ei-benchmarks/stage.json
PYTHONPATH=ei ei/.venv/bin/python -m pytest ei/tests/benchmarks -q
```

2 ms 只是探索性统计阈值，不是控制器要求。饱和时，完成延迟取决于有界准入；inline 无法拒绝，不能直接与队列比较。先用未饱和节拍比较延迟，再用饱和实验观察过载。单未完成请求实现不能证明最大 IPC 容量。完整日志、失败及原始 JSON 保存到被忽略的 `data/test/<run-id>/`。

### 扩展与决策

先测小状态及控制消息，再扩展明确字段、单位、来源年龄、大小和交付语义的 workload。扫描速率、大小、路由数与 fanout，注入慢消费者、CPU 竞争、突发、断开和重启，独立测量 Stop。真实 owner/Dispatcher 的崩溃、旧代次、过期目标和不确定命令恢复仍需专门 case；当前传输探针不证明这些语义。

只有重复测量同时满足目标 offer 速率、截止成功率、新鲜度和资源边界，才能选择方法。离散命令保留 EOS 持久身份及准入；最新状态允许替换；连续设定值需要显式流代次、序号、有效期及 EOS watchdog；大数据引用需要生命周期与配额设计。自动发现或相同数据形状不授予执行器路由。

### 本地探索结果：2026-11-21

记录的 Linux x86-64/Python 3.12 主机上，按 1,000 Hz 各运行三轮、每轮 1,000 个样本。以下是每轮 offer 到完成 p99 的中位数；IPC 包含确认，不是单向或物理延迟。小 packed 载荷 56 字节，带 padding 为 4,152 字节。表格保存历史摘要；[证据保留][doc:testing]说明旧原始数据和探索日志的退役。

| case | 小载荷 p99，µs | 4 KiB padding p99，µs |
| --- | --- | --- |
| Queue packed | 117 | 114 |
| Unix stream JSON | 320 | 606 |
| Unix stream packed，Python 对端 | 229 | 245 |
| Unix sequenced packet packed | 265 | 281 |
| Shared slot packed，Python 对端 | 303 | 867 |
| Unix stream packed，Rust 对端 | 193 | 239 |

有节拍 case 均未拒绝 offer。JSON socket 在 3,000 个小样本中有 9 个、3,000 个带 padding 样本中有 29 个超过探索性计划到完成 2 ms 阈值，其余 paced case 无违约。这只是单机尾部行为，不是产品保证。饱和试验大量拒绝，不能证明载体最大容量。共享数组在锁内进行 Python 序列复制，不能据此判断原生共享内存 ring。真实 stage case 在 1,000 Hz 下交付 2,000/2,000，offer 到完成 p99 约 222 µs，无探索性截止违约。

暂定选择：内部节点保留进程内类型化值；解耦工作测试有界队列/latest 槽；小数据 IPC 首先推进持久类型化 Unix stream。Sequenced packet 是帧边界替代方案，本次未显示优势。离散命令保留现有 EOS 边界，直到真实 owner case 能比较相同保证。连续控制必须补充流水线、过期和 watchdog case；4 KiB 不能证明图像/张量或跨进程借用方案。

单独 latest-policy 扫描保持精确计数：每个排队 case 的饱和实验在 3,000 次 offer 中交付 3 个、替换 2,997 个，表明合并而非无损吞吐。1,000 Hz 时 JSON stream 替换 1/3,000，其余排队 case 全部完成。验证通过 14 个基准测试、EI 全套 708 个测试、Ruff/format、定向及完整 Pyright、六项 import 契约、Rust 格式及文档检查。完整命令和日志见上述证据目录。探针不覆盖生产 EOS owner 准入或连续控制 watchdog。

## 持续 CPU 缓冲流 smoke

`streaming.py` 复用 `Lane` 和 `measure`，增加独立确认读线程及三帧 in-flight 窗口，使生产者在前帧消费期间继续发布。两种方法的 in-flight 上限相同。Unix stream 发送长度/序号/槽元数据和带序号前缀的二进制缓冲，接收者分配 bytearray 并用 `recv_into` 填充。共享内存方案复制到三个槽之一，仅通过 socket 发送元数据，接收者扫描映射视图。槽按实际发送顺序复用，不能按 offer 序号取模，因为 latest 替换会跳号；必须收到顺序确认后才能复用。

接收者验证缓冲内序号并扫描完整逻辑载荷的 CRC32，然后确认，以检测损坏及错误槽复用。fixture 创建不计时；发布复制、传输、调度和校验扫描均计时。数据是有效的合成原始布局，不包含采集、推理、压缩、图片解码、GPU 传输或生产 owner 执行。

| workload | 逻辑载荷 | 默认速率 | 探索性年龄阈值 |
| --- | --- | --- | --- |
| Control | 六个 float64，48 字节 | 1,000 Hz | 2 ms |
| Tensor | float32 `[1,64,128,128]`，4 MiB | 60 Hz | 16.667 ms |
| 点云 | 100,000 个 float32 XYZI 点，1,600,000 字节 | 30 Hz | 33.333 ms |
| 图像 | RGB uint8 `[1080,1920,3]`，6,220,800 字节 | 30 Hz | 33.333 ms |

每个传输缓冲另带八字节序号前缀，帧头和确认另计。默认 latest 有一个待处理槽及最多三帧 in flight；替换单独计数，不冒充交付。FIFO 是独立的有界拒绝实验。接收完成使用同机单调时钟，报告 offer 到验证及计划到验证延迟、接收截止违约及未满足 offer 数。发送处理器返回仅表示写完成，不能等同接收完成。

每 100 ms 采样父进程及对端 RSS。共享槽有显式容量边界；父进程还保留增长的 offer/receipt 及最终序列化，因此只是有限时长 smoke，不证明长期恒定内存或无泄漏。对端 peak RSS/CPU 包含一次预热。生产停止后核对全部已发送身份、排空确认，等待工作进程退出和确认线程 join，之后才关闭/unlink 共享内存。此处关闭耗时不是物理或紧急 Stop。

```sh
PYTHONPATH=ei ei/.venv/bin/python -m tests.benchmarks.streaming --output data/test/ei-stream-smoke/streams.json --seconds 30
PYTHONPATH=ei ei/.venv/bin/python -m tests.benchmarks.streaming --output data/test/ei-stream-smoke/control-long.json --seconds 120 --cases control
PYTHONPATH=ei ei/.venv/bin/python -m tests.benchmarks.streaming --output data/test/ei-stream-smoke/slow-image.json --seconds 5 --cases image --receiver-delay-ms 50
PYTHONPATH=ei ei/.venv/bin/python -m pytest ei/tests/benchmarks/test_streaming.py -q
```

Smoke 通过条件为载荷完整有序、完成/替换/拒绝精确记账、最多三帧 in flight，以及进程/线程/映射正确清理。交付比例及截止违约仍作为性能结果报告。长期 soak、并发多流、Rust 大载荷对端、分配/复制插桩、对端崩溃注入及生产 run/Stop 仍需单独 case。

### 流 smoke 证据：2026-11-21

两种方法的 30 秒 case 均通过完整性、顺序和清理检查。每个 tensor 流在 60 Hz 下交付 1,800/1,800（约 240 MiB/s）；每个点云及 RGB 流在 30 Hz 下交付 900/900（约 45.8、178 MiB/s）。计划到接收验证 p99 的 socket/shared 结果为 tensor 7.439/6.612 ms、点云 3.735/2.630 ms、图像 10.987/9.028 ms；这些 bulk case 无探索性帧周期截止违约。30 秒 1,000 Hz control 的 socket 交付 29,968/30,000、shared 29,971/30,000，其余待处理 offer 被替换；计划 p99 为 0.271/0.258 ms，分别有 0/1 个交付样本超过 2 ms。

另两个 120 秒、1,000 Hz control 进程同时运行，且与剩余 bulk case 重叠。Socket 交付 119,838/120,000、替换 162；shared 交付 119,842/120,000、替换 158；无载荷或顺序失败。计划 p99 为 0.284/0.272 ms，观察到最大值 7.020/5.718 ms，分别有 1/3 个交付样本超过 2 ms；优雅关闭约 10 ms。对端在采样稳态窗口内 RSS 不变；父进程因保留逐样本记录增加约 83–85 MiB，不能证明生产流恒定内存。并发负载随时间变化，因此不能作为严格载体排名。

逐 case 计数、CPU、RSS 和清理耗时见被忽略的 `data/test/ei-stream-smoke/`。复用固定合成源缓冲，仅改变序号前缀；不测量源生成、真实图像/张量变化或推理分配。这些结果支持推进小数据类型化 socket、评估大数据共享映射，但不证明生产 EI↔EOS 路由或 GPU 传输。

10 秒 10,000 Hz control 压力测试每种方法 offer 100,000 次：socket 交付 95,072、替换 4,928；shared 交付 95,607、替换 4,393。计划 p99 为 0.236/0.172 ms，分别有 1/0 个交付值超过 2 ms。完整性、顺序及清理通过，但明确不构成无损 10 kHz 容量证明。

每帧消费 50 ms 的五秒 RGB 过载实验中，socket 交付 86/150、shared 94/150，全部交付帧超过 33.333 ms 新鲜度阈值。Shared 三帧 in flight 时计划 p99 达 254 ms；`--slots 1` 降至 146 ms（交付 91/150），仍未恢复新鲜度。Latest 仅替换待处理 offer，不能撤回已选中或在途帧，因此需设计接收方过期/替代规则并调整窗口，不能推断共享内存发布快就自动保持状态新鲜。槽存储从约 17.8 MiB 降至 5.9 MiB。以上均使用合成缓冲及 Python 对端；24 个基准正确性测试和定向类型、lint、格式检查通过。

## 生产 CPU 编解码器对比

`infra.py` 使用真实 `isos_foundation.transport` 编解码器与 Rust `isos-foundation` 回显对端，复用 control／tensor／cloud／image 负载布局，报告有界同步 RTT、完整载荷／元数据校验及描述符清理。每个 SHM 请求和回复均分配并封印不可变缓冲区；上述临时可复用槽位探针具有不同成本与寿命保证。命令、结果和局限见[所属运行时指南][doc:design.ei.runtime.bridge.cpu-owner-data-lane]。当前生产节点输入仍为受准入控制的 JSON；编解码器基准不会启用任意二进制节点端口。

<a id="eos-ei-dataflow"></a>

## 生产 EOS→EI 上下文数据流 fixture

[运行时指南][doc:design.ei.runtime.bridge.cpu-owner-data-lane]逐项对照原计划，给出完整 29 项 JSON 矩阵结果、重复基线、限制与待完成验收。覆盖仍不完整：本套件没有端到端多 MiB 二进制媒体或小数据/媒体混合争用结果。

`dataflow.py` 测量原生 fixture 硬件 → 真实 EOS owner/worker → 类型化 pool writer/export → 生产 EOS–EI 传输 → 真实 EI owner → 外部包进程 → 观测准入 → 部件渲染 → 上下文编译。工作负载从现有 demo 派生；生成的图和 owner 投影仅保存在被忽略的证据目录。数据源为确定性的原生测试硬件，不执行模型或执行器操作。

外部包进程在内部组合生产 `Admission`、`PartContextNode` 和 `ContextCompilerNode` 类。目前公共包节点到内置节点的图路由尚不可用，`graph_gap` 明确记录这一限制。因此该测试验证已实现的 owner/包边界和生产上下文类，不把缺失的公共图连接或公共 perception 节点称为已验证。该夹具直接调用 owner 投影，不验证 IsOS Apply：池导出要求 `in_process`，IsOS 要求端点载体一致，而 EI 跨 owner 路由声明要求 `unix_socket` 与版本 `1` 的契约。声明 bridge 本身不转换载体，也不负责调度出口。每个来源/消费者都有独立包进程与编译器；多部件提示词组装由独立上下文正确性测试覆盖。计时包含包 IPC、JSON 编解码/校验、完整性哈希，以及 fixture 每次观测调用 `asyncio.run` 的成本。编译使用显式采样请求，按每轮时长选择间隔，遵守编译器最多保留 256 个请求身份的上限；两次编译之间仍持续渲染。

先构建 release 二进制，再运行正确性检查和计时。各 case 顺序执行，计时期间不要并行构建。从仓库根目录运行：

```sh
CARGO_BUILD_JOBS=2 cargo build --release -p aether-runtime --bins --lib
EOS_EI_BENCH_BIN_DIR="$PWD/target/release" PYTHONPATH="$PWD/ei:$PWD" ei/.venv/bin/python -m pytest ei/tests/benchmarks/test_dataflow_eos.py ei/tests/benchmarks/test_dataflow_faults.py ei/tests/benchmarks/test_dataflow_report.py ei/tests/benchmarks/test_dataflow_endpoints.py -q
PYTHONPATH="$PWD/ei:$PWD" ei/.venv/bin/python -m tests.benchmarks.dataflow --bin-dir target/release --suite smoke --seconds 5 --warmup 2 --output data/test/eos-ei-smoke
PYTHONPATH="$PWD/ei:$PWD" ei/.venv/bin/python -m tests.benchmarks.dataflow --bin-dir target/release --suite matrix --seconds 5 --warmup 2 --output data/test/eos-ei-matrix
PYTHONPATH="$PWD/ei:$PWD" ei/.venv/bin/python -m tests.benchmarks.dataflow --bin-dir target/release --suite baseline --seconds 60 --warmup 5 --runs 3 --output data/test/eos-ei-baseline
PYTHONPATH="$PWD/ei:$PWD" ei/.venv/bin/python -m tests.benchmarks.dataflow --bin-dir target/release --suite soak --seconds 600 --warmup 5 --output data/test/eos-ei-soak
```

29 个 case 的矩阵在完整 `context` 链之外，分别提供 `admission-only`、`admission-fanout` 和 `part-only` 终点。Receipt 标明终点，省略未执行阶段的时间戳；非 context 模式不编译请求。四个 baseline case 分别覆盖 1,000 Hz 准入、1,000 Hz 完整上下文、大文本，以及两源/四消费者扇出。

每次调用使用新的输出目录；`--labels` 可选择当前 suite 中的 case。显式设置 `EOS_EI_BENCH_BIN_DIR` 后，EOS 正确性测试会将缺失二进制或 fixture 前置条件视为失败，而非静默跳过。这些是复现命令，不表示所有时长均已执行。

矩阵覆盖 10/30/60/100/500/1000 Hz；joint、health、text、detection、pose、image、cloud、tensor 逻辑 JSON；512/4096/12000/32768 字节 envelope；1/2/4 个源和 1/2/4/8 个消费者。采用有代表性的正交 case，而非全部笛卡尔组合；混合流量、慢消费者和源故障分别测试。Image/cloud/tensor 只测 JSON 形状和大小，不验证原始媒体 ABI、Vision 处理、GPU 缓冲或数 MiB 二进制传输。较大的语义内容在部件渲染前显式摘要，但传输完整性仍校验完整 fixture 数据及 padding。EOS pool 到 EI 的 Apply 准入最多允许 32,768 字节样本；协商的 EI owner 输入帧上限为另一条独立的 1 MiB 边界。传输上限较大不代表可导出更大的 pool 样本。

矩阵中的 `mixed-heavy` 当前暴露了生产 canonical output 的复制配额限制。JSON 读取需要为编码样本及三倍解码边界预留空间；解码边界为 `128 * structural_tokens + encoded_bytes + 8192`，结构标点只统计引号字符串之外的内容。Fixture 根据完整 JSON 边界计算 authored resource grant。独立的 canonical `@host` grant 仍为 `6 * max_sample_bytes + 65536`；即使编码大小满足 pool 限制，密集 detection/cloud 数组仍可能超出该配额。本次不修改该生产策略。严格 expected-failure 的 EOS 回归要求密集 JSON 自动交付这一预期行为，并精确记录阻塞原因；普通密集数组 resource read 必须通过。运行器保留各次失败并继续独立 case，只要存在失败便以状态 1 退出。因此完整矩阵当前会报告阻塞 case，不宣称全部通过。

原始 JSONL receipt 保留源/接收/准入/渲染/编译的单调时间戳、序号和消费者身份、完整数据/padding 哈希、渲染大小及摘要标记。源 UTC 来自 fixture 的 realtime 时间戳；本机耗时使用同一主机单调时钟域。源到接收包含硬件回调、writer、pool、export 和传输耗时，并未对 EOS 内部各段分别打点。后续区间包含时间戳之间的 fixture 工作。上下文延迟只统计显式编译的 receipt；渲染延迟覆盖已交付样本。

接收窗口计数及延迟汇总不含预热；全程源计数和完整 receipt 记账包含预热及排空，不能用一个窗口的交付数除以另一个窗口的 offer 数。报告提供跳号/合并、重复/乱序、逐流速率与公平性、采样进程树 CPU/RSS/FD、Stop 和清理信息。RSS 会重复累计共享页，采样可能遗漏短命进程工作；未插桩分配次数或内部复制次数。有限证据保留不能证明生产长期恒定内存。

将 `invocation.json`、`environment.json`、逐 case 的 `report.json`、原始 receipt、源报告、包 fixture、图投影及进程日志一起保存在被忽略的 `data/test/<run-id>/`。环境记录包含可执行文件和 fixture 源码哈希。运行器将运行时证据复制到每个 case 的 `runtime/`，因此 receipt 和故障信息不依赖临时 socket 路径仍可访问。正确性要求完整性、有序身份及已证实的清理；交付速率和延迟是测量结果，不新增未经证实的性能阈值。

可选的已安装 MuJoCo 包验证单独运行，并显式指定本地路径：

```sh
MUJOCO_BENCH_PACKAGE=/absolute/path/to/installed/mujoco-package
MUJOCO_BENCH_CONFIG=/absolute/path/to/local/mujoco-config.toml
PYTHONPATH="$PWD/ei:$PWD" ei/.venv/bin/python -m tests.benchmarks.mujoco_fixture --package-root "$MUJOCO_BENCH_PACKAGE" --config "$MUJOCO_BENCH_CONFIG" --bin-dir "$PWD/target/release" --output data/test/eos-ei-mujoco --seconds 5
```

辅助程序只读取已安装包及配置，不安装或修改它们，并在独立临时运行目录启动其服务。保留源 simulation 时间戳，只报告 EI 接收到上下文完成的延迟；不能将仿真时间与主机单调时钟相减。由于没有源墙钟新鲜度信息，上下文新鲜度使用明确标注的 EI 接收 UTC。该验证证据与确定性数据源矩阵分开保留。

### 现有 demo 的内置上下文绑定

`demo_context.py` 从 `tests/fixtures/graph/mock-control.nodes.json` 原样选择 `ei/cognition/context/part` 和 `ei/cognition/context/compiler` 声明，保留设置及已编写的 `part.section → compiler.section` 绑定。它在独立进程启动生产 EI owner，通过 `/v1/node-input` 提供带来源的状态及操作员目标，并验证编译上下文包含当前状态、源时间戳和序号。只投影这两个节点，不执行模型或执行器。临时 owner 投影仅保存在被忽略的证据目录，不编写额外保存图。

```sh
PYTHONPATH="$PWD/ei:$PWD" ei/.venv/bin/python -m pytest ei/tests/benchmarks/test_demo_context.py -q
PYTHONPATH="$PWD/ei:$PWD" ei/.venv/bin/python -m tests.benchmarks.demo_context --items 12 --interval-ms 20 --output data/test/eos-ei-demo-context
```

该有界检查最多允许 16 个请求，保留 demo 编译器的默认请求预算。报告调用方观察到的部件输入及编译 HTTP 往返耗时，以及跨状态/目标/编译请求的状态到上下文验证完成耗时。计时包含请求构造、socket 交换、校验、路由及响应处理；编译区间还包含语义输出验证。保留第一次冷调用，不进行预热，也不宣称吞吐能力。报告记录 demo 文件 SHA-256、原始节点声明、绑定证据、原始输出、环境/源码哈希、成功 Stop、Stop 后拒绝，并确认 demo 文件未改变。该检查直接执行现有 demo 的内置本地上下文路由；EOS 到这些内置节点的交付仍受已记录的载体及 owner 路由缺口阻塞，不属于本检查已验证的能力。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [贡献指南][doc:contributing]
<!-- doc-reading:end -->

<!-- doc-links:start -->
[doc:contributing]: <../../../docs_cn/contributing_cn.md>
[doc:design.ei.runtime.bridge.cpu-owner-data-lane]: <../../../docs_cn/specs/core/ei/bridge_cn.md#doc-design-ei-runtime-bridge-cpu-owner-data-lane>
[doc:ei.tests.benchmarks:en]: <README.md>
[doc:project]: <../../../README_cn.md>
[doc:testing]: <../../../docs_cn/testing_cn.md>
<!-- doc-links:end -->
