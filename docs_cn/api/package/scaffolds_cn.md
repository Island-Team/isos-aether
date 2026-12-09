# 软件包脚手架

[English][doc:sdk.package.scaffolds:en] · [软件包概览][doc:sdk.package]

创建并自定义软件包脚手架，包括检查器和发行元数据。

[验证并发布候选版本][doc:sdk.package.qualification]

## 为脚手架添加检查器

1. 使用 `--with-check` 创建脚手架。
2. 使用 Python 时先准备随包运行时，然后构建并验证归档。
3. 登记开发槽位并执行配置 Check。

传入 `--with-check`，为所选脚手架语言生成可编辑的配置表单、TOML 模板和检查器。以下示例构建 C++ 检查器及节点，验证归档后检查开发槽位。

```sh
isos pkg new vendor/camera --language cpp --with-check
isos pkg build --source camera --output camera/dist
isos pkg verify camera/dist/release.json camera/dist/payload.tar.gz
isos pkg add-path ./camera --allow-source-build
isos pkg config check vendor/camera@source
```

在 `config/descriptor.json` 中定义表单，在 `config/package.toml` 中填写初始值。构建器使用已声明的默认值填充 TOML 中已有节内缺失的字段，显式值优先。脚手架示例接受 1280 像素，并拒绝虽在范围内但不能被 32 整除的 1000 像素。Rust 和 C++ 版本在构建主机上编译自包含的原生可执行文件。生成的 Python 检查器使用随包提供的 SDK 辅助函数。[EI 编写指南][doc:sdk.ei.authoring]说明如何在构建时通过随包 SDK 或显式解释器导出节点声明。

**准备 Python 检查器运行时。** 在使用 glibc 的 Linux 上，从脚手架检出目录运行此命令，使用可信的本地 CPython 3.12。准备过程会运行所选解释器，将解释器二进制文件、ELF 加载器和所需共享库复制到新目录，并将纯 Python 标准库写入不压缩的 ZIP。此过程可离线执行。

```sh
isos pkg new vendor/camera --language python --with-check
cd camera
isos pkg prepare-checker-runtime
isos pkg build --source . --output dist
isos pkg verify dist/release.json dist/payload.tar.gz
isos pkg add-path . --allow-source-build
isos pkg config check vendor/camera@source
```

默认从 `PATH` 查找 `python3.12`，并在当前目录创建 `checker-runtime/`。使用 `--python PATH` 可选择其他可信的本地安装，使用 `--output PATH` 可指定其他尚不存在的目标目录。让 `package_config.checker.runtime` 指向该目录相对于检出目录的路径。`pkg build` 会将检查器和运行时文件的摘要封存到归档元数据中。Check 在管理器的沙箱中运行随包提供的解释器。在目标架构上准备运行时，并在分发前于目标 Linux 环境中验证已安装归档。

**复用 Python 检查器运行时套件。** 导入适合 Linux x86_64 或 aarch64 构建主机的本地归档。请使用可信的可执行代码发布者提供的 SHA-256。此命令无需主机 Python 解释器或网络连接。

若 IsOS 发行版包含检查器套件，请选择适合构建主机的运行时归档 `isos-checker-kit-VERSION-linux-ARCH.tar.gz`。使用对应的校验和，并将匹配的来源清单与源码归档随构建输入一并保留。

```sh
isos pkg prepare-checker-runtime --kit /absolute/checker-kit.tar.gz \
  --sha256 "$KIT_SHA256"
```

套件是 gzip 压缩的 TAR 归档，包含一个 `runtime/` 目录，布局与本地准备一致。常规文件包括 `bin/python3.12`、`lib/loader.so` 和 `lib/python312.zip`。导入程序核对归档摘要、布局、文件限制以及解释器和加载器的架构，随后写入新的输出目录。导入期间不运行套件中的可执行文件。软件包构建与沙箱 Check 使用同一套接口读取导入目录或本地准备的目录。

若要为选定的目标架构准备私有套件，可用普通 TAR 文件和目录条目打包本地准备的运行时。共享摘要，并在该平台验证已安装的检查器。

