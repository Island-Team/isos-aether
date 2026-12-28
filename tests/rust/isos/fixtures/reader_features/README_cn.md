# 读取器特性用例

[English][doc:crates.isos.tests.fixtures.reader-features:en] | [API][doc:interfaces] > 读取器特性用例

这些用例定义 IsOS 管理器如何根据读取器声明的图格式与注册类型进行准入。

`cases.json` 描述图格式 `0.2.0` 的 IsOS 读取器准入。选定的 EOS 读取器和 EI setup 声明精确的图版本及注册类型数组。EI runtime 是与图无关的进程。拒绝操作保留已保存的图字节和活动子进程。

公开行为以[软件包验证契约][doc:sdk.package.verified-package-admission]为准。

<!-- doc-links:start -->
[doc:crates.isos.tests.fixtures.reader-features:en]: <README.md>
[doc:interfaces]: <../../../../../docs_cn/api_cn.mdx>
[doc:sdk.package.verified-package-admission]: <../../../../../docs_cn/api/server/package-admission_cn.mdx#doc-sdk-package-verified-package-admission>
<!-- doc-links:end -->
