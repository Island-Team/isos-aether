# 软件包脚手架

[English][doc:sdk.package.scaffolds:en] | [API][doc:interfaces] > 软件包脚手架

运行 `isos pkg new` 可创建外部服务目录、软件包源码清单、启动声明和示例配置。

## 创建软件包

在希望放置软件包目录的位置运行 `isos pkg new`。默认使用软件包 ID 的最后一段，在终端当前目录下新建子目录。例如，`vendor/camera` 创建 `./camera/`。使用 `--output PATH` 可指定其他新目录。相对路径以终端当前目录为基准，目标的父目录须已存在。

```sh
isos pkg new vendor/camera
isos pkg new vendor/camera --output ./camera-dev
```

### 默认外部服务目录

`launch.json` 为 EOS 相机设备节点声明受管理的外部服务。它将专用套接字路径作为首个参数，并通过 `CAMERA_DEVICE_ID` 传递配置的设备 ID。开发配置位于 `config/package.toml` 的 `[services.camera]` 段。请将可执行文件放在 `bin/service`。

```text
camera/
├── .gitignore
├── bin/
├── config/
│   ├── descriptor.json
│   └── package.toml
├── isos-package.toml
└── launch.json
```

### 构建、应用和启动

| 角色 | 接口和职责 |
| --- | --- |
| [构建器][doc:system.overview.builder] | 将可执行文件放在 `bin/service`，然后运行 `isos pkg build --source . --output dist`。构建器读取 `isos-package.toml`，将可执行文件、配置和服务声明打包，生成 `payload.tar.gz` 和 `release.json`。 |
| [应用器][doc:system.overview.applier] | 安装归档，用 `isos pkg configure vendor/camera@0.2.0` 保存部署配置。在 EOS 相机节点及兼容的服务适配器上选择精确版本。将 `service_instance` 设为 `camera`，使图中的设备 ID 与配置一致。运行 `isos graph check <name>` 和 `isos apply <name>`，校验并记录服务选择。 |
| [启动器][doc:system.overview.launcher] | Apply 后，`isos run` 启动已验证的服务并检查健康状态，随后由 EOS 准入路由。管理器为这次运行管理可执行文件、参数及套接字交接，并监督子进程直至 Stop。 |

### Python 和 Rust 服务示例

任选一个作为起点。两个示例均演示打包服务的就绪握手。将服务用于实际相机路由前，请实现 [EOS 服务接口][doc:interfaces.server.eos.eos-package-node-contributions] 中相机所需的操作。

**Python。** 将代码保存为 `bin/service`，运行 `chmod +x bin/service`。目标主机需要 Python 3。

```python
#!/usr/bin/env python3
import json
import os
import socket
import struct
import sys

device = os.environ["CAMERA_DEVICE_ID"]
generation = os.environ["ISOS_PACKAGE_GENERATION"]

with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as listener:
    listener.bind(sys.argv[1])
    listener.listen()
    while True:
        connection, _ = listener.accept()
        with connection, connection.makefile("rb") as request_stream:
            connection.settimeout(2)
            try:
                size, payload_size = struct.unpack("<II", request_stream.read(8))
                if not 1 <= size <= 65536 or payload_size:
                    continue
                request = json.loads(request_stream.read(size))
                accepted = (
                    request.get("version") == "2.0.0"
                    and request.get("op") == "health"
                    and request.get("node") == device
                    and request.get("generation_id") == generation
                )
                reply = json.dumps({
                    "version": "2.0.0", "id": request["id"], "ok": accepted,
                    "accepted": accepted, "generation_id": generation,
                    "features": ["strict-socket-v1"],
                }).encode()
                connection.sendall(struct.pack("<II", len(reply), 0) + reply)
            except (OSError, ValueError, TypeError, AttributeError, KeyError, struct.error):
                continue
```

**Rust。** 创建使用 2024 edition 并依赖 `serde_json` 的 Rust 二进制 crate，将代码保存为 `src/main.rs`。用 Cargo 构建后，将 release 可执行文件复制到 `bin/service`。

