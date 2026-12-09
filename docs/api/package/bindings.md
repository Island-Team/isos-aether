# Package payload bindings

[中文][doc:sdk.package.bindings:zh] · [Package overview][doc:sdk.package]

Use official SDK bindings or generate bindings for a package-owned datatype.

## Use official payload bindings

List the installed official datatypes or inspect one exact ID.

```sh
isos pkg sdk
isos pkg sdk joint_state@v0.2 --json
```

The SDK ships a resolved descriptor for every canonical datatype. Supported JSON records and object maps also include Rust, Python and C++ bindings and a per-type lock with the descriptor digest and file hashes. The index reports a reason for each descriptor-only entry. Inspecting one type verifies its files against the installed release before returning its path. Use `--json` for the SDK root, index path and exact records. The paths are relative to `types/` in the index.

Rust uses the SDK’s canonical handle, Python uses the EI SDK’s shared payload registry, and C++ includes `bindings.hpp` with the shipped `sdk/include` headers. Select the exact canonical ID in port declarations. Port carrier and owner admission still determine whether a route can run. Keep package-owned types in their own namespace and generate them with the package command below.

<a id="doc-sdk-package-generated-payload-bindings"></a>

## Generate package-owned payload bindings

Keep one complete [datatype descriptor][doc:sdk.node.node-data-types] in the package source. Generate Rust, Python, and C++ SDK bindings and the portable descriptor from it.

```sh
isos pkg bindings types/calibration.json --output generated-calibration
isos pkg bindings types/calibration.json --output generated-calibration --check
```

Generate each datatype into a fresh directory. `descriptor.json` is the normalized exact descriptor to include in `node_contributions.data_types`. Version 3 of `bindings.lock.json` records the exact type ID and SHA-256 for the descriptor and all three binding files. CI can use `--check` to verify these artifacts, including unchanged version 1 and 2 outputs. To upgrade that output, generate into a fresh directory and update the consuming build to use it.

**Supported shape.** The generator accepts a package-namespaced `json_v1` object descriptor without schema references. A closed record declares fixed properties and sets `additionalProperties: false`. A map declares dynamic keys and has no fixed properties, pattern properties, or composed object shape. Field names start with an ASCII letter and use only ASCII letters, digits or underscores. Rust's `self`, `Self`, `super` and `crate` names are reserved. Fields may be required or optional. A field can be a string, boolean, integer, number, closed record, object map or homogeneous array with one explicit `items` schema. Nested records and maps follow the same shape rules. The binding projection allows up to 16 levels below the root record. It rejects tuple arrays and shapes outside the supported types and finite string choices. SDK validation applies the exact descriptor, including constraints such as `minimum` and `maxItems` and the encoded byte bound. Use the owning SDK's explicit descriptor facilities for other shapes.

**Nullable values.** To allow an explicit JSON `null`, declare a two-element `type` array containing `"null"` and one supported type in either order. This applies to nested fields and array items too. The descriptor root remains an object. A standalone `"type": "null"` and other unions are rejected. Presence still follows the enclosing record's `required` list. A required nullable key may contain `null` and must be present. An optional nullable key can be absent, contain `null`, or contain a value.

This schema fragment requires a nullable `label`, permits an optional nullable `offset`, and permits an optional `readings` array whose items can be null.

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

| Binding | Required nullable field | Optional nullable field |
| --- | --- | --- |
| Rust | The generated module's `Nullable<T>`, with `Null` and `Value(T)` variants | `Option<Nullable<T>>`, with outer `None` for an omitted key |
| Python | `T \| None`, with `None` for explicit null | `NotRequired[T \| None]`. Test key membership to distinguish omission from `None`. |
| C++ | `isos::eos::JsonNullable<T>`, whose `std::optional<T> value` is empty for explicit null | `std::optional<isos::eos::JsonNullable<T>>`, with an empty outer optional for omission |

The three bindings share the exact nullable descriptor. Bindings without typed string choices continue to use the version 3 lock format.

**Finite string choices.** A string field or array item with `enum` containing one to 128 unique strings generates a `Choice1`, `Choice2`, and so on in descriptor field order. For a nullable string declaration, `null` is admitted only when it is listed in the enum. The enclosing record still determines key presence. For example, `{"type":"string","enum":["ready","needs-review"]}` gives Rust `Choice1::ValueReady` and C++ `Choice1{Choice1::Value::ValueReady}`. Python uses `Literal["ready", "needs-review"]`. The encoded values are the original JSON strings. Rust and C++ use readable `Value` names for lowercase tokens. Other spellings or naming collisions use one-based ordinals such as `Value3`. Generation preserves the exact descriptor, and SDK validation still applies its other constraints. A field with an omitted JSON Schema `type` can also use a string `const` or a finite `enum` containing only strings and an optional null. The generator derives the value type from those explicit choices.

