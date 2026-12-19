# 软件包配置与检查器

[English][doc:sdk.package.configuration:en] | [API][doc:interfaces] > 软件包配置与检查器

**初始化工作进程。** 描述符 `0.5.0` 接受 `init_worker`，使用与 `check` 相同的已验证可执行文件配置以及有大小限制的请求和响应。Apply 优先选择已声明的工作进程，仅在未声明时使用检查命令。工作进程在检查沙箱中完成初始化检查并返回结果后退出。Launch 启动受管理的运行时服务。两者均未声明时，Apply 给出警告。

外部软件包通过配置描述符声明操作者设置，并随包交付 TOML 模板。软件包还可提供检查器，通过管理器的有界协议验证提交的配置。

<a id="release--软件包自带的配置表单"></a><a id="release--package-owned-configuration-form"></a>

发布者可以在已验证发行清单中加入 `package_config`，让 Web 软件包详情显示配置字段。`descriptor` 和 `template` 都是包内相对文件，发行清单分别以 SHA-256 绑定其内容。IsOS 通过 `GET /api/isos/v1/packages/config?id=<id>&version=<version>` 返回已验证的描述符；Web 客户端无需软件包专用代码即可呈现字段。描述符提供中英文节标题、字段标签、说明及可选提示。软件包专用文案和范围应放在这里；变更后须发布新的精确版本。已安装版本继续使用自身原有的已验证描述符。

JSON 描述符包含 `contract:"isos.package-config@v1"`、`schema_version:"0.1.0"` 和 `sections[]`。每节有唯一的 `id`（`package`、`host` 或 `services.<instance>`）、中英文 `label` 与 `description`，以及 `fields[]`。每个字段有唯一的 slug `name`、`type`（`string`、`integer`、`boolean`、`directory`、`file` 或 `enum`）、`required`、中英文 `label` 和 `description`，以及可选的中英文 `note`。整数字段可声明 `min` 和 `max`；表单把它们用作输入范围，IsOS 在保存时校验。运行时，`default` 可填充初始空白输入。归属方使用经验证的 TOML 模板或已保存配置中的实际值。文件和目录值须为绝对路径；选中服务所需路径必须存在且类型匹配。运行服务及其环境模板只能引用已声明的配置字段。

可选的草稿检查器使用描述符架构 `0.2.0`，其 `check` 对象包含包内相对路径 `entrypoint` 及其 `sha256`。管理器验证自包含的原生可执行文件，在 Linux bubblewrap 沙箱中运行。标准输入接收一个有界 JSON 请求，包括 `protocol:"isos.package-check@v1"`、精确的 `package`、`scope:"draft"`、空的 `services` 及 `config`。程序应返回一个 JSON 对象，包含 `status`（`ok` 或 `error`）、纯文本 `message` 和可选的配置字段 JSON Pointer `path`，然后以零状态退出。沙箱只暴露可执行文件和请求。请求上限为 1 MiB，结果上限为 8 KiB。该操作报告草稿检查结果。

检查器可输出 `status:"error"` 并以零状态退出，以报告对有效请求的配置拒绝。子进程超出 10 秒执行期限时，管理器返回 `package_check_timeout`；结果无效或超出大小限制时返回 `package_check_invalid_reply`；异常退出时返回 `package_check_process_failed`；无法准备、启动或监督子进程时返回 `package_check_unavailable`。其他失败可使用 `package_check_failed`。Check 和 Apply 共用这些错误码。执行诊断省略检查器输出及主机路径。

Rust 检查器可将检查函数传给 `isos_node_interface::package_check::serve_stdio`。SDK 读取一个请求，校验版本和消息边界，并写入有界结果。配置检查完成但拒绝配置时，回调返回包含 `Status::Error` 的 `Reply`。请为目标平台构建自包含的可执行文件。

Apply 选中声明检查器的软件包时，请求使用 `scope:"selection"`、已保存的 `config` 及按顺序排列的服务实例 ID 列表 `services`。两种作用域使用相同的结果架构。选中软件包但未选中服务时，选择检查请求中的服务列表为空。