```rust
use serde_json::{Value, json};
use std::{
    env,
    io::{Read, Write},
    os::unix::net::{UnixListener, UnixStream},
    time::Duration,
};

fn reply(mut stream: UnixStream, device: &str, generation: &str) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    let mut header = [0u8; 8];
    stream.read_exact(&mut header)?;
    let size = u32::from_le_bytes(header[..4].try_into().unwrap());
    if !(1..=65536).contains(&size) || header[4..] != [0; 4] {
        return Ok(());
    }
    let mut metadata = vec![0; size as usize];
    stream.read_exact(&mut metadata)?;
    let request: Value = serde_json::from_slice(&metadata)?;
    let accepted = request["version"] == "2.0.0"
        && request["op"] == "health"
        && request["node"] == device
        && request["generation_id"] == generation;
    let body = serde_json::to_vec(&json!({
        "version": "2.0.0", "id": request["id"], "ok": accepted,
        "accepted": accepted, "generation_id": generation,
        "features": ["strict-socket-v1"],
    }))?;
    stream.write_all(&(body.len() as u32).to_le_bytes())?;
    stream.write_all(&[0; 4])?;
    stream.write_all(&body)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let device = env::var("CAMERA_DEVICE_ID")?;
    let generation = env::var("ISOS_PACKAGE_GENERATION")?;
    let socket = env::args_os().nth(1).ok_or("expected a socket path")?;
    let listener = UnixListener::bind(socket)?;
    for stream in listener.incoming() {
        if let Err(error) = stream.and_then(|stream| reply(stream, &device, &generation)) {
            eprintln!("{error}");
        }
    }
    Ok(())
}
```

### 可选的归属方 SDK 示例

使用 `--interface ei.owner.stage.v1` 生成 Python EI 回显工作进程，或用 `--interface isos_node_v1` 生成 C++ EOS 计数器。这些显式选择的示例包含实现源码和资格检查用例。选定任一接口后，可用 `--with-check` 添加检查器，或用 `--with-proto` 生成示例 Protobuf 声明。

## 软件包源码入口

[TOML v2 源码入口模式](../../../contract/foundation/schemas/package/package-source-toml.v2.json)定义从 `isos-package.toml` 解析出的值。顶层 `format_version` 标识源码契约，独立于软件包版本。 仍可读取版本 1 的源码入口。在源码入口中声明 Python 版本或系统配置需要版本 2。下方显式选择的 EI 工作进程示例中的 UUID 仅供说明，请保留命令为你的软件包生成的唯一值。

```toml
package = { id = "vendor/counter", version = "0.2.0", uuid = "a5e5e8df-cad6-486a-acfa-7dbf48105c15", kind = "component" }
nodes = [{ interface = "ei.owner.stage.v1", target = "worker" }]
format_version = 2
```

### 软件包身份

- `package.id` 是传给命令的软件包 ID。
- `package.version` 是用于构建的起始版本。
- `package.uuid` 是软件包的持久身份，跨发行版保留。
- `package.kind` 是目录类别，脚手架使用 `component`。

### 节点构建目标

`interface` 选择 SDK 构建入口对归属方提供的接口，`target` 标识构建输入。脚手架的语言和工具链是构建细节。软件包不声明统一的编程语言，运行时从已验证的发行清单读取工作进程入口和生命周期适配器，或原生库与 ABI。

| 源码入口中的接口 | 当前 SDK 构建输入 | 已验证发行版中的实现 |
| --- | --- | --- |
| `ei.owner.stage.v1` | Python 工作进程模块 | EI 托管的工作进程，使用 `ei-python-worker-v1` 适配器。 |
| `isos_node_v1` | C++ SDK 软件目标 | EOS 装载软件库并调用 v1 C ABI。 |

每个源码目标都必须声明 `interface`。构建按语言声明目标的检出前，按照上表将 `language` 字段替换为对应的接口。

**算法与软件包的边界**。在算法外保留一层入口适配，负责把图载荷、显式设置和生命周期转换为算法调用。算法自行组织计算、状态、线程或模型。需要独立生命周期时，使用对应的工作进程接口。需要进程内调用时，提供归属方支持的 ABI。由 EOS 硬件节点选择并独立监督的服务通过 `launch` 声明。使用其他工具链时，可由[自定义构建][doc:sdk.package.qualification]生成同一发行格式，仍遵循所选归属方的接口和准入规则。