**Object maps.** Set `additionalProperties` to a supported value schema for a homogeneous map. A map with `additionalProperties: true`, or with that keyword omitted, keeps arbitrary JSON values. Rust uses `BTreeMap<String, T>`, Python uses `dict[str, T]`, and C++ uses `std::map<std::string, T>`. A root map exposes `fields` in the Rust and C++ `Payload` wrappers and stays a dictionary in Python. C++ uses `isos::eos::JsonValue::parse` to create an owning arbitrary JSON value and `.json()` to read its original bytes. Generated C++ decoding checks map structure, duplicate keys and value types. The descriptor validator applies limits such as `maxProperties`, key constraints and numeric ranges.

An implicit boolean `const` uses the ordinary boolean type. The descriptor validator still enforces the required value.

Typed choices use lock format `isos.package-bindings.v4`. `--check` still verifies existing lock formats byte for byte, including older plain string bindings for enum descriptors. Other enum constraints on explicit supported types continue to use the original field type and exact descriptor validation.

In Rust, include `bindings.rs` as a module with `node-sdk` in the consuming crate's dependencies. Declare `setup.input::<calibration::Payload>("sample")` on an input. Use `Payload::from_value` or `to_value` to validate values at a direct JSON boundary. In Python, load `bindings.py` as a module, declare `setup.input("sample", calibration.CODEC, self.accept)`, and use its `Payload` type in handler annotations. Use `calibration.validate(value)` for a typed direct call. Nested records use binding-local names `Record1`, `Record2` and so on. Arrays use Rust `Vec`, Python `list` and C++ `std::vector`. All three bindings expose the same `TYPE_ID` and `DESCRIPTOR_SHA256`. The normal package build exports the descriptor referenced by the authored node.

In C++, include `bindings.hpp` in a C++17 EOS node target that uses the supplied [native facade][doc:sdk.native]. The header uses that facade and the C++ standard library. For an older scaffold, copy `sdk/isos_node_v1.hpp` and `sdk/isos_node_json.hpp` from a scaffold made by the same CLI that generates the bindings. The generator prints the fully qualified `Payload` name. For the type ID `vendor.test.calibration@v0.1`, declare ports in the scaffold's `node.cpp` with that generated type.

```cpp
#include "generated-calibration/bindings.hpp"

using Calibration =
    isos::bindings::type_76656e646f722e746573742e63616c6962726174696f6e4076302e31::Payload;
constexpr isos::eos::Input<Calibration> sample{"sample"};
constexpr isos::eos::Output<Calibration> measured{"measured"};
```

Use `sample.declaration()` and `measured.declaration()` in the node declaration, and pass a populated `Calibration` instance to `host.emit(measured, value)`. C++ field identifiers use the prefix `field_` and escape each underscore as `Z5f` and each uppercase `Z` as `Z5a`. Integer and number fields use `isos::eos::JsonNumber`, which can hold a signed integer, an unsigned integer, or a finite binary64 value. `encode_json()` serializes a populated record. EOS validates emitted values against the registered schema and byte bound before graph delivery. Use `sample.decode(envelope)` in the native callback or `Calibration::decode_json(bytes)` at a direct JSON boundary. Both return an owned `std::optional<Calibration>` and reject invalid JSON, missing required fields, duplicate or extra fields, incompatible field types and oversized encoded payloads. Direct decoding checks the generated shape and byte bound. The EOS host checks descriptor constraints such as numeric ranges and array limits on admitted graph traffic. The generated header also exposes the exact `DESCRIPTOR_JSON` for inspection.

Run `cargo test --locked -p isos --test package_bindings_cli` with a C++17 compiler and the prepared EI Python interpreter. The test compiles the Rust and C++ bindings, loads the Python binding, and checks descriptor and digest parity for scalar and structured records. It compares omitted keys, explicit null, concrete nullable values, supported and rejected string choices, and typed and arbitrary JSON map values across all three bindings. Run the [native package test][doc:sdk.native] with EOS binaries to exercise nested nullable payload delivery, rejection and Stop using an installed archive.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Package authoring and registry contracts][doc:sdk.package]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: api/package</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Develop an external package](authoring.md)
  - [Package configuration and checkers](configuration.md)
  - [Package contributions](contributions.md)
  - [Package release manifest](manifest.md)
  - [Minimal native release example](native-example.md)
  - [Source build and checked publication](qualification.md)
  - [Package scaffolds](scaffolds.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:project]: <../../../README.md>
[doc:sdk.native]: <../node/native.md>
[doc:sdk.node.node-data-types]: <../type/descriptors.md#doc-sdk-node-node-data-types>
[doc:sdk.package]: <../package.md>
[doc:sdk.package.bindings:zh]: <../../../docs_cn/api/package/bindings_cn.md>
<!-- doc-links:end -->
