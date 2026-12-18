"""Generated documentation is deterministic, bounded by markers and check-only safe."""

from __future__ import annotations

import importlib.util
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from ei.core.system.builtins import definitions
from scripts import check_doc_links, format_docs, update_doc_navigation
from scripts.format import commands


class DocumentationFormatTests(unittest.TestCase):
    def test_root_planning_drafts_keep_authored_layout_and_outbound_links(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            guide = root / "guide.md"
            guide.write_text("# Guide\n")
            plans = [root / name for name in ("roadmap.md", "roadmap_cn.md", "type.md")]
            authored = "# Plan\n\n\n[Guide](guide.md)\n"
            for plan in plans:
                plan.write_text(authored)
            for check in (False, True):
                self.assertEqual(
                    format_docs.format_tree(root, check=check, nodes={}, files=plans),
                    0,
                )
                self.assertTrue(all(plan.read_text() == authored for plan in plans))

    def test_runtime_markdown_keeps_literal_newlines(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            prompt = root / "config/prompt.md"
            prompt.parent.mkdir()
            authored = "# EI prompts\n\nVersion: 4\nToken budget: 32768\n"
            prompt.write_text(authored)
            skill = root / "examples/skills/inspect/SKILL.md"
            skill.parent.mkdir(parents=True)
            fields = (
                "---\nname: inspect\ndescription: Inspect a scene.\n---\nObserve.\n"
            )
            skill.write_text(fields)
            for check in (False, True):
                self.assertEqual(
                    format_docs.format_tree(
                        root, check=check, nodes={}, files=[prompt, skill]
                    ),
                    0,
                )
                self.assertEqual(prompt.read_text(), authored)
                self.assertEqual(skill.read_text(), fields)

    def test_generated_tables_are_idempotent_and_preserve_prose(self):
        marker = "ei-node:ei.cognition.model.infer@v0.2:settings"
        source = f"# Model\n\nHuman explanation.\n<!-- {marker}:start -->\nstale\n<!-- {marker}:end -->\n\nHuman conclusion.\n"
        root = format_docs.ROOT
        path = root / "docs/specs/node/ei/cognition/model.md"
        rendered = format_docs.tables(source, path, root, definitions())
        self.assertIn("Human explanation.", rendered)
        self.assertIn("Human conclusion.", rendered)
        self.assertIn("max_tokens", rendered)
        self.assertNotIn("stale", rendered)
        self.assertEqual(
            rendered, format_docs.tables(rendered, path, root, definitions())
        )

    def test_unknown_duplicate_and_unbalanced_markers_reject(self):
        root = format_docs.ROOT
        path = root / "docs/specs/node/ei/cognition/model.md"
        start = "<!-- ei-node:ei.cognition.model.infer@v0.2:ports:start -->"
        end = start.replace(":start", ":end")
        for source in (start, end, start + start + end, end + start):
            with self.subTest(source=source), self.assertRaises(ValueError):
                format_docs.tables(source, path, root, definitions())
        unknown = "<!-- ei-node:ei.cognition.unknown.node@v0.2:ports:start -->\n<!-- ei-node:ei.cognition.unknown.node@v0.2:ports:end -->"
        with self.assertRaisesRegex(ValueError, "Unknown"):
            format_docs.tables(unknown, path, root, definitions())

    def test_check_mode_reports_drift_without_writing(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / "README.md").write_text("# Root\n")
            for folder in ("docs", "docs_cn"):
                (root / folder).mkdir()
            path = root / "docs/page.md"
            source = "# Page\n\nPreserve this prose.\n"
            path.write_text(source)
            with (
                patch.object(check_doc_links, "ROOT", root),
                patch.object(update_doc_navigation, "ROOT", root),
            ):
                self.assertEqual(
                    format_docs.format_tree(root, check=True, nodes=definitions()), 1
                )
                self.assertEqual(path.read_text(), source)
                self.assertEqual(
                    format_docs.format_tree(root, check=False, nodes=definitions()), 0
                )
                formatted = path.read_text()
                self.assertIn("Preserve this prose.", formatted)
                self.assertEqual(
                    format_docs.format_tree(root, check=True, nodes=definitions()), 0
                )
                self.assertEqual(path.read_text(), formatted)

    def test_standalone_page_drops_generated_folder_navigation(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / "docs").mkdir()
            (root / "docs_cn").mkdir()
            (root / "docs/topics.toml").write_text(
                'version = 1\n[pages.project]\nen = "README.md"\nzh = "README_cn.md"\n'
                '[pages.guide]\nen = "docs/guide.md"\nzh = "docs_cn/guide.md"\n'
                'parent = "project"\nfolder_navigation = false\n'
            )
            guide = "# Shared guide\n\nPortable text.\n"
            legacy_navigation = (
                "\n<!-- doc-navigation:start -->\n[Repository](../README.md)\n"
                "<!-- doc-navigation:end -->\n"
            )
            for name in ("README.md", "README_cn.md"):
                (root / name).write_text("# Root\n\n[Guide][doc:guide]\n")
            pages = [root / "docs/guide.md", root / "docs_cn/guide.md"]
            for page in pages:
                page.write_text(guide + legacy_navigation)
            with patch.object(check_doc_links, "ROOT", root):
                self.assertEqual(
                    format_docs.format_tree(root, check=False, nodes={}, files=pages), 0
                )
                self.assertTrue(all(page.read_text() == guide for page in pages))
                self.assertEqual(
                    format_docs.format_tree(root, check=True, nodes={}, files=pages), 0
                )

    def test_topic_check_mode_reports_stale_definitions_without_writing(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / "docs").mkdir()
            (root / "docs_cn").mkdir()
            (root / "docs/topics.toml").write_text(
                'version = 1\n[pages.project]\nen = "README.md"\nzh = "README_cn.md"\n'
                '[pages.guide]\nen = "docs/guide.md"\nzh = "docs_cn/guide.md"\nparent = "project"\n'
            )
            files = [
                root / name
                for name in (
                    "README.md",
                    "README_cn.md",
                    "docs/guide.md",
                    "docs_cn/guide.md",
                )
            ]
            for path in files:
                path.write_text("# Guide\n\n[Guide][doc:guide]\n")
            with (
                patch.object(check_doc_links, "ROOT", root),
                patch.object(update_doc_navigation, "ROOT", root),
            ):
                self.assertEqual(
                    format_docs.format_tree(root, check=False, nodes={}, files=files), 0
                )
                files[0].write_text(
                    files[0].read_text().replace("<docs/guide.md>", "<README.md>")
                )
                before = {path: path.read_bytes() for path in files}
                self.assertEqual(
                    format_docs.format_tree(root, check=True, nodes={}, files=files), 1
                )
                self.assertEqual(before, {path: path.read_bytes() for path in files})
                self.assertEqual(
                    format_docs.format_tree(root, check=False, nodes={}, files=files), 0
                )
                self.assertEqual(
                    format_docs.format_tree(root, check=True, nodes={}, files=files), 0
                )

    def test_generated_registry_links_follow_current_documentation_owners(self):
        root = format_docs.ROOT
        for definition in definitions().values():
            english = (root / "docs/specs/node" / definition.documentation).resolve()
            relative = english.relative_to(root / "docs")
            chinese = root / "docs_cn" / relative.with_name(relative.stem + "_cn.md")
            with self.subTest(node=definition.id):
                self.assertTrue(english.is_file(), english)
                self.assertTrue(chinese.is_file(), chinese)

    def test_markdown_layout_keeps_code_and_generated_blocks_intact(self):
        generated = (
            "<!-- ei-node:example:start -->\nuntouched\n<!-- ei-node:example:end -->"
        )
        code = "```python\n# Kept in code\nvalue = 1\n\n\nprint(value)\n```"
        source = (
            "# Title\nParagraph wraps\nonto another line.\n\n"
            + code
            + "\n\n"
            + generated
            + "\n\n## Next\nText.\n- Entry\n"
        )
        rendered = format_docs.markdown_source(source)
        self.assertIn("# Title\n\nParagraph wraps onto another line.", rendered)
        self.assertIn(code, rendered)
        self.assertIn(generated, rendered)
        self.assertIn("## Next\n\nText.\n\n- Entry", rendered)
        self.assertEqual(format_docs.markdown_source(rendered), rendered)

    def test_math_blocks_are_not_rewritten_as_markdown_lists(self):
        math = "$$\nx = 1\n- y\n+ z\n$$"
        source = "# Formula\n\n" + math + "\n"
        self.assertIn(math, format_docs.markdown_source(source))

    def test_markdown_keeps_hard_break_between_port_signature_and_description(self):
        signature = "**`text`**, input, required connection, `string@v0.1`"
        source = signature + "\\\nDisplays the connected\ntext.\n"
        rendered = format_docs.markdown_source(source)
        self.assertEqual(rendered, signature + "\\\nDisplays the connected text.\n")
        self.assertEqual(format_docs.markdown_source(rendered), rendered)

    def test_json_examples_are_readable_and_keep_values(self):
        source = '# Example\n\n```json\n{"name":"机器人","values":[1,2],"enabled":true}\n```\n'
        rendered = format_docs.markdown_source(source)
        self.assertIn('  "name": "机器人",', rendered)
        self.assertIn('  "values": [1, 2]', rendered)
        self.assertEqual(format_docs.markdown_source(rendered), rendered)

    def test_json_arrays_stay_inline_at_every_depth(self):
        source = '# Example\n\n```json\n[{"node":{"value":[[1,2],[]]}}]\n```\n'
        rendered = format_docs.markdown_source(source)
        self.assertIn('[{"node": {"value": [[1, 2], []]}}]\n', rendered)
        self.assertEqual(format_docs.markdown_source(rendered), rendered)

    def test_chinese_root_navigation_opens_chinese_repository_intro(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / "README.md").write_text("# Root\n")
            (root / "README_cn.md").write_text("# 项目\n")
            tree = root / "docs_cn"
            tree.mkdir()
            page = tree / "README_cn.md"
            page.write_text("# 文档\n")
            with patch.object(update_doc_navigation, "ROOT", root):
                rendered = update_doc_navigation.render(page, tree)
            self.assertIn("[仓库](../README_cn.md)", rendered)
            self.assertNotIn("](../README.md)", rendered)

    def test_repository_mirror_check_covers_new_guides_and_fenced_headings(self):
        spec = importlib.util.spec_from_file_location(
            "isos_doc_checks",
            format_docs.ROOT / "crates/isos-server/tools/check_isos_docs.py",
        )
        checker = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(checker)
        self.assertEqual(
            checker.markdown_structure_errors(
                "# Title\n\n```sh\n# code comment\n```\n"
            ),
            [],
        )
        self.assertIn(
            (3, "skipped heading level"),
            checker.markdown_structure_errors("# Title\n\n### Skipped\n"),
        )
        self.assertIn(
            (3, "unclosed code fence"),
            checker.markdown_structure_errors("# Title\n\n```json\n{}\n"),
        )
        self.assertIn(
            (3, "code fence needs a language"),
            checker.markdown_structure_errors("# Title\n\n```\ncode\n```\n"),
        )
        table = "# Title\n\n| A | B |\n| --- | --- |\n| x | y | extra |\n"
        self.assertIn(
            (5, "table row has a different cell count"),
            checker.markdown_structure_errors(table),
        )
        valid_table = (
            "# Title\n\n| A | B |\n| --- | --- |\n| x" + chr(92) + "|y | z |\n"
        )
        self.assertEqual(checker.markdown_structure_errors(valid_table), [])
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            english = root / "examples/README.md"
            chinese = root / "examples/README_cn.md"
            english.parent.mkdir()
            english.write_text("# Example\n\n## Run\n")
            self.assertEqual(
                checker.repository_mirror_errors(root, [english]),
                ["missing Chinese mirror: examples/README.md"],
            )
            chinese.write_text("# 示例\n\n## 运行\n\n```sh\n# shell comment\n```\n")
            self.assertEqual(
                checker.repository_mirror_errors(root, [english, chinese]), []
            )
            chinese.write_text("# 示例\n")
            self.assertEqual(
                checker.repository_mirror_errors(root, [english]),
                ["heading levels: examples/README.md"],
            )
            english.unlink()
            self.assertEqual(
                checker.repository_mirror_errors(root, [chinese]),
                ["orphan Chinese mirror: examples/README_cn.md"],
            )

    def test_ei_completion_runs_docs_and_check_mode_only_passes_check_flags(self):
        plan = commands("ei", True, "/prepared/python")
        self.assertTrue(any("tests/ei" in command for command in plan))
        self.assertIn("--check", plan[0])
        self.assertIn("format_docs.py", plan[-1][1])
        formatting = [
            command
            for command in plan
            if "ruff" in command or "format_docs.py" in command[1]
        ]
        self.assertTrue(all("--check" in command for command in formatting))
        self.assertTrue(
            any("check_contract_catalog.py" in command[1] for command in plan)
        )
        self.assertTrue(
            any(
                "generate_transport_contracts.py" in command[1] and "--check" in command
                for command in plan
            )
        )
        self.assertTrue(
            any("check_northbound_schemas.py" in command[1] for command in plan)
        )
        self.assertFalse(
            any(
                flag in command
                for command in plan
                for flag in ("--write-lock", "--write-missing")
            )
        )
        self.assertFalse(any("cargo" in command for command in plan))

    def test_rust_completion_verifies_shared_contracts_without_mutating_them(self):
        plan = commands("rust", False, "/prepared/python")
        self.assertEqual(plan[0], ["cargo", "fmt", "--all"])
        self.assertTrue(
            any("check_contract_catalog.py" in command[1] for command in plan)
        )
        self.assertTrue(
            any(
                "generate_transport_contracts.py" in command[1] and "--check" in command
                for command in plan
            )
        )
        self.assertFalse(
            any(
                flag in command
                for command in plan
                for flag in ("--write-lock", "--write-missing")
            )
        )


if __name__ == "__main__":
    unittest.main()
