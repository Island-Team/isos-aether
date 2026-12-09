# P01 冻结验证用例

[English][doc:crates.isos.tests.fixtures.package-verification:en]

这些设计夹具支持 [IsOS 验证契约][doc:sdk.package.verified-package-admission]。cases.json 固定精确引用、操作、变更、分类以及图／进程不变量。实现测试构建器在全新 ISOS_HOME 下创建最小可执行文件、资源描述、产物和按真实内容计算哈希的 schema 0.2.1 发行版，不接受占位摘要。每个反例先创建有效安装包，再修改一个字节、权限、链接或身份。标记为 recheck 的用例除软件包 API 外，还经过 Apply 和 Run。

每次失败都应确认软件包存储没有部分发布，保存图字节／修订、活动修订与子进程 PID 不变，响应和日志脱敏且不包含源码路径或原始 stderr。成功时确认收据 schema 为 2，发行版、载荷及 sidecar 摘要精确匹配，元数据仅归所属方，sidecar 被精确锁定，且部署未被激活。图未引用的其他已安装包即使损坏，也不能影响该图。设备语义由所属核心校验，IsOS 检查声明路径与字节。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [软件包编写与注册契约][doc:sdk.package]
<!-- doc-reading:end -->

<!-- doc-links:start -->
[doc:crates.isos.tests.fixtures.package-verification:en]: <README.md>
[doc:project]: <../../../../../README_cn.md>
[doc:sdk.package]: <../../../../../docs_cn/api_cn.md#doc-api-packages>
[doc:sdk.package.verified-package-admission]: <../../../../../docs_cn/api/server/package-admission_cn.md#doc-sdk-package-verified-package-admission>
<!-- doc-links:end -->