### 可选构建输入

当软件包需要默认目标之外的内容时，可添加下列条目。声明文件使用 JSON，操作员配置值使用 TOML。

| 入口字段 | 用途 |
| --- | --- |
| `contributions` | 指向可选的 JSON 对象，例如 `node.json`。它补充 SDK 导出的节点类型、数据类型、节点集或实现声明。构建器合并至 [`node_contributions`][doc:sdk.package.contributions]。 |
| `launch` | 指向可选的 JSON 数组，例如 `launch.json`，声明包级运行服务。构建器将数组写入 `node_contributions.runtime_services`。每项服务的入口、依赖和载荷以软件包贡献的契约为准。 |
| `files` | 要以相同相对路径写入归档的其他常规文件，例如服务入口、库和资源。构建器按声明验证生成的归档。 |
| `package_config` | 可选对象，描述 JSON 描述符、TOML 模板及检查器。对象存在时，省略 `descriptor` 和 `template` 分别使用 `config/descriptor.json` 和 `config/package.toml`。 |
| `compatibility`、`dependencies` | 可选的归属方与产品兼容性声明，以及已验证的精确依赖引用。 |

以下源码入口通过 `node.json` 补充目录声明，通过 `launch.json` 声明包级运行服务。文件名由作者选择，两条路径均相对于检出根目录。空的 `[package_config]` 表选择标准描述符及 TOML 模板。

```toml
format_version = 2
contributions = "node.json"
launch = "launch.json"
files = ["bin/camera-service"]

[package]
id = "vendor/camera-service"
version = "0.2.0"
uuid = "16ecf74b-ff53-4eb3-a849-1f49b2ead970"

[package_config]
```

软件包可链接清单及启动配置，并自行组织源码。各链接文件路径相对于检出根目录。启动文件使用已有服务模式，入口路径相对于归档根，`depends_on` 声明须先就绪的提供者。提供者须来自同一已验证发行版，并在同一个 EOS 实例中选中。文件及服务声明顺序不决定优先级。管理器根据准入的依赖图启动，并按相反顺序停止服务。运行配置、所选节点绑定和归属方就绪状态决定服务能否启动。

SDK 构建器可从贡献声明生成节点集。需要顶层适配器声明或完整图贡献的软件包使用自定义构建流程。

**软件包自有 Protobuf。** 在 TOML 入口中添加 `[protobuf]`，并通过 `sources` 列出各个自有输入文件。路径相对于 `root`，默认根目录为 `proto`。构建器通过已准备的 EI 启动器调用本地 Protobuf 编译器。IsOS 将列出的源码、产品契约源码和编译器的标准导入暂存到同一只读 Protobuf 快照。代码生成和`proto generate` 和软件包 Build 按摘要复用精确源码字节及快照。在活动的管理器 `isos.toml` 中设置 `[contracts].root` 可选择池的绝对路径，默认使用 `<data-root>/cache/contracts/`。源码仍在检出目录编辑，已验证归档携带软件包的精确 Protobuf 字节。导入可引用 `protobuf.sources` 中的其他文件或快照中的产品和编译器包含文件。声明软件包依赖不会将依赖项的 Protobuf 源码加入快照。

```toml
[protobuf]
root = "proto"
sources = ["example/types.proto"]
```

构建器保留源码的精确字节，并将生成的节点、数据类型目录及其索引写入归档。管理器验证文件摘要，并核对目录条目与发行清单。TOML 软件包可以只发布数据类型，无需节点构建目标。参阅[发行清单][doc:sdk.package.package-release-contract]。

**登记。** `pkg add-path` 显式授权构建指定检出目录。管理器验证归档，记录开发源码绑定和已验证软件包回执。已安装软件包 API 可列出回执。已保存图选择精确软件包、节点及数据类型声明和服务。Check 和 Apply 校验选中的声明，Run 启动已准入服务。源码入口本身不会登记节点或启动服务。

## 从普通 Protobuf 生成模式

使用 `--with-proto` 创建 EI 工作进程或 EOS C++ 节点脚手架。脚手架包含一份普通 `proto/types.proto`、一份实现和一个验收探针，并为各端口绑定示例类型。在 Protobuf 中编辑载荷，然后审阅生成的契约并构建。

