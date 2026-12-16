"""Offline identity, reference and fingerprint checks for catalogued contracts.

This checker never resolves a reference over the network. The lock conservatively
pins complete canonical JSON values; it does not infer semantic compatibility.
"""

from __future__ import annotations

import hashlib
import json
import re
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any
from urllib.parse import unquote, urldefrag, urljoin, urlparse

ROOT = Path(__file__).resolve().parents[1]
SOURCE_CONTRACTS = ROOT / "contract"
GENERATED_EOS_SCHEMAS = ROOT / "data/generated/contracts/installer/schemas"
EOS_SCHEMA_SECTIONS = ("actions", "body", "world")
EOS_SCHEMA_FILES = ("eos.manifest.json", "north-http.openapi.json")


def checkout_eos_schemas(root: Path) -> Path | None:
    return GENERATED_EOS_SCHEMAS if root.resolve() == SOURCE_CONTRACTS else None


CLIENT_SCHEMA_FILES = {
    "client-models.v0.1.6.json",
    "client-models.v0.1.7.json",
    "client-models.v0.1.8.json",
    "client-models.v0.1.9.json",
    "client-models.v0.1.10.json",
    "packages-models.v0.1.5.json",
    "text-monitor.v0.2.0.json",
    "text-monitor.v0.3.0.json",
    "monitor-models.v0.2.0.json",
    "model-request-trace.v0.1.0.json",
}


def generated_schema_path(path: Path) -> Path | None:
    """Map a logical contract path to its location in the shared build output."""
    parts = path.parts
    if (
        len(parts) == 3
        and parts[:2] == ("schemas", "isos")
        and parts[2] in CLIENT_SCHEMA_FILES
    ):
        return Path(*parts[1:])
    if (
        len(parts) >= 2
        and parts[0] == "schemas"
        and (parts[1] in EOS_SCHEMA_SECTIONS or parts[1] in EOS_SCHEMA_FILES)
    ):
        return Path(*parts[1:])
    return None


LOCK_NAME = "manifest.lock.json"
DIGEST = re.compile(r"^[0-9a-f]{64}$")
DIALECT = "https://json-schema.org/draft/2020-12/schema"
MAX_JSON_BYTES = 16 * 1024 * 1024
MAX_DEPTH = 128
MAX_NODES = 200000
SINGLE_SCHEMAS = {
    "additionalItems",
    "additionalProperties",
    "contains",
    "contentSchema",
    "else",
    "if",
    "items",
    "not",
    "propertyNames",
    "then",
    "unevaluatedItems",
    "unevaluatedProperties",
}
MAP_SCHEMAS = {
    "$defs",
    "definitions",
    "dependentSchemas",
    "patternProperties",
    "properties",
}
LIST_SCHEMAS = {"allOf", "anyOf", "oneOf", "prefixItems"}


def check_tree_budget(value: Any) -> None:
    stack = [(value, 0)]
    nodes = 0
    while stack:
        item, depth = stack.pop()
        nodes += 1
        if depth > MAX_DEPTH or nodes > MAX_NODES:
            raise ValueError("JSON nesting or node budget exceeded")
        if isinstance(item, dict):
            stack.extend((child, depth + 1) for child in item.values())
        elif isinstance(item, list):
            stack.extend((child, depth + 1) for child in item)


def child_pointer(pointer: str, key: str) -> str:
    return pointer + "/" + key.replace("~", "~0").replace("/", "~1")


