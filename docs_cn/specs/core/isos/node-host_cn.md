<a id="isos-节点-sdk-运行时"></a>

# 内置节点发现与 UI 事件托管

[English][doc:design.isos.sdk:en] | [图部署与进程监督][doc:design.isos] > 内置节点发现与 UI 事件托管

IsOS 从 `crates/isos-builtin-nodes/<layer>/<group>/<node>.rs` 构建仓库内置 Rust 节点声明。编译后的注册表包含类型声明及构造函数。对 UI 事件节点，发现步骤还注册叶模块的事件绑定和回调。同一次构建也包含按声明的展示元数据渲染这些节点的工作台组件。

## 选择并调用节点

服务器从已应用配置档解析精确节点路径，并校验活动运行与保存图修订。注册表选择内置类型、校验生效设置并调用已注册的 Rust 处理函数。处理函数产生已声明输出的值。在归属方路由前校验模式和字节上限。

按钮将准入的激活转换为类型化输出，文本输入节点产生带归属的操作员提交。管理器在请求与回复中保留事件身份。过期或已停止的运行关闭事件投递。接收方实施自己的路由及准入规则。编写流程见 [UI SDK][doc:sdk.isos]，校验及 HTTP 行为见[服务器契约][doc:interfaces.server.isos]。

源码版和安装版交付相同的编译注册表及组件映射。构建发现读取可信仓库声明，外部软件包声明通过已准入的 EI 或 EOS 接口解析。

<!-- doc-links:start -->
[doc:design.isos]: <../isos_cn.md>
[doc:design.isos.sdk:en]: <../../../../docs/specs/core/isos/node-host.md>
[doc:interfaces.server.isos]: <../../../api/server/isos_cn.md>
[doc:sdk.isos]: <node-sdk_cn.md>
<!-- doc-links:end -->