```sh
isos pkg new example/counter --interface ei.owner.stage.v1 --with-proto
cd counter
```

对于 EOS C++，在脚手架命令中添加 `--interface isos_node_v1`。

EI 脚手架创建 `isos-package.toml`、`worker.py`、`proto/types.proto` 和验收探针。EOS C++ 脚手架提供 `node.cpp`、CMake 文件和 SDK 头文件。构建生成的目录随软件包归档交付。

在 `proto/types.proto` 中用顶层消息定义面向图的载荷。上述脚手架声明 `vendor_example.package_counter.Sample`。在 EI 工作进程中，将 `ei.lib.node` 的 `package_payload("vendor_example.package_counter.Sample")` 传给端口的 `setup.input` 或 `setup.output`。Generate 读取端口声明来选取消息。软件包 Build 收录已验证的描述符并声明运行所需的 EI 软件包载荷能力。可使用 `protobuf.sources` 指定其他源码。普通投影支持含 `int32`、`bool`、嵌套记录及可选字段的闭合 proto3 记录。普通字段的 JSON 键必须存在，字段值可为零或假。

```sh
isos proto generate --source .
isos proto generate --source . --write-lock
isos proto generate --source . --check
isos pkg build --source . --output dist
isos pkg verify dist/release.json dist/payload.tar.gz
```

审阅后提交检出目录中的 `contracts.lock.json`。该锁记录软件包 UUID、选定导出项、规范化线协议定义、描述符、公开端口配置、源码和导入摘要。公开端口配置变更时须选择新的精确节点 ID。预览将模式、类型头及描述符写入 `build/contracts/`。将此路径加入软件包的忽略文件。预览的 `catalog.json` 指向模式、类型头、描述符，以及可生成的 Rust、Python 和 C++ 绑定。使用这些可重新生成的 SDK 文件时，只需提交软件包契约锁和源码。使用 `--output` 选用其他预览目录。软件包 Build 重新编译已审阅输入，并将锁和生成产物固定在归档内。预览目录可在两次构建之间清理。在干净的检出目录中，`--check` 校验已审阅的锁且不创建预览。默认预览包含目录文件，或显式指定了 `--output` 时，Check 还会比较生成文件。

使用 `--export counter.Reading` 独立导出消息。若软件包既没有 SDK 节点目标，也没有链接的节点声明，首次运行须显式选取导出项。后续省略 `--export` 时会复用锁中的选择。保留类型的模式或线协议定义改变时，显式选择较高版本，例如 `--export counter.Reading@v1.1`，然后审阅新锁。

**EOS C++ 端口。** 使用 Protobuf 全限定名引入生成的头文件，例如 `#include <isos/payloads/counter.Reading.hpp>`，并通过现有的 C++ `Input` 或 `Output` 模板绑定 `isos::payloads::p_counter::m_Reading`。Generate 使用候选绑定构建并运行节点清单导出器，从中选取端口使用的类型。Build 重新提供已审阅的头文件，检出目录及归档只需保留 Protobuf 源码和锁文件。脚手架的 CMake 辅助函数会添加暂存的头文件目录。自定义 CMake 目标可将 `${ISOS_GENERATED_CONTRACTS_DIR}` 加入节点和清单目标的头文件搜索路径。

## 为脚手架添加检查器

1. 使用 `--with-check` 创建脚手架。
2. 使用 Python 时先准备随包运行时，然后构建并验证归档。
3. 登记开发槽位并执行配置 Check。

传入 `--with-check`，为所选脚手架语言生成可编辑的配置表单、TOML 模板和检查器。以下示例构建 C++ 检查器及节点，验证归档后检查开发槽位。

```sh
isos pkg new vendor/camera --interface isos_node_v1 --with-check
isos pkg build --source camera --output camera/dist
isos pkg verify camera/dist/release.json camera/dist/payload.tar.gz
isos pkg add-path "$PWD/camera"
isos pkg config check vendor/camera@source
```

对于软件包 `vendor/camera`，`--with-check` 生成以下 `config/package.toml`。Python 版本添加 `check.py`，C++ 版本添加 `check.cpp`。

```toml
[package]
id = "vendor/camera"

[host]
width = 1280
```

