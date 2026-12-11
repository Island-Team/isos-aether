"""Offline contract identity/reference and immutable fingerprint regression tests."""

import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from scripts.shared_contracts import (
    SchemaIndex,
    build_lock,
    check_hardware_fields,
    check_pins,
    fingerprint,
    load_json,
    verify_lock,
)

DIALECT = "https://json-schema.org/draft/2020-12/schema"


def schema(identity="test.schema.v1", **fields):
    return {"$schema": DIALECT, "$id": identity, "type": "object", **fields}


class SharedContractTests(unittest.TestCase):
    def index(self, documents, origins=None):
        return SchemaIndex(
            Path("contract"),
            documents,
            origins or {key: "authored" for key in documents},
        )

    def test_canonical_fingerprint_ignores_key_order(self):
        self.assertEqual(
            fingerprint({"a": 1, "b": [True]}), fingerprint({"b": [True], "a": 1})
        )
        self.assertNotEqual(fingerprint({"a": 1}), fingerprint({"a": "1"}))

    def test_shared_hardware_fields_match_their_immutable_embeddings(self):
        root = Path(__file__).resolve().parents[1] / "contract"
        schemas = {
            path.relative_to(root).as_posix(): load_json(path)
            for path in (root / "foundation/schemas/node").glob("*.schema.json")
        }
        check_hardware_fields(schemas)
        for name, property_name in (
            ("image_frame.v0.2", "sample"),
            ("end_effector_pose_command.v0.1", "position_m"),
            ("end_effector_pose_command.v0.1", "orientation_quat_xyzw"),
        ):
            with self.subTest(property_name=property_name):
                properties = schemas[f"foundation/schemas/node/{name}.schema.json"]["properties"]
                original = properties.pop(property_name)
                with self.assertRaisesRegex(
                    ValueError, rf"properties\.{property_name} differs"
                ):
                    check_hardware_fields(schemas)
                properties[property_name] = original

    def test_duplicate_and_conflicting_ids(self):
        with self.assertRaisesRegex(ValueError, "duplicate authored"):
            self.index({"a.json": schema(), "b.json": schema()})
        with self.assertRaisesRegex(ValueError, "conflicting schema identity"):
            self.index({"a.json": schema(), "b.json": schema(required=["x"])})
        self.index(
            {
                "a.json": schema(),
                "copy.json": {
                    "openapi": "3.1.0",
                    "components": {"schemas": {"example": schema()}},
                },
            },
            {"a.json": "authored", "copy.json": "generated"},
        )

    def test_invalid_schema_and_reference_types(self):
        for document in (
            schema(type="wrong"),
            schema(required="x"),
            schema(**{"$ref": 4}),
            {"$schema": DIALECT},
        ):
            with self.subTest(document=document), self.assertRaises(ValueError):
                self.index({"a.json": document})

    def test_local_pointer_id_and_anchor_references(self):
        self.index(
            {
                "a.json": schema(
                    properties={
                        "first": {"$ref": "b.json#/$defs/Item"},
                        "second": {"$ref": "test.b.v1#entry"},
                    }
                ),
                "b.json": schema(
                    "test.b.v1",
                    **{"$defs": {"Item": {"$anchor": "entry", "type": "number"}}},
                ),
            }
        )
        self.index(
            {
                "nested.json": schema(
                    **{
                        "$defs": {
                            "nested": {
                                "$id": "test.nested.v1",
                                "$defs": {"x": {"type": "number"}},
                                "$ref": "#/$defs/x",
                            }
                        }
                    }
                )
            }
        )

    def test_unresolved_remote_and_escaping_references_reject_offline(self):
        for reference in (
            "https://invalid.example/schema.json",
            "missing.json",
            "../../outside.json",
            "#/$defs/missing",
            "#missing",
            "#/items/-1",
            "#/properties/x~4",
        ):
            with (
                self.subTest(reference=reference),
                self.assertRaisesRegex(ValueError, "unresolved|escapes"),
            ):
                self.index({"a.json": schema(**{"$ref": reference})})

    def test_duplicate_json_keys_and_nonfinite_numbers(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "bad.json"
            for text in ('{"a": 1, "a": 2}', '{"a": NaN}'):
                path.write_text(text)
                with self.assertRaises(ValueError):
                    load_json(path)

    def test_lock_refresh_pins_schema_identity_and_detects_artifact_changes(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            catalog = [{"id": "schemas", "origin": "authored", "kind": "json-schema"}]
            (root / "catalog.json").write_text(json.dumps(catalog))
            (root / "a.json").write_text(json.dumps(schema()))
            assigned = {"a.json": "schemas"}
            first = build_lock(root, assigned, catalog)
            verify_lock(root, first, write=True)
            verify_lock(root, first)
            (root / "a.json").write_text(json.dumps(schema(), indent=4))
            self.assertEqual(first, build_lock(root, assigned, catalog))
            (root / "b.json").write_text(json.dumps(schema("test.b.v1")))
            second = build_lock(root, {**assigned, "b.json": "schemas"}, catalog)
            with self.assertRaisesRegex(ValueError, "stale"):
                verify_lock(root, second)
            verify_lock(root, second, write=True)
            modified = json.loads(json.dumps(second))
            modified["schemas"][0]["sha256"] = "a" * 64
            with self.assertRaisesRegex(ValueError, "pinned schema identity"):
                check_pins(second, modified)
            with self.assertRaisesRegex(ValueError, "pinned schema identity"):
                check_pins(second, {**second, "schemas": []})
            retired_id = second["schemas"][0]["id"]
            remaining = {**second, "schemas": second["schemas"][1:]}
            check_pins(second, remaining, retired=frozenset({retired_id}))
            with self.assertRaisesRegex(ValueError, "pinned schema identity"):
                check_pins(second, modified, retired=frozenset({retired_id}))

    def test_literal_keyword_data_do_not_define_resources_or_references(self):
        literal = {
            "$id": "literal",
            "$ref": "https://example.invalid/not-a-schema",
            "$dynamicRef": "#unknown",
        }
        index = self.index(
            {
                "a.json": schema(
                    const=literal, enum=[literal], examples=[literal], default=literal
                )
            }
        )
        self.assertEqual(set(index.by_id), {"test.schema.v1"})
        self.assertEqual(index.references, [])
        self.index(
            {
                "openapi.json": {
                    "openapi": "3.1.0",
                    "components": {"schemas": {"Example": schema()}},
                    "paths": {
                        "/example": {
                            "get": {
                                "responses": {
                                    "200": {
                                        "content": {
                                            "application/json": {
                                                "schema": {
                                                    "$ref": "#/components/schemas/Example"
                                                },
                                                "example": literal,
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    },
                }
            },
            {"openapi.json": "generated"},
        )

    def test_refs_must_target_actual_schema_locations(self):
        for reference in ("#/title", "#/const", "#/enum/0"):
            with (
                self.subTest(reference=reference),
                self.assertRaisesRegex(ValueError, "schema location"),
            ):
                self.index(
                    {
                        "a.json": schema(
                            title="title", const={}, enum=[{}], **{"$ref": reference}
                        )
                    }
                )
        self.index(
            {
                "a.json": schema(
                    **{"$defs": {"allowed": True}, "$ref": "#/$defs/allowed"}
                )
            }
        )
        self.index(
            {"a.json": schema(**{"$dynamicAnchor": "node", "$dynamicRef": "#node"})}
        )
        with self.assertRaisesRegex(ValueError, "unsupported"):
            self.index({"a.json": schema(**{"$recursiveRef": "#"})})

    def test_bounded_nesting_fails_without_recursion_traceback(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "deep.json"
            path.write_text("[" * 200 + "0" + "]" * 200)
            with self.assertRaisesRegex(ValueError, "nesting"):
                load_json(path)
            path.write_text("[" * 2000 + "0" + "]" * 2000)
            with self.assertRaises(ValueError):
                load_json(path)


class CatalogSchemaClassificationTests(unittest.TestCase):
    def test_fixtures_are_not_interpreted_as_schema_resources(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            catalogs = [
                {"id": "fixtures", "origin": "authored", "kind": "wire-fixture"}
            ]
            (root / "catalog.json").write_text(json.dumps(catalogs))
            (root / "sample.json").write_text(
                json.dumps(
                    {"$id": "literal test data", "$ref": "https://example.invalid"}
                )
            )
            result = build_lock(root, {"sample.json": "fixtures"}, catalogs)
            self.assertEqual(result["schemas"], [])

    def test_schema_catalog_cannot_hide_missing_identity_or_dialect(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            catalogs = [{"id": "schemas", "origin": "authored", "kind": "json-schema"}]
            (root / "catalog.json").write_text(json.dumps(catalogs))
            (root / "bad.json").write_text('{"type":"object"}')
            with self.assertRaisesRegex(ValueError, "canonical schema requires"):
                build_lock(root, {"bad.json": "schemas"}, catalogs)


class BaselineContractLockTests(unittest.TestCase):
    def test_manual_schema_and_lock_rewrite_cannot_replace_published_identity(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory) / "contract"
            root.mkdir()
            catalog = {
                "format_version": 1,
                "catalogs": [
                    {
                        "id": "schemas",
                        "kind": "json-schema",
                        "owner": "isos",
                        "consumers": ["ei"],
                        "domains": ["schema"],
                        "paths": ["*.schema.json"],
                        "purpose": "Test shared schemas.",
                        "origin": "authored",
                    },
                    {
                        "id": "manifest",
                        "kind": "contract-manifest",
                        "owner": "isos",
                        "consumers": ["ei"],
                        "domains": ["schema"],
                        "paths": ["manifest.lock.json"],
                        "purpose": "Pin shared schemas.",
                        "origin": "generated",
                    },
                ],
            }
            (root / "catalog.json").write_text(json.dumps(catalog))
            source = root / "a.schema.json"
            source.write_text(json.dumps(schema()))
            assigned = {"a.schema.json": "schemas", "manifest.lock.json": "manifest"}
            original = build_lock(root, assigned, catalog["catalogs"])
            verify_lock(root, original, write=True)
            baseline = Path(directory) / "integration-base.json"
            baseline.write_text(json.dumps(original))
            source.write_text(json.dumps(schema(required=["new_field"])))
            rewritten = build_lock(root, assigned, catalog["catalogs"])
            (root / "manifest.lock.json").write_text(json.dumps(rewritten))
            script = (
                Path(__file__).resolve().parents[1]
                / "scripts/check_contract_catalog.py"
            )
            command = [sys.executable, str(script), "--root", str(root)]
            ordinary = subprocess.run(
                command, capture_output=True, text=True, check=False
            )
            self.assertEqual(ordinary.returncode, 0, ordinary.stderr)
            pinned = subprocess.run(
                [*command, "--baseline-lock", str(baseline)],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertNotEqual(pinned.returncode, 0)
            self.assertIn("pinned schema identity changed or removed", pinned.stderr)
            # A new identity is allowed while the published definition remains.
            source.write_text(json.dumps(schema()))
            (root / "b.schema.json").write_text(
                json.dumps(schema("test.schema.v2", required=["new_field"]))
            )
            expanded = build_lock(
                root, {**assigned, "b.schema.json": "schemas"}, catalog["catalogs"]
            )
            (root / "manifest.lock.json").write_text(json.dumps(expanded))
            accepted = subprocess.run(
                [*command, "--baseline-lock", str(baseline)],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(accepted.returncode, 0, accepted.stderr)


if __name__ == "__main__":
    unittest.main()
