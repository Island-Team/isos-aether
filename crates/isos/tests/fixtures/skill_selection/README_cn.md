# IsOS 技能选择用例

[English][doc:crates.isos.tests.fixtures.skill-selection:en] · [软件包契约][doc:sdk.package.generic-process-contribution] · [Rust 技能契约][doc:sdk.eos.rust-skill-executable-contract]

当前选择使用格式为 `0.2.0`、仅包含 `isos` core 的已保存图，以及类型为 `isos.process.component@v0.2` 的 EOS 进程节点。节点的 `settings.skill_executables` 精确固定已验证的 `kind:"skill"` 软件包和 `.skill` 路径。IsOS 将与修订绑定的私有选择写入生成清单，并仅将路径传给 EOS。EOS 验证并暂存每个可执行文件后才发布目录。

[`cases.json`](cases.json)、[`preflight_cases.json`](preflight_cases.json) 和 [`retirement_cases.json`](retirement_cases.json) 描述图、软件包、探测及 Stop 的结果。JSON 示例中的摘要和路径是合成值；运行时测试生成真实收据和私有文件。校验脚本检查用例表与示例：

```sh
python3 crates/isos/tests/fixtures/skill_selection/check_cases.py
python3 crates/isos/tests/fixtures/skill_selection/preflight_cases.py
```

所有者测试覆盖修订绑定的生成、软件包变更拒绝、仅向 EOS 传递选择、候选预检及已确认 Stop。`eos/core/runtime/tests/` 中的工作进程和目录测试覆盖已验证暂存与有界生命周期。将完整集成回放输出和准确的二进制修订记录到忽略的 `data/test/<run-id>/`。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [贡献指南][doc:contributing]
<!-- doc-reading:end -->

<!-- doc-links:start -->
[doc:contributing]: <../../../../../docs_cn/contributing_cn.md>
[doc:crates.isos.tests.fixtures.skill-selection:en]: <README.md>
[doc:project]: <../../../../../README_cn.md>
[doc:sdk.eos.rust-skill-executable-contract]: <../../../../../docs_cn/specs/core/eos/node-sdk_cn.md#doc-sdk-eos-rust-skill-executable-contract>
[doc:sdk.package.generic-process-contribution]: <../../../../../docs_cn/api/package/contributions_cn.md#doc-sdk-package-generic-process-contribution>
<!-- doc-links:end -->