同一命令还生成以下 `config/descriptor.json`，其中定义表单的双语标签、必填字段以及整数宽度的取值范围和默认值。

```json
{
  "contract": "isos.package-config@v1",
  "schema_version": "0.1.0",
  "sections": [{"description": {"cn": "软件包", "en": "Package"}, "fields": [{"description": {"cn": "软件包", "en": "Package"}, "label": {"cn": "软件包", "en": "Package"}, "name": "id", "required": true, "type": "string"}], "id": "package", "label": {"cn": "软件包", "en": "Package"}}, {"description": {"cn": "本地设置", "en": "Host settings"}, "fields": [{"default": 1280, "description": {"cn": "宽度须为 32 的倍数。", "en": "Width must be divisible by 32."}, "label": {"cn": "宽度（像素）", "en": "Width (px)"}, "max": 2048, "min": 64, "name": "width", "required": true, "type": "integer"}], "id": "host", "label": {"cn": "本地设置", "en": "Host settings"}}]
}
```

生成的 `isos-package.toml` 使用以下顶层配置。C++ 版本将内部 `checker` 表改为 `{ language = "cpp", target = "check.cpp" }`。Python 的 `checker-runtime/` 由后续准备命令生成。

```toml
package_config = { descriptor = "config/descriptor.json", template = "config/package.toml", checker = { language = "python", target = "check.py", runtime = "checker-runtime" } }
```

构建器为 TOML 中已有节内缺失的字段填入已声明的默认值，显式值优先。示例检查器接受 1280 像素，并拒绝虽在声明范围内但无法被 32 整除的 1000 像素。

**准备 Python 检查器运行时。** 在使用 glibc 的 Linux 上，从脚手架检出目录运行此命令，使用可信的本地 CPython 3.10–3.14。准备过程会运行所选解释器，将解释器二进制文件、ELF 加载器和所需共享库复制到新目录，并将纯 Python 标准库写入不压缩的 ZIP。此过程可离线执行。

```sh
isos pkg new vendor/camera --interface ei.owner.stage.v1 --with-check
cd camera
isos pkg prepare-checker-runtime
isos pkg build --source . --output dist
isos pkg verify dist/release.json dist/payload.tar.gz
isos pkg add-path .
isos pkg config check vendor/camera@source
```

默认使用系统平台配置中选定的 Python，未设置时从 `PATH` 查找 `python3`，并在当前目录创建 `checker-runtime/`。使用 `--python PATH` 可选择其他可信的本地安装，使用 `--output PATH` 可指定其他尚不存在的目标目录。让 `package_config.checker.runtime` 指向该目录相对于检出目录的路径。`pkg build` 会将检查器和运行时文件的摘要封存到归档元数据中。Check 在管理器的沙箱中运行随包提供的解释器。在目标架构上准备运行时，并在分发前于目标 Linux 环境中验证已安装归档。

**复用 Python 检查器运行时套件。** 导入适合 Linux x86_64 或 aarch64 构建主机的本地归档。请使用可信的可执行代码发布者提供的 SHA-256。此命令无需主机 Python 解释器或网络连接。

若 IsOS 发行版包含检查器套件，请选择适合构建主机的运行时归档 `isos-checker-kit-VERSION-linux-ARCH.tar.gz`。使用对应的校验和，并将匹配的来源清单与源码归档随构建输入一并保留。

```sh
isos pkg prepare-checker-runtime --kit /absolute/checker-kit.tar.gz \
  --sha256 "$KIT_SHA256"
```

套件是 gzip 压缩的 TAR 归档，包含一个 `runtime/` 目录，布局与本地准备一致。对于选定的次版本号 N，常规文件包括 `bin/python3.N`、`lib/loader.so` 和 `lib/python3N.zip`。导入程序核对归档摘要、布局、文件限制以及解释器和加载器的架构，随后写入新的输出目录。导入期间不运行套件中的可执行文件。软件包构建与沙箱 Check 使用同一套接口读取导入目录或本地准备的目录。

若要为选定的目标架构准备私有套件，可用普通 TAR 文件和目录条目打包本地准备的运行时。共享摘要，并在该平台验证已安装的检查器。