**声明检查器文件。** 使用描述符架构 `0.3.0`，并在同一可执行文件声明中加入非空的 `check.inputs` 数组。例如 `{"id":"intrinsics","section":"host","field":"intrinsics_file"}` 引用已声明的 `file` 字段 `host.intrinsics_file`。声明也可引用某个精确 `services.<instance>` 节中的文件字段。ID 与字段引用均须唯一。ID 最长 64 字节，只允许 ASCII 小写字母、数字、连字符和下划线。软件包模板及字段默认值中的这些路径须缺省或留空，由操作员在本地配置中填写绝对路径。

此描述符使用 `isos.package-check@v2` 协议。请求新增 `inputs` 对象，将每个生效的 ID 映射为 `{"path":"/inputs/<id>","sha256":"<64 位小写十六进制摘要>"}`。软件包精确身份包含已验证的 `uuid`（如有）。Host 输入适用于两个作用域。草稿 Check 包含已配置服务节所声明的输入，选择 Check 包含已选服务实例所声明的输入。检查器通过 `inputs` 中的沙箱路径读取文件。生效输入须为普通文件，路径的最后一段不能是符号链接。IsOS 获取不可变的文件字节并以只读快照提供给检查器，最多 16 项声明，单文件上限 8 MiB，总计上限 32 MiB。输入缺失、不安全或超限时，Check 会在软件包进程启动前失败。

管理器把生效的输入 ID 和内容哈希纳入选择 Check 及已应用版本。就地修改文件后，Apply 会在 Run 前检查变化的输入。Rust 辅助函数支持两版请求。使用描述符架构 `0.2.0` 的软件包仍接收原有请求，且没有文件挂载。

**C++ 检查器。** 使用 C++ 脚手架 `sdk/` 中的 `isos_package_check.hpp` 及配套的 `isos_node_json.hpp`，也可从 [SDK 源码](../../../crates/eos-node-interface/include/isos_package_check.hpp)获取同一头文件。为发行目标链接自包含的 C++17 可执行文件，例如 `c++ -std=c++17 -static -I sdk check.cpp -o check`。程序以 `isos::package_check::serve_stdio(check)` 的返回值作为退出状态。回调接收 `const Request&`，返回包含状态 `Status::Ok` 或 `Status::Error`、消息及可选字段指针的 `Reply`。可通过 `request.at("/host/field")` 读取字段的 JSON 值。

**Python 检查器。** 使用描述符架构 `0.4.0`。把包内脚本相对路径写入 `check.entrypoint`，其 SHA-256 写入 `check.sha256`，并通过 `check.python.root` 和 `check.python.files[]` 声明运行时。数组里的每项包含相对于运行时根目录的 `path` 及 `sha256`。选择 10 至 14 中的一个次版本号 N。必须包含 `bin/python3.N` 与标准库 ZIP `lib/python3N.zip`。如果运行时仅包含基础解释器和纯 Python 标准库，使用不压缩的 ZIP。使用动态链接运行时时，将加载器放到 `lib/loader.so`，并以链接器所用名称将依赖的共享库放到 `lib/`。所需的 CPython 扩展模块放到 `lib/python3.N/lib-dynload/`。经验证的运行时上限为 128 个文件、64 MiB。脚本接收 v2 请求，未激活任何文件输入时其中的 `inputs` 为空对象。

若使用可选的 [Python 辅助函数](../../../ei/lib/node/package_check.py)，将文件以 `isos_package_check.py` 的名称放入经验证的运行时成员 `lib/checker.zip`。检查器使用的其他纯 Python 模块也可放入该 ZIP。沙箱只接收经验证的软件包脚本、已声明的运行时文件和已声明的输入快照。源码部署和安装部署均使用这个随包提供的解释器。

```python
from isos_package_check import Reply, Request, serve_stdio

def check(request: Request) -> Reply:
    width = request.config.get("services", {}).get("camera", {}).get("width")
    if width is not None and width % 32:
        return Reply("error", "Width must be divisible by 32", "/services/camera/width")
    return Reply("ok", "Camera configuration accepted")

if __name__ == "__main__":
    serve_stdio(check)
```