```sh
kit_stage=$(mktemp -d)
isos pkg prepare-checker-runtime --output "$kit_stage/runtime"
tar --format=ustar -C "$kit_stage" -czf checker-kit.tar.gz runtime
sha256sum checker-kit.tar.gz
```

**自定义现有检出。** 在 `isos-package.toml` 中添加 `[package_config]` 表，填写相对于软件包的 `descriptor` 和 `template` 路径。源描述符使用架构 `0.1.0` 定义表单，可用于没有检查器或节点目标的软件包。要编译并打包检查器，添加包含 `language` 和 `target` 的 `[package_config.checker]`。Rust 使用 Cargo 二进制目标，C++ 使用相对源文件路径，Python 使用相对脚本路径。Python 还需要相对软件包的 `runtime` 目录。若检查器需要编译后的 CPython 扩展模块，请按上文配置契约中的 Python 检查器布局自行准备运行时。可在 `package_config.checker.inputs` 中声明文件输入，使用检查器契约中的 `id`、`section` 和 `field` 字段。构建器暂存这些工件，验证配置，并填入摘要及适用的发行描述符版本。若已有生成精确发行描述符和归档的流程，可使用自定义 `build.sh`。

## 为脚手架添加公开发行元数据

面向软件包中心的 Rust、Python 或 C++ 软件包应在 `package.source_url` 填写 HTTPS GitHub 仓库地址，并声明描述及许可证。公开源码构建从 Git 检出根目录读取提交标识。此片段为现有 `[package]` 表添加元数据，并设置可选的产品版本范围。

```toml
[package]
id = "vendor/camera"
version = "0.2.0"
uuid = "16ecf74b-ff53-4eb3-a849-1f49b2ead970"
kind = "component"
description = "Camera sample processing"
license = "Apache-2.0"
source_url = "https://github.com/vendor/camera"

[compatibility]
isos_min_inclusive = "0.2.3"
isos_max_exclusive = "0.3.0"
```

保留自己脚手架生成的 UUID 和节点目标。`kind` 默认为 `component`。软件包中心接受不超过 1,000 个 UTF-8 字节的非空描述和不超过 128 个字节的非空许可证。IsOS 从仓库与精确的 `v<version>` 标签派生发行 URL 和 `payload.tar.gz` 下载 URL。`--version` 为两个 URL 指定同一版本。公开软件包默认兼容范围从构建器当前的 IsOS 版本开始，到下一个次版本之前。Python 软件包会在显式声明的能力之外保留必需的 EI 工作进程能力。

仅本地使用的脚手架构建可省略 `source_url`。占位下载 URL 可用于显式提供资产的本地归档验证和安装。公开元数据使清单可用于受检查的发行。上述干净源码、不可变标签、回放与资格门槛仍然适用。

## 在脚手架中锁定依赖

在 `isos-package.toml` 中为 Rust、Python 或 C++ 软件包添加精确依赖。带 UUID 的锁定使用经验证、已安装的依赖发行版所记录的 UUID，或可信[软件包中心][doc:packages]证明的 UUID。

```toml
[[dependencies]]
id = "vendor/imaging"
version = "1.1.0"
uuid = "18c78aec-ab04-4f05-a6b7-b5f193613f1a"
```

新的 `pkg build` 输出使用清单 schema `0.2.4`，包括没有依赖的软件包。每个声明的依赖必须包含已验证的 `uuid`。

如需从已配置的 Center 写入 UUID 依赖，请在软件包检出目录运行：

```sh
isos pkg dep add vendor/imaging --version 1.1.0 --center lab
```

使用 `--source` 可选择其他检出目录。命令从选定 Center 未过期且通过验证的索引中查找精确发行版，将名称、版本及 UUID 写入 `isos-package.toml`，也可使用完整 UUID 查找。已有相同声明时保留原文。要变更冲突的依赖或迁移旧依赖列表，请编辑现有声明并通过同一 Center 核对 UUID。此命令只编辑清单。索引刷新与安装见[软件包操作][doc:packages]。