```sh
kit_stage=$(mktemp -d)
isos pkg prepare-checker-runtime --output "$kit_stage/runtime"
tar --format=ustar -C "$kit_stage" -czf checker-kit.tar.gz runtime
sha256sum checker-kit.tar.gz
```

**自定义现有检出。** 在 `isos-package.toml` 中添加 `[package_config]` 表，填写相对于软件包的 `descriptor` 和 `template` 路径。源描述符使用架构 `0.1.0` 定义表单，可用于没有检查器或节点目标的软件包。要编译并打包检查器，添加包含 `language` 和 `target` 的 `package_config.checker` 对象。Rust 使用 Cargo 二进制目标，C++ 使用相对源文件路径，Python 使用相对脚本路径。Python 还需要相对软件包的 `runtime` 目录。若检查器需要编译后的 CPython 扩展模块，请按上文配置契约中的 Python 检查器布局自行准备运行时。可在 `package_config.checker.inputs` 中声明文件输入，使用检查器契约中的 `id`、`section` 和 `field` 字段。构建器暂存这些工件，验证配置，并填入摘要及适用的发行描述符版本。已有发行清单与归档生成流程的项目可使用资格验证中的自定义构建路径。

## 为脚手架添加公开发行元数据

面向软件包中心的 Rust、Python 或 C++ 软件包应在 `package.source_url` 填写 HTTPS GitHub 仓库地址，并声明描述及许可证。公开源码构建从 Git 检出根目录读取提交标识。此片段为现有 `package` 对象添加元数据，并设置可选的产品版本范围。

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
isos_min_inclusive = "0.2.2"
isos_max_exclusive = "0.3.0"
```

保留自己脚手架生成的 UUID 和节点目标。`kind` 默认为 `component`。软件包中心接受不超过 1,000 个 UTF-8 字节的非空描述和不超过 128 个字节的非空许可证。IsOS 从仓库与精确的 `v<version>` 标签派生发行 URL 和 `payload.tar.gz` 下载 URL。`--version` 为两个 URL 指定同一版本。公开软件包默认兼容范围从构建器当前的 IsOS 版本开始，到下一个次版本之前。Python 软件包会在显式声明的能力之外保留必需的 EI 工作进程能力。

**Python 与系统兼容性。** 对于 Python 工作节点，Build 读取源码 `pyproject.toml` 的 `[project].requires-python`（若存在）并映射到受支持的完整 Python 次版本。也可在 `isos-package.toml` 的 `[compatibility]` 中直接指定 `python_versions`；Build 根据项目要求与可检查的源码语法，确认所选 SDK 解释器包含在列表中。若未声明列表或项目要求，仅公布实际 SDK 解释器的次版本。Build 从成功的 SDK 导出生成 `python_tested_versions`。已声明的版本并不代表依赖与运行时已完成资格验证。在同一表中设置 `system_profiles`，公布受支持的 Ubuntu 发行版本。若安装系统配置可用，Build 默认使用该配置并检查显式选择。清单会将兼容性元数据传入软件包中心的发行流程。 Package Check 也在报告和资格证明中记录所选 Python 次版本与系统配置，并通过清单摘要绑定声明的支持范围。

仅本地使用的脚手架构建可省略 `source_url`。占位下载 URL 可用于显式提供资产的本地归档验证和安装。公开元数据使清单可用于受检查的发行。上述干净源码、不可变标签、回放与资格门槛仍然适用。

## 在脚手架中锁定依赖

在 `isos-package.toml` 中为 Rust、Python 或 C++ 软件包添加精确依赖。带 UUID 的锁定使用经验证、已安装的依赖发行版所记录的 UUID，或可信[软件包中心][doc:packages]证明的 UUID。

```toml
[[dependencies]]
id = "vendor/imaging"
version = "1.1.0"
uuid = "18c78aec-ab04-4f05-a6b7-b5f193613f1a"
```

`pkg build` 输出当前清单格式。每项声明的依赖均包含已验证的 `uuid`。

如需从已配置的 Center 写入 UUID 依赖，请在软件包检出目录运行：

```sh
isos pkg dep add vendor/imaging --version 1.1.0 --center lab
```

使用 `--source` 可选择其他检出目录。命令从选定 Center 未过期且通过验证的索引中查找精确发行版，将名称、版本及 UUID 写入检出目录的源码入口，也可使用完整 UUID 查找。已有相同声明时保留原文。要变更冲突的依赖，请编辑现有声明并通过同一 Center 核对 UUID。此命令只编辑清单。索引刷新与安装见软件包操作。

编写依赖时，可以用签名包名历史中的别名查找有发布证明的精确发行版。命令记录发行版的原始 ID。对于已使用别名锁定的相同 UUID 和版本，可使用别名或原始 ID 再次运行命令来规范化名称。所选签名索引必须能证明该别名，命令只编辑现有依赖的 ID 字符串。

## 为 EI 工作进程生成脚手架

使用 `isos pkg new vendor/echo --interface ei.owner.stage.v1` 创建 Python 工作进程。构建使用产品自带的 EI SDK，或开发环境显式选择的兼容解释器。构建、导出及端口声明见 [EI 编写指南][doc:sdk.ei.authoring]。

## 为 C++ EOS 软件节点生成脚手架

C++ 脚手架包含[原生 v1 头文件及封装][doc:sdk.native]、CMake 目标和同步计数节点示例。在 Linux 上使用 CMake 3.18 或更新版本及 C++17 编译器构建。原生插件必须匹配 EOS 宿主的体系结构和 C++ 运行库。

```sh
isos pkg new vendor/counter --interface isos_node_v1
isos pkg build --source counter --output counter/dist
isos pkg verify counter/dist/release.json counter/dist/payload.tar.gz
isos pkg add-path ./counter
```

C++ 脚手架生成以下目录。源码入口的 `nodes` 为 `[{ interface = "isos_node_v1", target = "eos-node" }]`，与 `CMakeLists.txt` 声明的目标一致。

```text
counter/
├── .gitignore
├── CMakeLists.txt
├── isos-package.toml
├── node.cpp
├── qualification/
│   └── eos-software.json
└── sdk/
    ├── IsosNode.cmake
    ├── isos_node_json.hpp
    ├── isos_node_v1.h
    ├── isos_node_v1.hpp
    └── isos_package_check.hpp
