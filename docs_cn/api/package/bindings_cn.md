# 软件包载荷绑定

[English][doc:sdk.package.bindings:en] · [软件包概览][doc:sdk.package]

使用官方 SDK 绑定，或为软件包自有数据类型生成绑定。

## 使用官方载荷绑定

列出已安装的官方数据类型，或按精确 ID 查看一个类型。

```sh
isos pkg sdk
isos pkg sdk joint_state@v0.2 --json
```

SDK 为每个规范数据类型提供已解析的描述符。支持的 JSON 记录和对象映射还提供 Rust、Python 和 C++ 绑定，以及记录描述符摘要和文件哈希的类型锁文件。索引说明各条目为何仅提供描述符。查看单个类型时，命令先按已安装发行版验证文件，再返回路径。使用 `--json` 可获取 SDK 根路径、索引路径和精确记录。索引中的路径相对于 `types/`。

Rust 使用 SDK 的规范句柄，Python 使用 EI SDK 的共享载荷注册表，C++ 通过随产品交付的 `sdk/include` 头文件使用 `bindings.hpp`。在端口声明中选用精确的规范 ID。连接能否运行仍由端口载体及归属方准入决定。包自有类型继续使用自己的命名空间，通过下述包命令生成绑定。

<a id="doc-sdk-package-generated-payload-bindings"></a>

## 生成软件包自有的载荷绑定

在软件包源码中保留一份完整的[数据类型描述符][doc:sdk.node.node-data-types]，由它生成 Rust、Python 和 C++ SDK 绑定及可移植描述符。

```sh
isos pkg bindings types/calibration.json --output generated-calibration
isos pkg bindings types/calibration.json --output generated-calibration --check
```

每个数据类型生成到独立的全新目录。`descriptor.json` 是规范化的精确描述符，可放入 `node_contributions.data_types`。`bindings.lock.json` 第 3 版记录精确类型 ID，以及描述符与三个绑定文件的 SHA-256。CI 可用 `--check` 核对产物，也支持检查未修改的第 1、2 版产物。升级时生成到全新目录，并将使用方的构建指向该目录。

**受支持的结构。** 生成器接受软件包命名空间内不含 schema 引用的 `json_v1` 对象描述符。封闭记录声明固定属性并设置 `additionalProperties: false`。映射使用动态键，且没有固定属性、模式属性或组合对象结构。字段名以 ASCII 字母开头，仅包含 ASCII 字母、数字或下划线。Rust 的 `self`、`Self`、`super` 和 `crate` 为保留名称。字段可以是必填或可选的字符串、布尔值、整数、数值、封闭记录或对象映射，也可以是通过一个显式 `items` 模式声明的同类型数组。嵌套记录和映射遵循相同的结构规则。生成器最多支持根记录下 16 层结构，拒绝元组数组，以及不属于受支持类型和有限字符串选项的结构。SDK 按精确描述符校验，包括 `minimum`、`maxItems` 等约束和编码字节上限。其他结构使用归属方 SDK 的显式描述符接口。

**可空值。** 若要允许显式 JSON `null`，将 `type` 声明为双元素数组，包含 `"null"` 和一种受支持的类型，两者顺序不限。嵌套字段和数组元素也可这样声明。描述符的根仍为对象。单独的 `"type": "null"` 和其他联合类型会被拒绝。键是否必填仍由所在记录的 `required` 列表决定。可空必填键必须存在，值可以为 `null`。可空可选键可以省略，值也可以为 `null` 或实际数据。

以下 schema 片段要求提供可空的 `label`，并允许省略可空的 `offset` 及 `readings` 数组。若提供数组，其中的元素可为 `null`。

```json
{
  "type": "object",
  "additionalProperties": false,
  "required": ["label"],
  "properties": {
    "label": {
      "type": ["null", "string"]
    },
    "offset": {
      "type": ["number", "null"]
    },
    "readings": {
      "type": "array",
      "items": {
        "type": ["number", "null"]
      }
    }
  }
}
```

| 绑定 | 可空必填字段 | 可空可选字段 |
| --- | --- | --- |
| Rust | 生成模块中的 `Nullable<T>`，包括 `Null` 和 `Value(T)` 两个变体 | `Option<Nullable<T>>`，外层 `None` 表示省略键 |
| Python | `T \| None`，`None` 表示显式 null | `NotRequired[T \| None]`。通过检查键是否存在来区分省略键与 `None`。 |
| C++ | `isos::eos::JsonNullable<T>`，其中 `std::optional<T> value` 为空时表示显式 null | `std::optional<isos::eos::JsonNullable<T>>`，外层 optional 为空时表示省略键 |

三种绑定共用精确的可空描述符。未使用类型化字符串选项的绑定沿用第 3 版锁文件格式。

**有限字符串选项。** 字符串字段或数组项的 `enum` 包含 1 至 128 个互不重复的字符串时，生成器按描述符字段顺序生成 `Choice1`、`Choice2` 等类型。可空字符串声明只有在枚举列出 `null` 时才接受该值。外层记录仍决定是否要求键存在。例如，`{"type":"string","enum":["ready","needs-review"]}` 对应 Rust 的 `Choice1::ValueReady` 和 C++ 的 `Choice1{Choice1::Value::ValueReady}`。Python 使用 `Literal["ready", "needs-review"]`。编码值保留原始 JSON 字符串。Rust 和 C++ 为小写标记生成以 `Value` 开头的可读名称，其他拼写或名称冲突使用 `Value3` 等从 1 开始的序号。生成器保留精确描述符，SDK 仍校验其中的其他约束。省略 JSON Schema `type` 的字段也可使用字符串 `const`，或只含字符串和可选 null 的有限 `enum`。生成器从这些明确选项推导值的类型。

