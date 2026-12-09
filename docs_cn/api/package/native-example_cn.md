# 最小原生发行示例

[English][doc:sdk.package.native-example:en] · [软件包概览][doc:sdk.package]

查看最小原生贡献所需的文件和图条目。

<a id="minimal-native-release-example"></a><a id="doc-sdk-package-minimal-native-release-example"></a>

最小原生贡献需要一个库、一份类型声明和发行清单。下例遵循 [`release.rs`](../../../crates/isos/src/domain/registry/release.rs) 中的 EI 原生发行验证夹具，刻意不声明端口，以展示注册和生命周期而不声称支持图数据路由。仓库的 [`demo_stage.c`](../../../ei/native/demo_stage.c) 提供可改写的最小 v1 生命周期实现。

```text
payload/
└── lib/
    └── custom.so
release.json
```

为选中的核心编译相同 Linux 架构的库：

```sh
mkdir -p payload/lib
cc -shared -fPIC -I contract/node ei/native/demo_stage.c -o payload/lib/custom.so
sha256sum payload/lib/custom.so
```

此命令以仓库检出作为源码参考；独立软件包可保存公开头文件并编写自己的实现。库导出 `isos_node_v1`；`create` 接收准入配置，`start` 进入就绪状态，`health` 报告状态，`stop` 必须在销毁前停止所有活动。本类型没有端口，因此不会使用示例的回显回调。

```json
{
  "contract": "isos.package@v1",
  "schema_version": "0.2.2",
  "id": "vendor/custom",
  "kind": "component",
  "version": "1.0.0",
  "source_commit": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "node_contributions": {
    "libraries": [{"path": "lib/custom.so", "sha256": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"}],
    "node_types": [{"id": "ei.cognition.custom.filter@v0.2", "core": "ei", "layer": "cognition", "group": "custom", "kind": "software", "description": "Community filter lifecycle example", "lifecycle": "internal", "capabilities": [], "settings": [], "inputs": [], "outputs": [], "implementation": {"kind": "native_plugin", "abi": "isos_node_v1", "library": "lib/custom.so"}}]
  },
  "assets": [{"os": "linux", "arch": "x86_64", "url": "https://github.com/vendor/custom/releases/download/v1.0.0/custom.tar.gz", "size_bytes": 1, "sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"}]
}
```

将示例提交和摘要替换为真实源码提交与编译产物摘要。发行清单即使用于本地链接，也必须至少声明一个匹配宿主的资源。将示例 URL、大小和归档摘要替换为真实发行元数据，并按目标架构填写，而不是固定假设 `x86_64`。按[软件包操作][doc:packages]中的 CLI 清单/载荷选项链接或安装验证后的发行版。本地库变化后需要重新链接，直接编辑已链接载荷不会授权新字节。

验证后，在已有图的 `nodes` 映射中加入下列条目，并保留必需的机器人和 EOS 实例外层结构：

```json
{
  "ei/cognition/custom/filter": {
    "node_type": "ei.cognition.custom.filter@v0.2",
    "label": "Custom filter",
    "package": {
      "id": "vendor/custom",
      "version": "1.0.0"
    }
  }
}
```

这是 `nodes` 片段，不是完整图。映射键就是实例身份，不要再写冗余 `id`。软件包固定版本精确选择声明的发行版。IsOS 在准入前检查 EI 读取器、库字节、实现支持、位置和设置。完整结构与迁移规则见[节点配置][doc:sdk.node.node-profile-in-the-saved-graph]。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [软件包编写与注册契约][doc:sdk.package]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：api/package</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [开发外部软件包](authoring_cn.md)
  - [软件包载荷绑定](bindings_cn.md)
  - [软件包配置与检查器](configuration_cn.md)
  - [软件包贡献](contributions_cn.md)
  - [软件包发行清单](manifest_cn.md)
  - [源码构建与检查发布](qualification_cn.md)
  - [软件包脚手架](scaffolds_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:packages]: <../../start/cli/packages_cn.md>
[doc:project]: <../../../README_cn.md>
[doc:sdk.node.node-profile-in-the-saved-graph]: <../node_cn.md#doc-sdk-node-node-profile-in-the-saved-graph>
[doc:sdk.package]: <../package_cn.md>
[doc:sdk.package.native-example:en]: <../../../docs/api/package/native-example.md>
<!-- doc-links:end -->