```

```cmake
cmake_minimum_required(VERSION 3.18)
project(isos_cpp_node LANGUAGES CXX)
include(sdk/IsosNode.cmake)
isos_add_eos_node(eos-node node.cpp)
```

`qualification/eos-software.json` 声明节点和端口、输入、预期输出及应被拒绝的输入。

```json
{
  "schema_version": 1,
  "cases": [{"expected_output": {"value": 1}, "input": {"value": 0}, "input_port": "sample", "invalid_input": {"value": -1}, "node_type": "eos.software.pkg-vendor-counter.count@v0.2", "output_port": "count"}]
}
```

指定的 CMake SDK 目标将声明编译为清单导出程序与原生插件。构建器将插件放入 `lib/<target>.so`，并根据清单与实际构建字节生成节点声明、精确 ABI 和库摘要。构建期清单程序不进入安装归档。用 `isos_add_eos_node(target source)` 及相应的 `nodes` 条目添加 C++ 目标。目标名称在同一个软件包内须唯一。

<!-- doc-links:start -->
[doc:interfaces]: <../../api_cn.md>
[doc:interfaces.server.eos.eos-package-node-contributions]: <../server/eos_cn.md#doc-interfaces-server-eos-eos-package-node-contributions>
[doc:packages]: <../../start/packages_cn.md>
[doc:sdk.ei.authoring]: <../../specs/core/ei/node-sdk_cn.md>
[doc:sdk.native]: <../node/native_cn.md>
[doc:sdk.package.contributions]: <contributions_cn.md>
[doc:sdk.package.package-release-contract]: <manifest_cn.md#doc-sdk-package-package-release-contract>
[doc:sdk.package.qualification]: <qualification_cn.md>
[doc:sdk.package.scaffolds:en]: <../../../docs/api/package/scaffolds.md>
[doc:system.overview.applier]: <../../architecture_cn.md#doc-system-overview-applier>
[doc:system.overview.builder]: <../../architecture_cn.md#doc-system-overview-builder>
[doc:system.overview.launcher]: <../../architecture_cn.md#doc-system-overview-launcher>
<!-- doc-links:end -->
