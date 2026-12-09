"""Project typed EOS messages and structured validation options at Build time."""

from __future__ import annotations

import math

from contract_manifest import ContractError
from google.protobuf import descriptor_pool, message_factory

NAMES = {
    "integer_minimum": "minimum",
    "integer_maximum": "maximum",
    "id": "$id",
    "dialect": "$schema",
    "primitive_version": "x-island-primitive-version",
    "reference": "$ref",
    "constant": "const",
    "default_value": "default",
    "choices": "enum",
    "exclusive_minimum": "exclusiveMinimum",
    "min_length": "minLength",
    "max_length": "maxLength",
    "content_encoding": "contentEncoding",
    "min_items": "minItems",
    "max_items": "maxItems",
    "unique_items": "uniqueItems",
    "max_properties": "maxProperties",
    "additional_properties": "additionalProperties",
    "additional_values": "additionalProperties",
    "definitions": "$defs",
    "pattern_properties": "patternProperties",
    "all_of": "allOf",
    "any_of": "anyOf",
    "one_of": "oneOf",
    "condition": "if",
    "consequent": "then",
    "alternative": "else",
    "negated": "not",
}
MAPS = {"properties", "definitions", "pattern_properties"}
LISTS = {"all_of", "any_of", "one_of"}
SINGLES = {
    "items",
    "additional_values",
    "condition",
    "consequent",
    "alternative",
    "negated",
}


def literal(value):
    selected = value.WhichOneof("value")
    if selected is None:
        raise ContractError("JSON literal must select a value")
    if selected == "null_value":
        if not value.null_value:
            raise ContractError("null_value must be true")
        return None
    result = getattr(value, selected)
    if selected == "number":
        if not math.isfinite(result):
            raise ContractError("nonfinite JSON literal")
        return int(result) if result == int(result) else result
    return result


def constraints(rules):
    """Render structured predicates; never parse authored schema JSON strings."""
    result = {}
    for field, value in rules.ListFields():
        name = field.name
        target = NAMES.get(name, name)
        if target in result:
            raise ContractError(f"duplicate constraint for {target}")
        if name in {"omit_type", "type_array", "nullable_any_of"}:
            continue
        if name == "types":
            types = [rules.Type.Name(item).lower() for item in value]
            if "unspecified" in types or len(types) != len(set(types)):
                raise ContractError("invalid JSON type union")
            result["type"] = types if rules.type_array or len(types) > 1 else types[0]
        elif name in {"constant", "default_value"}:
            result[target] = literal(value)
        elif name == "choices":
            result[target] = [literal(item) for item in value]
        elif name in MAPS:
            result[target] = {
                key: constraints(child) for key, child in sorted(value.items())
            }
        elif name in LISTS:
            result[target] = [constraints(child) for child in value]
        elif name in SINGLES:
            if target in result:
                raise ContractError("duplicate additionalProperties rules")
            result[target] = constraints(value)
        elif name == "required":
            if len(value) != len(set(value)):
                raise ContractError("duplicate required key")
            result[target] = list(value)
        else:
            if isinstance(value, float) and not math.isfinite(value):
                raise ContractError("nonfinite JSON constraint")
            result[target] = (
                int(value)
                if isinstance(value, float) and value == int(value)
                else value
            )
    return result