对于有界字符串选择器，声明 `"type":"enum"` 和非空 `options` 数组，每项为 `{ "value": "stable-id", "label": { "en": "Display name", "cn": "显示名称" } }`。值必须为互不相同的非空字符串，中英文标签均不得为空。枚举不能使用数值边界，可选 `default` 必须匹配某个选项。IsOS 拒绝选项之外的 TOML 值，包括通过原始 TOML 视图或 CLI 编辑的值。默认值用于初始化表单。生效值来自经验证的 TOML 模板或已保存配置。

可选的 `setup` 对象可以为交互式 CLI 配置指定包内已验证的相对可执行文件。它声明与 `services.<instance>` 节匹配的 `service`、`entrypoint`、中英文 `prompt`，以及指向已声明本机文件或目录字段的 `outputs`。若任一输出路径缺失，`isos pkg configure <pin> --service <instance>` 会在运行辅助程序前询问。辅助程序接收部署专用数据目录和输出 JSON 路径，只写入已声明的绝对路径；IsOS 校验路径类型，并在保存前把填充后的 TOML 交给编辑器。拒绝下载时仍可手动配置。非交互式配置和 Web 表单不执行辅助程序。

例如，软件包可在 `services.camera` 节声明 `"name":"width"`、`"min":64`、`"max":2048` 的整数字段及中英文标签和说明，并在模板的 `[services.camera]` 中设置 `width = 1280`。软件包所有者仍须按自己的相机实现验证该值。UI 和 IsOS 不赋予该字段相机语义。[软件包配置 API][doc:interfaces.server.isos.packages-http-api]支持读取、校验及带修订检查的保存；配置按部署和精确包版本存储，与节点图草稿分离。配置变更保存后，需要在下次 Run 前重新 Apply。

以下精简描述符和模板展示这两个文件；发行清单须绑定其准确路径及摘要：

```json
{
  "contract": "isos.package-config@v1",
  "schema_version": "0.1.0",
  "sections": [{"id": "package", "label": {"en": "Package", "cn": "软件包"}, "description": {"en": "Exact pin identity.", "cn": "精确版本标识。"}, "fields": [{"name": "id", "type": "string", "required": true, "label": {"en": "Package ID", "cn": "软件包标识"}, "description": {"en": "Must match the release ID.", "cn": "须与发行包标识一致。"}}]}, {"id": "services.camera", "label": {"en": "Camera service", "cn": "相机服务"}, "description": {"en": "Camera settings.", "cn": "相机设置。"}, "fields": [{"name": "width", "type": "integer", "required": true, "min": 64, "max": 2048, "label": {"en": "Width (px)", "cn": "宽度（像素）"}, "description": {"en": "Frame width.", "cn": "画面宽度。"}}]}]
}
```

```toml
[package]
id = "vendor/camera"

[services.camera]
width = 1280
```

<a id="doc-sdk-package-initialization"></a>

## 软件包初始化命令

在图 Check 和 Apply 前，使用 `pkg init ID@RELEASE` 准备已安装包的本地先决条件。命令显示已声明的文件和目录要求及配置对应的环境变量。使用 `--service SERVICE` 检查单个服务实例，省略则检查所有已声明服务。

```sh
isos --profile PROFILE pkg init ID@RELEASE --service SERVICE
isos --profile PROFILE pkg init ID@RELEASE --service SERVICE --values local.toml
```

在终端中，缺失的输入会打开配置编辑器。如果显式选中的服务有已验证的配置助手，会先显示与 `pkg configure --service` 相同的确认提示。脚本可通过 `--values` 提供完整 TOML 草稿。命令验证所选服务的先决条件，再按原始配置修订保存。验证失败会保留已保存配置。可用 `pkg config show` 查看结果。

初始化准备配置和本地输入。图 Check、Apply 和 Run 仍有各自的准入步骤。通用的资产获取和依赖安装批准计划属于未来流程。

<!-- doc-links:start -->
[doc:interfaces]: <../../api_cn.md>
[doc:interfaces.server.isos.packages-http-api]: <../server/isos_cn.md#doc-interfaces-server-isos-packages-http-api>
[doc:sdk.package.configuration:en]: <../../../docs/api/package/configuration.md>
<!-- doc-links:end -->