编写依赖时，可以用[签名包名历史][doc:packages]中的别名查找有发布证明的精确发行版。命令记录发行版的原始 ID。对于已使用别名锁定的相同 UUID 和版本，可使用别名或原始 ID 再次运行命令来规范化名称。所选签名索引必须能证明该别名，命令只编辑现有依赖的 ID 字符串。

## 为本地 Rust 工作进程生成脚手架

脚手架创建一个 Rust IsOS UI 工作进程。使用预构建版本及兼容的 Cargo 和 Rust 工具链时，默认选用已安装的 SDK，使用随产品交付的依赖源码与锁文件离线构建。可传入 `--sdk-source /absolute/isos/crates/isos-node-sdk` 选用兼容的开发检出。打包后的程序经所属核心的工作进程接口运行。类型化端口和生命周期见 [IsOS SDK][doc:sdk.isos]。

```sh
isos pkg new vendor/scale --language rust
isos pkg build --source scale --output scale/dist
isos pkg verify scale/dist/release.json scale/dist/payload.tar.gz
isos pkg add-path ./scale --allow-source-build
```

`pkg new` 要求全新的输出目录，默认使用包名最后一段。命令写入 `isos-package.toml`、Cargo 软件包、节点封装与 `build.sh` 适配脚本。源码 UUID 只生成一次，并限定示例载荷 ID 的作用域。

`pkg build` 编译指定二进制程序并运行其 SDK `export` 模式，把导出的节点与类型清单转换为发行清单输入，写入主机归档与 `release.json`。可以在单独的 `[[nodes]]` 条目中指定其他 Rust Cargo 二进制程序。每个目标导出一种唯一节点类型。相同的数据类型描述符共享，精确 ID 对应的描述符发生冲突时构建失败。单一目标使用 `bin/node`。多个目标在归档中使用 `bin/<target>`，每个节点都有一个经验证的进程绑定。已有输出产物会使构建被拒绝。生成的 `build.sh` 通过 PATH 调用 `isos`，也可使用 `ISOS_CLI` 指定可执行文件，例如尚未安装的开发二进制程序。脚手架生成带占位资产 URL 的本地产物。Python 软件包模板见 [EI 节点开发][doc:sdk.ei.authoring.node-authoring]。公开发布依照下述发行与资格规则。

## 为 C++ EOS 软件节点生成脚手架

C++ 脚手架包含[原生 v1 头文件及封装][doc:sdk.native]、CMake 目标和同步计数节点示例。在 Linux 上使用 CMake 3.18 或更新版本及 C++17 编译器构建。原生插件必须匹配 EOS 宿主的体系结构和 C++ 运行库。

```sh
isos pkg new vendor/counter --language cpp
isos pkg build --source counter --output counter/dist
isos pkg verify counter/dist/release.json counter/dist/payload.tar.gz
isos pkg add-path ./counter --allow-source-build
```

指定的 CMake SDK 目标将声明编译为清单导出程序与原生插件。构建器将插件放入 `lib/<target>.so`，并根据清单与实际构建字节生成节点声明、精确 ABI 和库摘要。构建期清单程序不进入安装归档。用 `isos_add_eos_node(target source)` 及相应的 `[[nodes]]` 条目添加 C++ 目标。目标名称在同一个软件包内须唯一。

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
  - [最小原生发行示例](native-example_cn.md)
  - [源码构建与检查发布](qualification_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:packages]: <../../start/cli/packages_cn.md>
[doc:project]: <../../../README_cn.md>
[doc:sdk.ei.authoring]: <../../specs/core/ei/node-sdk_cn.md>
[doc:sdk.ei.authoring.node-authoring]: <../../specs/core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-node-authoring>
[doc:sdk.isos]: <../../specs/core/isos/node-sdk_cn.md>
[doc:sdk.native]: <../node/native_cn.md>
[doc:sdk.package]: <../package_cn.md>
[doc:sdk.package.qualification]: <qualification_cn.md>
[doc:sdk.package.scaffolds:en]: <../../../docs/api/package/scaffolds.md>
<!-- doc-links:end -->