class Projection:
    def __init__(self, files):
        self.pool = descriptor_pool.DescriptorPool()
        pending = list(files.file)
        loaded = set()
        while pending:
            remaining = []
            for source in pending:
                if not set(source.dependency).issubset(loaded):
                    remaining.append(source)
                    continue
                try:
                    self.pool.Add(source)
                    # protobuf 3.20 resolves pool entries lazily.
                    self.pool.FindFileByName(source.name)
                    loaded.add(source.name)
                except (TypeError, KeyError):
                    remaining.append(source)
            if len(remaining) == len(pending):
                raise ContractError("missing or inconsistent descriptor imports")
            pending = remaining
        try:
            self.extensions = {
                name: self.pool.FindExtensionByName("island.eos.v1." + name)
                for name in (
                    "object_rules",
                    "field_rules",
                    "json_schema_path",
                    "json_definition",
                )
            }
        except KeyError as error:
            raise ContractError(
                "import options/schema.proto before declaring EOS payloads"
            ) from error
        self.legacy_factory = None
        if not hasattr(message_factory, "GetMessageClass"):
            self.legacy_factory = message_factory.MessageFactory(self.pool)
            self.legacy_factory.GetMessages([source.name for source in files.file])
        self.messages = {}

        def collect(prefix, message):
            self.messages[prefix + "." + message.name] = message
            for child in message.nested_type:
                collect(prefix + "." + message.name, child)

        for source in files.file:
            for message in source.message_type:
                collect("." + source.package, message)

    def option(self, options, name):
        extension = self.extensions[name]
        # Root contract tooling pins protobuf 3.20.3; EI uses the newer API.
        modern = getattr(message_factory, "GetMessageClass", None)
        cls = (
            modern(extension.containing_type)
            if modern is not None
            else self.legacy_factory.GetPrototype(extension.containing_type)
        )
        return cls.FromString(options.SerializeToString()).Extensions[extension]

    def message(self, name, stack=()):
        if name in stack or len(stack) > 32:
            raise ContractError("recursive or deeply nested EOS JSON message")
        message = self.messages[name]
        rules = self.option(message.options, "object_rules")
        result = constraints(rules)
        if message.options.map_entry or any(
            not field.proto3_optional and field.HasField("oneof_index")
            for field in message.field
        ):
            raise ContractError(
                "EOS shared JSON messages do not project maps or oneofs"
            )
        if message.field or (not rules.types and not rules.omit_type):
            if "properties" in result or "type" in result:
                raise ContractError("object structure must come from Protobuf fields")
            result["type"] = "object"
            properties = {}
            for field in message.field:
                key = field.json_name or field.name
                if key in properties:
                    raise ContractError("duplicate JSON field name")
                properties[key] = self.field(field, (*stack, name))
            if properties:
                result["properties"] = properties
            if set(result.get("required", [])) - properties.keys():
                raise ContractError("required key has no Protobuf field")
        definitions = {}
        for child in message.nested_type:
            key = self.option(child.options, "json_definition")
            if key:
                if key in definitions:
                    raise ContractError("duplicate JSON definition")
                definitions[key] = self.message(name + "." + child.name, (*stack, name))
        if definitions:
            if "$defs" in result:
                raise ContractError(
                    "definitions must come from nested Protobuf messages"
                )
            result["$defs"] = definitions
        return result

    def field(self, field, stack):
        rules = self.option(field.options, "field_rules")
        result = constraints(rules)
        if field.label == field.LABEL_REPEATED:
            item_rules = rules.items
            item = self.value(field, item_rules, stack)
            if "type" in result:
                raise ContractError("repeated field type comes from Protobuf")
            result.update(type="array", items=item)
        else:
            result = self.value(field, rules, stack)
        return result

    def value(self, field, rules, stack):
        result = constraints(rules)
        kinds = {
            field.TYPE_STRING: "string",
            field.TYPE_DOUBLE: "number",
            field.TYPE_FLOAT: "number",
            field.TYPE_BOOL: "boolean",
            field.TYPE_INT32: "integer",
            field.TYPE_INT64: "integer",
            field.TYPE_UINT32: "integer",
            field.TYPE_UINT64: "integer",
            field.TYPE_SINT32: "integer",
            field.TYPE_SINT64: "integer",
            field.TYPE_FIXED32: "integer",
            field.TYPE_FIXED64: "integer",
            field.TYPE_SFIXED32: "integer",
            field.TYPE_SFIXED64: "integer",
        }
        if field.type == field.TYPE_MESSAGE:
            if field.type_name == ".google.protobuf.Value":
                if not any(
                    key in result for key in ("type", "$ref", "anyOf", "enum", "const")
                ):
                    raise ContractError("Value requires explicit finite JSON meaning")
                kind = None
            elif field.type_name == ".google.protobuf.Struct":
                kind = "object"
            elif "$ref" in result:
                kind = None
                target = self.messages[field.type_name]
                definition = self.option(target.options, "json_definition")
                if result["$ref"] != "#/$defs/" + definition:
                    raise ContractError("reference does not match the Protobuf message")
            else:
                if result:
                    raise ContractError(
                        "nested object constraints belong beside its message"
                    )
                return self.message(field.type_name, stack)
        else:
            kind = kinds.get(field.type)
            if kind is None:
                raise ContractError("unsupported EOS JSON field type")
        if kind:
            numeric = {"minimum", "maximum", "exclusiveMinimum"}
            textual = {"minLength", "maxLength", "pattern", "format", "contentEncoding"}
            if numeric.intersection(result) and kind not in {"number", "integer"}:
                raise ContractError(
                    "numeric constraint conflicts with Protobuf field type"
                )
            if textual.intersection(result) and kind != "string":
                raise ContractError(
                    "string constraint conflicts with Protobuf field type"
                )
            if rules.omit_type and not {"const", "enum"}.intersection(result):
                raise ContractError(
                    "omitting a field type requires finite literal choices"
                )
            explicit = result.get("type", kind)
            allowed = explicit if isinstance(explicit, list) else [explicit]
            if kind not in allowed or any(t not in (kind, "null") for t in allowed):
                raise ContractError(
                    "JSON annotation conflicts with Protobuf field type"
                )
            literal_types = set(allowed)
            if rules.nullable_any_of:
                literal_types.add("null")
            literals = result.get("enum", []) + (
                [result["const"]] if "const" in result else []
            )
            for value in literals:
                if value is None:
                    matches = "null" in literal_types
                elif isinstance(value, bool):
                    matches = "boolean" in literal_types
                elif isinstance(value, str):
                    matches = "string" in literal_types
                else:
                    matches = "number" in literal_types or (
                        "integer" in literal_types and value == int(value)
                    )
                if not matches:
                    raise ContractError("literal conflicts with Protobuf field type")
            if not rules.omit_type:
                result["type"] = explicit
        if rules.nullable_any_of:
            # Keep legacy schema identity while deriving the non-null type above.
            defaults = {
                k: result.pop(k)
                for k in ("default", "description", "title")
                if k in result
            }
            result = {**defaults, "anyOf": [result, {"type": "null"}]}
        return result
