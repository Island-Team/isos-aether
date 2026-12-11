"""Shared context envelopes reject ambiguous ordering and executable action fields."""

import json
import unittest
from pathlib import Path

from jsonschema import Draft202012Validator, FormatChecker

ROOT = Path(__file__).resolve().parents[1] / "contract/foundation/schemas/node"


class EIContextContractTests(unittest.TestCase):
    def validator(self, name):
        schema = json.loads((ROOT / f"{name}.v0.1.schema.json").read_text())
        return Draft202012Validator(schema, format_checker=FormatChecker())

    def test_source_envelopes_require_offset_time_order_and_bounded_text(self):
        envelope = {
            "message_id": "observation-1",
            "source_id": "eos:robot/arm",
            "source_time": "2026-11-21T09:00:00+08:00",
            "sequence": 0,
        }
        for name, fields in (
            ("text_message", {"text": "goal"}),
            ("context_section", {"part_id": "arm", "text": "arm stationary"}),
            ("part_status", {"part_id": "arm", "status": {"moving": False}}),
        ):
            with self.subTest(name=name):
                validator = self.validator(name)
                payload = {**envelope, **fields}
                validator.validate(payload)
                for invalid in (
                    {**payload, "source_time": "2026-11-21T09:00:00"},
                    {**payload, "source_time": "2026-99-21T09:00:00Z"},
                    {**payload, "sequence": -1},
                    {**payload, "sequence": True},
                    {**payload, "source_id": ""},
                    {**payload, "extra": "unsupported"},
                ):
                    self.assertFalse(validator.is_valid(invalid))
                if "text" in fields:
                    self.assertFalse(
                        validator.is_valid({**payload, "text": "x" * 16385})
                    )

    def test_semantic_actions_require_correlation_and_explicit_primitive(self):
        validator = self.validator("semantic_action")
        payload = {
            "action_id": "action-1",
            "request_id": "request-1",
            "context_id": "context-1",
            "target": "arm",
            "primitive": "arm.movej",
            "version": "1.0",
            "arguments": {"positions": [0, 0, 0, 0, 0, 0]},
        }
        validator.validate(payload)
        for key in payload:
            invalid = {name: value for name, value in payload.items() if name != key}
            self.assertFalse(validator.is_valid(invalid))
        for invalid in (
            {**payload, "arguments": "move right"},
            {**payload, "arguments": {str(index): 0 for index in range(65)}},
            {**payload, "arguments": {"": 0}},
            {**payload, "backend": "bypass-configured-mapping"},
        ):
            self.assertFalse(validator.is_valid(invalid))


if __name__ == "__main__":
    unittest.main()
