"""Canonical documentation references preserve bilingual reading journeys."""

from __future__ import annotations

import copy
import tempfile
import unittest
from pathlib import Path

from scripts.doc_topics import Registry, block, without_generated


class DocumentationTopicTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        self.data = {
            "version": 1,
            "pages": {
                "project": {"en": "README.md", "zh": "README_cn.md"},
                "guide": {
                    "en": "docs/guide.mdx",
                    "zh": "docs_cn/guide.mdx",
                    "parent": "project",
                },
            },
            "topics": {"guide.cli": {"page": "guide", "anchor": "doc-cli"}},
        }
        self.write("README.md", "# Project\n\n[Guide][doc:guide]\n")
        self.write("README_cn.md", "# 项目\n\n[指南][doc:guide]\n")
        for name in ("docs/guide.mdx", "docs_cn/guide.mdx"):
            self.write(
                name, '# Guide\n\nHuman introduction.\n\n<a id="doc-cli"></a>\n## CLI\n'
            )

    def write(self, relative, source):
        path = self.root / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(source, encoding="utf-8")
        return path

    def registry(self):
        return Registry(self.root, copy.deepcopy(self.data))

    def test_bilingual_default_and_explicit_language_relative_destinations(self):
        registry = self.registry()
        source = "# Guide\n\n[CLI][doc:guide.cli] [English][doc:guide:en] [Home][doc:project]\n"
        path = self.root / "docs_cn/guide.mdx"
        source += '\n<a id="doc-cli"></a>\n\n## 命令行\n'
        rendered = registry.render(path, source)
        self.assertIn("[doc:guide.cli]: <#命令行>", rendered)
        self.assertIn("{/* doc-links:start */}", rendered)
        self.assertIn("{/* doc-links:end */}", rendered)
        self.assertEqual(registry.render(path, rendered), rendered)
        self.assertIn("[doc:guide:en]: <../docs/guide.mdx>", rendered)
        self.assertIn("[doc:project]: <../README_cn.md>", rendered)
        english = registry.render(self.root / "README.md", "[CLI][doc:guide.cli]")
        self.assertIn("[doc:guide.cli]: <docs/guide.mdx#doc-cli>", english)
        self.assertIn("<!-- doc-links:start -->", english)
        self.assertEqual(
            registry.target("doc:guide:zh", "en"), self.root / "docs_cn/guide.mdx"
        )

    def test_missing_page_and_bilingual_page_are_rejected(self):
        for language in ("en", "zh"):
            with self.subTest(language=language):
                data = copy.deepcopy(self.data)
                data["pages"]["guide"][language] = "missing.md"
                with self.assertRaisesRegex(
                    ValueError, "Missing or invalid documentation target"
                ):
                    Registry(self.root, data)
        del self.data["pages"]["guide"]["zh"]
        with self.assertRaisesRegex(ValueError, "Missing or invalid zh page"):
            self.registry()

    def test_missing_anchor_in_either_language_is_rejected(self):
        self.write("docs_cn/guide.mdx", "# 指南\n")
        with self.assertRaisesRegex(ValueError, "Missing zh anchor"):
            self.registry()

    def test_duplicate_page_and_topic_ids_are_rejected(self):
        self.data["topics"]["guide"] = {"page": "guide", "anchor": "doc-cli"}
        with self.assertRaisesRegex(ValueError, "Invalid or duplicate topic ID: guide"):
            self.registry()

    def test_duplicate_page_destinations_are_rejected(self):
        self.data["pages"]["other"] = dict(self.data["pages"]["guide"])
        with self.assertRaisesRegex(ValueError, "Duplicate documentation destination"):
            self.registry()

    def test_duplicate_topic_destinations_are_rejected(self):
        self.data["topics"]["other.cli"] = dict(self.data["topics"]["guide.cli"])
        with self.assertRaisesRegex(
            ValueError, "Duplicate canonical topic destination"
        ):
            self.registry()

    def test_unknown_id_and_invalid_reference_are_rejected(self):
        registry = self.registry()
        with self.assertRaisesRegex(ValueError, "Unknown documentation topic"):
            registry.render(self.root / "README.md", "[Unknown][doc:absent]")
        with self.assertRaisesRegex(ValueError, "Invalid documentation reference"):
            registry.resolve("doc:guide:fr", "en")

    def test_hierarchy_cycles_and_missing_parents_are_rejected(self):
        self.data["pages"]["guide"]["parent"] = "guide"
        with self.assertRaisesRegex(ValueError, "Reading hierarchy cycle"):
            self.registry()
        self.data["pages"]["guide"]["parent"] = "absent"
        with self.assertRaisesRegex(ValueError, "Unknown reading parent"):
            self.registry()

    def test_nonproject_reading_root_and_wrong_readme_are_rejected(self):
        del self.data["pages"]["guide"]["parent"]
        with self.assertRaisesRegex(ValueError, "sole reading root"):
            self.registry()
        self.data["pages"]["guide"]["parent"] = "project"
        self.data["pages"]["project"]["en"] = "docs/guide.mdx"
        with self.assertRaisesRegex(ValueError, "sole reading root"):
            self.registry()

    def test_audit_coverage_excludes_agents_and_requires_root_journey(self):
        registry = self.registry()
        agents = self.write("AGENTS.md", "# Agent instructions\n")
        self.assertEqual(registry.audit([agents]), [])
        orphan = self.write("docs/orphan.mdx", "# Orphan\n")
        self.assertIn("not reachable", registry.audit([orphan])[0])
        self.write("README.md", "# Project\n")
        self.assertIn("does not introduce its child guide", registry.audit([])[0])

    def test_audit_rejects_authored_direct_links_but_ignores_code_and_generated(self):
        registry = self.registry()
        page = self.write("docs/guide.mdx", "# Guide\n\n[Home](../README.md)\n")
        self.assertIn("use a canonical doc:", registry.audit([page])[0])
        self.write(
            "docs/guide.mdx",
            "# Guide\n\n`[Home](../README.md)`\n```md\n[Home](../README.md)\n```\n<!-- doc-navigation:start -->\n[Home](../README.md)\n<!-- doc-navigation:end -->\n",
        )
        self.assertEqual(registry.audit([page]), [])

    def test_native_alias_cannot_bypass_canonical_reference_audit(self):
        registry = self.registry()
        page = self.write(
            "docs/guide.mdx", "# Guide\n\n[Home][local]\n[local]: ../README.md\n"
        )
        self.assertIn("use a canonical doc:", registry.audit([page])[0])

    def test_generated_markers_inside_examples_preserve_prose(self):
        example = "```markdown\n<!-- doc-links:start -->\nEXAMPLE\n<!-- doc-links:end -->\n```\n"
        inline = "`<!-- doc-navigation:start -->`\n"
        source = "# Project\n\n[Guide][doc:guide]\n\n" + example + inline
        registry = self.registry()
        rendered = registry.render(self.root / "README.md", source)
        self.assertIn(example, rendered)
        self.assertIn(inline, rendered)
        self.assertEqual(registry.render(self.root / "README.md", rendered), rendered)
        self.assertEqual(without_generated(rendered).strip(), source.strip())
        self.assertIn("[doc:guide]: <docs/guide.mdx>", rendered.split("```\n", 1)[-1])

    def test_unbalanced_duplicate_and_reversed_generated_blocks_reject(self):
        start, end = "<!-- doc-links:start -->", "<!-- doc-links:end -->"
        for source in (start, end, end + start, start + start + end):
            with (
                self.subTest(source=source),
                self.assertRaisesRegex(ValueError, "Unbalanced or duplicate"),
            ):
                block(source, "doc-links", "")

    def test_rendering_preserves_prose_and_uses_only_authored_references(self):
        registry = self.registry()
        for language, page_name in (
            ("en", "docs/guide.mdx"),
            ("zh", "docs_cn/guide.mdx"),
        ):
            with self.subTest(language=language):
                page = self.root / page_name
                source = page.read_text() + "\n[CLI][doc:guide.cli]\n"
                rendered = registry.render(page, source)
                self.assertIn("Human introduction.", rendered)
                self.assertIn("[doc:guide.cli]: <#cli>", rendered)
                self.assertNotIn("[doc:project]", rendered)
                self.assertEqual(registry.render(page, rendered), rendered)

    def test_relocation_changes_all_references_without_changing_authored_prose(self):
        registry = self.registry()
        source = "# Project\n\n[Guide][doc:guide] [CLI][doc:guide.cli]\n"
        before = registry.render(self.root / "README.md", source)
        self.write("docs/moved/guide.mdx", (self.root / "docs/guide.mdx").read_text())
        self.data["pages"]["guide"]["en"] = "docs/moved/guide.mdx"
        after = self.registry().render(self.root / "README.md", before)
        self.assertTrue(after.startswith(source))
        self.assertIn("[doc:guide]: <docs/moved/guide.mdx>", after)
        self.assertIn("[doc:guide.cli]: <docs/moved/guide.mdx#doc-cli>", after)
        self.assertNotIn("<docs/guide.mdx", after)

    def test_unknown_references_in_code_and_fences_are_ignored(self):
        source = "# Project\n\n[Guide][doc:guide]\n`[No][doc:unknown]`\n``[No][doc:unknown]``\n```markdown\n[No][doc:unknown]\n```\n~~~\n[No][doc:unknown]\n~~~\n"
        rendered = self.registry().render(self.root / "README.md", source)
        self.assertNotIn("[doc:unknown]:", rendered)
        self.assertIn("[doc:guide]:", rendered)


if __name__ == "__main__":
    unittest.main()
