# 按执行路径开发节点

[English][doc:develop.node-execution:en] | [贡献指南][doc:contributing] > 按执行路径开发节点

从一份[节点声明][doc:sdk.node]开始，在源码构建和已安装发行版中通过相同的保存图流程验证。声明定义设置、类型化端口及实现。所属运行时解析配置档、构造节点并确认 Stop。

| 开发目标 | 开发指南 | 操作方如何获取 |
| --- | --- | --- |
| 编入 IsOS 或 EOS 的 Rust 节点 | [IsOS SDK][doc:sdk.isos]、[EOS SDK][doc:sdk.eos] | 包含编译声明及生成注册表的产品构建 |
| EI 直接执行的 Python 节点 | [EI 编写 SDK][doc:sdk.ei.authoring] | 包含已注册 Python 节点的产品构建 |
| 外部原生库 | [原生插件 C ABI][doc:sdk.native] | 已验证的软件包及公布精确所属方 ABI 的发行版 |
| 受管外部工作进程或设备服务 | [EI 工作进程 SDK][doc:sdk.ei.worker]、[软件包贡献][doc:sdk.package] | 已验证的软件包及支持所声明协议的发行版 |

内置节点发现机制在构建时根据 SDK 声明生成注册表。每个工厂都编译到执行它的归属方。外部软件包使用表中已发布的归属方接口。

开发服务器拥有的 UI 节点时，添加 Rust 声明并通过受支持的工作台组件提交类型化输入事件。通过实际服务器验证按钮点击或输入提交、无效数据、过期运行及修订与 Stop。产品构建包含相同配置档及组件代码。

开发软件包时，先按[脚手架源码契约][doc:sdk.package.scaffolds]准备源码，再通过所属运行时[验收精确归档][doc:sdk.package.qualification]。隐藏源码检出后运行已安装产品，并记录产品版本、软件包摘要、图修订、类型化结果及 Stop 结果。

<!-- doc-links:start -->
[doc:contributing]: <../contributing_cn.md>
[doc:develop.node-execution:en]: <../../docs/develop/node-execution.md>
[doc:sdk.ei.authoring]: <../specs/core/ei/node-sdk_cn.md>
[doc:sdk.ei.worker]: <../specs/core/ei/worker_cn.md>
[doc:sdk.eos]: <../specs/core/eos/node-sdk_cn.md>
[doc:sdk.isos]: <../specs/core/isos/node-sdk_cn.md>
[doc:sdk.native]: <../api/node/native_cn.md>
[doc:sdk.node]: <../api_cn.md#doc-api-nodes>
[doc:sdk.package]: <../api_cn.md#doc-api-packages>
[doc:sdk.package.qualification]: <../api/package/qualification_cn.md>
[doc:sdk.package.scaffolds]: <../api/package/scaffolds_cn.md>
<!-- doc-links:end -->
