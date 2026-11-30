# 软件包准入设计

[核心概览][doc:design.isos] · [软件包契约][doc:sdk.package] · [操作流程][doc:packages]

## 图准入与运行时选择

图准入复查精确包版本、回执、发布及载荷摘要、类型侧文件、资源 ID、归属方和生命周期能力。Apply 对所选包配置及外部要求计算指纹。Run 在启动验证入口前复查这些输入。卸载检查已登记 profile 选择、已应用部署图和活动使用；无法完整检查引用时拒绝。不扫描任意未应用图池草稿。

包名及程序文件名不选择特殊运行时代码。贡献声明选择通用归属路径。IsOS 拥有验证和直接子进程，EI 与 EOS 重新验证自己的语义贡献。有效包不会授予执行器权限：EOS Dispatcher 仍决定命令准入。

## Profile 选择与共享存储

启动 profile 在隔离 home 中保存图绑定与精确软件包选择。共享存储按软件包 ID 和版本保留发行包；运行时目录只接受 profile 选中版本。同一 ID 的多版本冲突在图汇总和部署准入时拒绝。Apply 对选择计算指纹；Run 前复查，选择变化要求停止并重新 Apply。多包同步先验证所有必需版本，再提交 profile 选择；失败保留旧选择，已验证下载可继续缓存。

共享存储的写入及卸载使用存储级锁协调。卸载检查所有登记 home 的 profile 选择及部署状态。profile 不是另一份产品程序；图的产品范围和软件包清单兼容性分别与当前构建检查。操作命令与目录默认值由[软件包指南][doc:packages.profiles]定义。

## 更新与兼容限制

更新发现从每个已验证包 ID 的最高已安装稳定版本开始，仅探测连续获批补丁版，遇到首个缺失版本或达到 32 次请求即停止。有界发现快照不能授权安装：upgrade 复查已安装清单并重新获取精确发布，使用相同的资产绑定同意及安装验证器。新版本并排存储，图版本和活动工作进程不变。

支持映射报告独立版本化的产品及契约身份。当前清单准入使用该映射，图及归属方验证仍使用各自验证器。精确依赖闭包在批准前解析，并在运行时验证。版本范围依赖求解、图／包事务、离线信任缓存和签名注册表信任根尚未实现。更广泛准入整合、可移植主机选择及注册表信任门槛属于[目标架构][doc:system.overview.isos]。

公开元数据和资产不得包含硬件身份、凭据、标定及现场证据。私有源码仓库本身不是软件包注册表。历史资格记录与复现命令见[验证记录][doc:versions]。

[English][doc:design.isos.pkg:en]

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [IsOS 管理器设计][doc:design.isos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：core/isos</summary>

浏览本目录的文档及下级目录。

- [上级目录](../README_cn.md)
- 同级文档：
  - [IsOS 管理器设计](README_cn.md)
  - [日志聚合设计](logger_cn.md)
  - [模型控制仿真机器人](robot_cn.md)
  - [IsOS 运行时设计](runtime_cn.md)
  - [IsOS 节点 SDK 运行时](sdk_cn.md)
- 下级目录：
  - [ui/](ui/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.isos]: <README_cn.md>
[doc:design.isos.pkg:en]: <../../../docs/core/isos/pkg.md>
[doc:packages]: <../../package_cn.md>
[doc:packages.profiles]: <../../package_cn.md#doc-packages-profiles>
[doc:project]: <../../../README_cn.md>
[doc:sdk.package]: <../../api/sdk/package_cn.md>
[doc:system.overview.isos]: <../../architecture_cn.md#doc-system-overview-isos>
[doc:versions]: <../../changelog_cn.md>
<!-- doc-links:end -->