def _pairs(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
    result: dict[str, Any] = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate JSON key: {key!r}")
        result[key] = value
    return result


def load_json(path: Path) -> Any:
    def invalid(value: str) -> None:
        raise ValueError(f"non-finite JSON number: {value}")

    try:
        with path.open("rb") as source:
            raw = source.read(MAX_JSON_BYTES + 1)
        if len(raw) > MAX_JSON_BYTES:
            raise ValueError("JSON byte budget exceeded")
        value = json.loads(
            raw.decode("utf-8"),
            object_pairs_hook=_pairs,
            parse_constant=invalid,
        )
        check_tree_budget(value)
        return value
    except (ValueError, UnicodeError, RecursionError) as error:
        raise ValueError(f"{path}: {error}") from error


def fingerprint(value: Any) -> str:
    """Hash canonical JSON values independently of indentation and key ordering."""
    return hashlib.sha256(
        json.dumps(
            value,
            sort_keys=True,
            ensure_ascii=False,
            allow_nan=False,
            separators=(",", ":"),
        ).encode()
    ).hexdigest()


@dataclass
class Resource:
    identity: str
    path: str
    pointer: str
    value: Any
    origin: str
    anchors: dict[str, Any] = field(default_factory=dict)
    anchor_pointers: dict[str, str] = field(default_factory=dict)


class SchemaIndex:
    def __init__(
        self, root: Path, documents: dict[str, Any], origins: dict[str, str]
    ) -> None:
        self.root = root.resolve()
        self.documents = documents
        self.by_id: dict[str, Resource] = {}
        self.locations: dict[str, list[str]] = {}
        self.authored_ids: set[str] = set()
        self.references: list[tuple[Resource, str, bool]] = []
        self.schema_locations: set[tuple[str, str]] = set()
        for path, document in sorted(documents.items()):
            resource = Resource(
                (self.root / path).as_uri(), path, "", document, origins[path]
            )
            check_tree_budget(document)
            if isinstance(document, dict) and "openapi" in document:
                self._visit_openapi(document, resource, "")
            else:
                self._visit(document, resource, "")
        for resource, reference, require_schema in self.references:
            self._resolve(resource, reference, require_schema=require_schema)

    def _visit(self, value: Any, resource: Resource, pointer: str) -> None:
        if not isinstance(value, (dict, bool)):
            raise ValueError(  # noqa: TRY004 - malformed contract document
                f"{resource.path}{pointer}: schema location requires an object or boolean"
            )
        self.schema_locations.add((resource.path, pointer))
        if isinstance(value, dict):
            if "$schema" in value and value["$schema"] != DIALECT:
                raise ValueError(
                    f"{resource.path}{pointer}: unsupported schema dialect"
                )
            if "$id" in value:
                identity = value["$id"]
                if (
                    not isinstance(identity, str)
                    or not identity
                    or "#" in identity
                    or any(
                        character.isspace() or ord(character) < 32
                        for character in identity
                    )
                ):
                    raise ValueError(f"{resource.path}{pointer}: invalid schema $id")
                identity = (
                    urljoin(resource.identity, identity)
                    if urlparse(resource.identity).scheme != "file"
                    else identity
                )
                candidate = Resource(
                    identity, resource.path, pointer, value, resource.origin
                )
                previous = self.by_id.get(identity)
                if previous is not None and fingerprint(previous.value) != fingerprint(
                    value
                ):
                    raise ValueError(
                        f"conflicting schema identity {identity!r}: {previous.path} and {resource.path}"
                    )
                if resource.origin == "authored" and identity in self.authored_ids:
                    raise ValueError(f"duplicate authored schema identity {identity!r}")
                if resource.origin == "authored":
                    self.authored_ids.add(identity)
                if previous is None or candidate.origin == "authored":
                    self.by_id[identity] = candidate
                self.locations.setdefault(identity, []).append(
                    f"{resource.path}#{pointer}"
                )
                resource = candidate
                self._check_schema(value, resource)
            elif "$schema" in value:
                raise ValueError(f"{resource.path}{pointer}: schema requires $id")
            for anchor_name in ("$anchor", "$dynamicAnchor"):
                if anchor_name in value:
                    anchor = value[anchor_name]
                    if (
                        not isinstance(anchor, str)
                        or not re.fullmatch(r"[A-Za-z_][-A-Za-z0-9._]*", anchor)
                        or anchor in resource.anchors
                    ):
                        raise ValueError(
                            f"{resource.path}{pointer}: invalid or duplicate schema anchor"
                        )
                    resource.anchors[anchor] = value
                    resource.anchor_pointers[anchor] = pointer
            for keyword in ("$ref", "$dynamicRef"):
                if keyword in value:
                    reference = value[keyword]
                    if not isinstance(reference, str):
                        raise ValueError(
                            f"{resource.path}{pointer}: {keyword} must be a string"
                        )
                    self.references.append((resource, reference, True))
            if "$recursiveRef" in value:
                raise ValueError(
                    f"{resource.path}{pointer}: $recursiveRef is unsupported in the selected dialect"
                )
            for key in SINGLE_SCHEMAS & value.keys():
                self._visit(value[key], resource, child_pointer(pointer, key))
            for key in MAP_SCHEMAS & value.keys():
                if isinstance(value[key], dict):
                    for name, child in value[key].items():
                        self._visit(
                            child,
                            resource,
                            child_pointer(child_pointer(pointer, key), name),
                        )
            for key in LIST_SCHEMAS & value.keys():
                if isinstance(value[key], list):
                    for index, child in enumerate(value[key]):
                        self._visit(
                            child,
                            resource,
                            child_pointer(child_pointer(pointer, key), str(index)),
                        )

    def _visit_openapi(self, value: Any, resource: Resource, pointer: str) -> None:
        """Visit explicit OpenAPI schema locations and structural Reference objects.

        Example/default/enum/extension data are never interpreted as schemas or
        references. Schema objects themselves use the JSON Schema walker above.
        """
        if isinstance(value, dict):
            if "$ref" in value:
                if not isinstance(value["$ref"], str):
                    raise ValueError(f"{resource.path}{pointer}: $ref must be a string")
                self.references.append((resource, value["$ref"], False))
            for key, child in value.items():
                location = child_pointer(pointer, key)
                if key in {
                    "example",
                    "examples",
                    "default",
                    "enum",
                    "const",
                } or key.startswith("x-"):
                    continue
                if key == "schema":
                    self._visit(child, resource, location)
                elif (
                    pointer == "/components"
                    and key == "schemas"
                    and isinstance(child, dict)
                ):
                    for name, schema in child.items():
                        self._visit(schema, resource, child_pointer(location, name))
                else:
                    self._visit_openapi(child, resource, location)
        elif isinstance(value, list):
            for index, child in enumerate(value):
                self._visit_openapi(child, resource, child_pointer(pointer, str(index)))

    @staticmethod
    def _check_schema(value: dict[str, Any], resource: Resource) -> None:
        try:
            from jsonschema import Draft202012Validator

            Draft202012Validator.check_schema(value)
        except ImportError as error:
            raise ValueError(
                "schema validation requires jsonschema; use the prepared EI Python environment"
            ) from error
        except Exception as error:
            raise ValueError(
                f"{resource.path}{resource.pointer}: malformed JSON Schema: {error}"
            ) from error

    def _resolve(
        self, source: Resource, reference: str, *, require_schema: bool = True
    ) -> None:
        target_name, fragment = urldefrag(reference)
        target = source
        if target_name:
            target = self.by_id.get(target_name) or self.by_id.get(
                urljoin(source.identity, target_name)
            )
            if target is None:
                parsed = urlparse(target_name)
                if parsed.scheme or parsed.netloc or parsed.query:
                    raise ValueError(
                        f"{source.path}: unresolved external $ref {reference!r}; network resolution is disabled"
                    )
                target_path = (self.root / source.path).parent / unquote(target_name)
                try:
                    relative = target_path.resolve().relative_to(self.root).as_posix()
                except ValueError as error:
                    raise ValueError(
                        f"{source.path}: $ref escapes contract root: {reference!r}"
                    ) from error
                if relative not in self.documents:
                    raise ValueError(
                        f"{source.path}: unresolved local $ref {reference!r}"
                    )
                document = self.documents[relative]
                target = (
                    self.by_id.get(document.get("$id"))
                    if isinstance(document, dict)
                    else None
                )
                target = target or Resource(
                    target_path.as_uri(), relative, "", document, ""
                )
        if not fragment:
            if (
                require_schema
                and (target.path, target.pointer) not in self.schema_locations
            ):
                raise ValueError(
                    f"{source.path}: $ref does not target a schema location: {reference!r}"
                )
            return
        fragment = unquote(fragment)
        if not fragment.startswith("/"):
            if fragment not in target.anchors:
                raise ValueError(f"{source.path}: unresolved anchor $ref {reference!r}")
            if (
                require_schema
                and (target.path, target.anchor_pointers[fragment])
                not in self.schema_locations
            ):
                raise ValueError(
                    f"{source.path}: $ref does not target a schema location: {reference!r}"
                )
            return
        value = target.value
        resolved_pointer = target.pointer
        try:
            for token in fragment[1:].split("/"):
                if re.search(r"~(?![01])", token):
                    raise ValueError("invalid pointer escape")
                token = token.replace("~1", "/").replace("~0", "~")
                resolved_pointer = child_pointer(resolved_pointer, token)
                if isinstance(value, list):
                    if not re.fullmatch(r"0|[1-9][0-9]*", token):
                        raise ValueError("invalid array index")
                    value = value[int(token)]
                else:
                    value = value[token]
        except (KeyError, IndexError, ValueError, TypeError) as error:
            raise ValueError(
                f"{source.path}: unresolved pointer $ref {reference!r}"
            ) from error
        if require_schema and (
            (target.path, resolved_pointer) not in self.schema_locations
            or not isinstance(value, (dict, bool))
        ):
            raise ValueError(
                f"{source.path}: $ref does not target a schema location: {reference!r}"
            )


HARDWARE_FIELDS_SCHEMA = "foundation/schemas/node/hardware_fields.v0.2.schema.json"
HARDWARE_FIELD_EMBEDDINGS = {
    "base_state.v0.2": {"sample": "sample"},
    "gripper_state.v0.2": {"sample": "sample"},
    "image_frame.v0.2": {"sample": "sample"},
    "joint_channels.v0.1": {"sample": "sample"},
    "joint_state.v0.2": {"sample": "sample"},
    "pose_state.v0.2": {
        "sample": "sample",
        "position_m": "position_m",
        "orientation_xyzw": "orientation_xyzw",
    },
    "end_effector_pose_command.v0.1": {
        "position_m": "position_m",
        "orientation_quat_xyzw": "orientation_xyzw",
    },
}


def check_hardware_fields(schemas: dict[str, Any]) -> None:
    """Check frozen inline embeddings against the shared field definitions."""
    if HARDWARE_FIELDS_SCHEMA not in schemas:
        return
    shared = schemas[HARDWARE_FIELDS_SCHEMA].get("$defs", {})
    for name, fields in HARDWARE_FIELD_EMBEDDINGS.items():
        path = f"foundation/schemas/node/{name}.schema.json"
        properties = schemas.get(path, {}).get("properties", {})
        for property_name, definition in fields.items():
            if definition not in shared or fingerprint(
                properties.get(property_name)
            ) != fingerprint(shared[definition]):
                raise ValueError(
                    f"{path}: properties.{property_name} differs from "
                    f"{HARDWARE_FIELDS_SCHEMA}#/$defs/{definition}; "
                    "preserve the published schema and use a new identity for changed fields"
                )


def contract_artifact(root: Path, path: Path, generated: Path | None) -> Path:
    if generated is not None and (relative := generated_schema_path(path)) is not None:
        return generated / relative
    return root / path


def build_lock(
    root: Path, assigned: dict[str, str], catalogs: list[dict[str, Any]]
) -> dict[str, Any]:
    generated = checkout_eos_schemas(root)
    by_catalog = {entry["id"]: entry for entry in catalogs}
    documents = {
        path: load_json(contract_artifact(root, Path(path), generated))
        for path in assigned
        if path.endswith(".json") and path != LOCK_NAME
    }
    if "schemas/eos.manifest.json" in documents:
        if __package__:
            from .contract_manifest import build_manifest
        else:
            from contract_manifest import build_manifest
        if documents["schemas/eos.manifest.json"] != build_manifest(
            generated or root / "schemas"
        ):
            raise ValueError(
                "EOS generated schema manifest is stale or has invalid digests"
            )
    schema_documents: dict[str, Any] = {}
    for path, value in documents.items():
        kind = by_catalog[assigned[path]]["kind"]
        if (
            kind
            not in {
                "graph-schema",
                "json-schema",
                "generated-json-schema",
                "generated-openapi",
            }
            or path == "schemas/eos.manifest.json"
        ):
            continue
        if kind != "generated-openapi" and (
            not isinstance(value, dict) or "$schema" not in value or "$id" not in value
        ):
            raise ValueError(
                f"{path}: canonical schema requires object root, $schema and $id"
            )
        schema_documents[path] = value
    origins = {path: by_catalog[assigned[path]]["origin"] for path in schema_documents}
    schemas = SchemaIndex(root, schema_documents, origins)
    check_hardware_fields(schema_documents)
    artifacts = []
    for path, catalog in sorted(assigned.items()):
        if path == LOCK_NAME:
            continue
        digest = (
            fingerprint(documents[path])
            if path in documents
            else hashlib.sha256((root / path).read_bytes()).hexdigest()
        )
        artifacts.append({"path": path, "catalog": catalog, "sha256": digest})
    return {
        "format_version": 1,
        "catalog_sha256": fingerprint(load_json(root / "catalog.json")),
        "artifacts": artifacts,
        "schemas": [
            {
                "id": identity,
                "sha256": fingerprint(resource.value),
                "locations": sorted(schemas.locations[identity]),
            }
            for identity, resource in sorted(schemas.by_id.items())
        ],
    }


def check_pins(
    previous: Any, current: dict[str, Any], *, retired: frozenset[str] = frozenset()
) -> None:
    """Refuse silently rewriting/removing an already published schema identity."""
    if (
        not isinstance(previous, dict)
        or set(previous) != {"format_version", "catalog_sha256", "artifacts", "schemas"}
        or type(previous["format_version"]) is not int
        or previous["format_version"] != 1
    ):
        raise ValueError("invalid contract lock format")
    if not isinstance(previous["catalog_sha256"], str) or not DIGEST.fullmatch(
        previous["catalog_sha256"]
    ):
        raise ValueError("invalid contract lock catalog digest")
    if not isinstance(previous["artifacts"], list) or not isinstance(
        previous["schemas"], list
    ):
        raise ValueError("invalid contract lock entries")  # noqa: TRY004 - malformed wire document
    for section, key, expected_keys in (
        ("artifacts", "path", {"path", "catalog", "sha256"}),
        ("schemas", "id", {"id", "sha256", "locations"}),
    ):
        seen: set[str] = set()
        for entry in previous[section]:
            if (
                not isinstance(entry, dict)
                or set(entry) != expected_keys
                or not isinstance(entry[key], str)
                or entry[key] in seen
                or not isinstance(entry["sha256"], str)
                or not DIGEST.fullmatch(entry["sha256"])
            ):
                raise ValueError(f"invalid or duplicate contract lock {section} entry")
            if section == "artifacts":
                if (
                    not isinstance(entry["catalog"], str)
                    or Path(entry["path"]).is_absolute()
                    or ".." in Path(entry["path"]).parts
                ):
                    raise ValueError("invalid contract lock artifact path or catalog")
            elif (
                not isinstance(entry["locations"], list)
                or not entry["locations"]
                or any(not isinstance(location, str) for location in entry["locations"])
                or len(entry["locations"]) != len(set(entry["locations"]))
            ):
                raise ValueError("invalid contract lock schema locations")
            seen.add(entry[key])
    identities = {entry["id"]: entry["sha256"] for entry in current["schemas"]}
    for entry in previous["schemas"]:
        if entry["id"] in retired and entry["id"] not in identities:
            continue
        if identities.get(entry["id"]) != entry["sha256"]:
            raise ValueError(
                f"pinned schema identity changed or removed: {entry['id']}; publish a new identity and preserve the old definition"
            )


def verify_lock(
    root: Path,
    current: dict[str, Any],
    *,
    write: bool = False,
    retired: frozenset[str] = frozenset(),
) -> None:
    path = root / LOCK_NAME
    previous = load_json(path) if path.exists() else None
    if previous is not None:
        check_pins(previous, current, retired=retired)
    if write:
        path.write_text(
            json.dumps(current, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
        )
    elif previous != current:
        raise ValueError(
            "contract lock is absent or stale; run scripts/check_contract_catalog.py --write-lock after reviewing changes"
        )