**对象映射。** 将 `additionalProperties` 设为受支持的值模式可声明同类型映射。设为 `true` 或省略时，映射保留任意 JSON 值。Rust 使用 `BTreeMap<String, T>`，Python 使用 `dict[str, T]`，C++ 使用 `std::map<std::string, T>`。根映射在 Rust 和 C++ 的 `Payload` 中通过 `fields` 访问，Python 中仍是字典。C++ 使用 `isos::eos::JsonValue::parse` 创建持有数据的任意 JSON 值，并通过 `.json()` 读取其原始字节。生成的 C++ 解码验证映射结构、重复键和值类型。描述符校验器应用 `maxProperties`、键约束和数值范围等限制。

隐式布尔 `const` 使用普通布尔类型，描述符校验器仍要求匹配指定的值。

类型化选项使用 `isos.package-bindings.v4` 锁文件格式。`--check` 仍可逐字节验证旧版锁文件，包括枚举描述符此前生成的普通字符串绑定。其他显式受支持类型上的枚举约束继续使用原有字段类型，并按精确描述符校验。

在 Rust 中，将 `bindings.rs` 作为模块引入，并在消费端 crate 中依赖 `node-sdk`。输入可用 `setup.input::<calibration::Payload>("sample")` 声明。在直接 JSON 边界使用 `Payload::from_value` 或 `to_value` 校验值。在 Python 中，把 `bindings.py` 作为模块加载，通过 `setup.input("sample", calibration.CODEC, self.accept)` 声明输入，并在处理器注解中使用 `Payload` 类型。需要直接调用时使用 `calibration.validate(value)` 获得带类型的值。嵌套记录在绑定内依次命名为 `Record1`、`Record2` 等。数组使用 Rust 的 `Vec`、Python 的 `list` 与 C++ 的 `std::vector`。三种绑定公开相同的 `TYPE_ID` 和 `DESCRIPTOR_SHA256`。正常的软件包构建会导出节点引用的描述符。

在使用所提供的[原生封装][doc:sdk.native]的 C++17 EOS 节点目标中引入 `bindings.hpp`。该头文件依赖原生封装与 C++ 标准库。对较早生成的模板，用生成绑定所用 CLI 新建模板，并复制其中的 `sdk/isos_node_v1.hpp` 和 `sdk/isos_node_json.hpp`。生成器会输出 `Payload` 的完整限定名。对于类型 ID `vendor.test.calibration@v0.1`，在模板的 `node.cpp` 中使用生成的类型声明端口。

```cpp
#include "generated-calibration/bindings.hpp"

using Calibration =
    isos::bindings::type_76656e646f722e746573742e63616c6962726174696f6e4076302e31::Payload;
constexpr isos::eos::Input<Calibration> sample{"sample"};
constexpr isos::eos::Output<Calibration> measured{"measured"};
```

在节点声明中使用 `sample.declaration()` 和 `measured.declaration()`，并将填充后的 `Calibration` 实例传给 `host.emit(measured, value)`。C++ 字段标识符使用 `field_` 前缀，将下划线转义为 `Z5f`，将大写 `Z` 转义为 `Z5a`。整数与数值字段使用 `isos::eos::JsonNumber`，支持有符号整数、无符号整数或有限的 binary64 数值。`encode_json()` 将填充后的记录序列化。EOS 在图交付前，按已注册的模式与字节上限校验发出的值。在原生回调中使用 `sample.decode(envelope)`，或在直接 JSON 边界使用 `Calibration::decode_json(bytes)`。两者都返回拥有数据的 `std::optional<Calibration>`，并拒绝无效的 JSON、缺失必填字段、重复或额外字段、不兼容的字段类型和超出编码字节上限的载荷。直接解码检查生成的结构及字节上限。对于准入的图数据，EOS 宿主检查描述符中的数值范围、数组长度上限等约束。生成的头文件还公开精确的 `DESCRIPTOR_JSON` 以供检查。

使用 C++17 编译器和已准备好的 EI Python 解释器运行 `cargo test --locked -p isos --test package_bindings_cli`。测试编译 Rust 和 C++ 绑定，加载 Python 绑定，核对标量记录及结构化记录的描述符与摘要是否一致，并比较三种绑定如何处理省略键、显式 null、可空字段的具体值，以及通过与被拒绝的字符串选项。使用 EOS 二进制运行[原生软件包测试][doc:sdk.native]，以已安装的归档验证含嵌套可空值的载荷交付、拒绝及 Stop。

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
  - [软件包配置与检查器](configuration_cn.md)
  - [软件包贡献](contributions_cn.md)
  - [软件包发行清单](manifest_cn.md)
  - [最小原生发行示例](native-example_cn.md)
  - [源码构建与检查发布](qualification_cn.md)
  - [软件包脚手架](scaffolds_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:project]: <../../../README_cn.md>
[doc:sdk.native]: <../node/native_cn.md>
[doc:sdk.node.node-data-types]: <../type/descriptors_cn.md#doc-sdk-node-node-data-types>
[doc:sdk.package]: <../package_cn.md>
[doc:sdk.package.bindings:en]: <../../../docs/api/package/bindings.md>
<!-- doc-links:end -->
