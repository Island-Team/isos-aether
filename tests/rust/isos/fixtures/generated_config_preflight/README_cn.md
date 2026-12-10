# P04 生成配置夹具

[English][doc:crates.isos.tests.fixtures.generated-config-preflight:en] | [贡献指南][doc:contributing] > P04 生成配置夹具

这些用例说明预检如何识别无效的生成配置并指出需要处理的阶段。

[IsOS 实例契约][doc:sdk.node.saved-node-instance]拥有此模式。cases.json 定义 generated_config_preflight_cli.py 在全新 ISOS_HOME 和仅含一个 isos 核心的 0.2.0 图上检查的诊断码、阶段、路径与恢复状态。

回放选择已安装 EI 组件和工厂默认目录，渲染托管覆盖配置并检查选定代次与清单。重复 Apply 必须保持字节一致，修改选定输入必须生成新的不可变代次。默认值无效、路径逃逸、归属方输出被拒绝、软件包收据改变、生成文件被篡改、选择过期及子进程密钥缺失，都应在进程替换前失败。Run 与 Restart 被拒绝时保留活动部署。

回放还在选择映射、必需标记和图发布边界检查事务恢复，并以实际观测的保存字节修订选择完整代次。检查私有目录及文件权限、清单排序、生成哈希稳定性，以及图、清单、日志和 API 错误均不包含密钥。完整输出保存在被忽略的 data/test/&lt;run-id&gt;/。

<!-- doc-links:start -->
[doc:contributing]: <../../../../../docs_cn/contributing_cn.md>
[doc:crates.isos.tests.fixtures.generated-config-preflight:en]: <README.md>
[doc:sdk.node.saved-node-instance]: <../../../../../docs_cn/api/node/saved-instances_cn.md#doc-sdk-node-saved-node-instance>
<!-- doc-links:end -->
