"""Markdown references use the same file and anchor checks as inline links."""

from __future__ import annotations

import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from scripts import check_doc_links as links


class ReferenceLinkTests(unittest.TestCase):
    def check(self, source: str, target: str = "# Target\n") -> list[str]:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            page = root / "page.md"
            page.write_text(source, encoding="utf-8")
            (root / "target.mdx").write_text(target, encoding="utf-8")
            with patch.object(links, "ROOT", root):
                return links.check_file(page, {})

    def test_full_collapsed_shortcut_and_case_whitespace_normalization(self):
        source = (
            "[Full][My  Topic] [my topic][] [MY TOPIC]\n[my topic]: target.mdx#target\n"
        )
        self.assertEqual(self.check(source), [])
        self.assertEqual(len(list(links.link_destinations(source))), 3)

    def test_angle_destination_titles_and_anchor(self):
        for title in ('"Title"', "'Title'", "(Title)"):
            with self.subTest(title=title):
                self.assertEqual(
                    self.check(
                        f"[go][doc:target]\n[doc:target]: <target.mdx#target> {title}\n"
                    ),
                    [],
                )

    def test_missing_targets_and_fragments(self):
        errors = self.check("[a][a] [b][]\n[a]: missing.md\n[b]: target.mdx#absent\n")
        self.assertEqual(len(errors), 2)
        self.assertIn("missing target", errors[0])
        self.assertIn("missing anchor #absent", errors[1])

    def test_unknown_explicit_references_and_reserved_shortcut(self):
        errors = self.check(
            "[ordinary prose] [full][unknown] [collapsed][] [doc:unknown]\n"
        )
        self.assertEqual(len(errors), 3)
        self.assertTrue(all("undefined reference" in error for error in errors))

    def test_conflicting_definitions_and_identical_duplicates(self):
        self.assertEqual(self.check("[x][x]\n[x]: target.mdx\n[X]: target.mdx\n"), [])
        errors = self.check("[x][x]\n[x]: target.mdx\n[X]: missing.md\n")
        self.assertEqual(len(errors), 1)
        self.assertIn("conflicting reference definition", errors[0])

    def test_fences_inline_code_and_escaped_brackets_are_ignored(self):
        source = """`[bad][doc:no]` ``[bad](missing.md) ` text`` \\[bad]\\[doc:no]
```markdown
[bad][doc:no]
[doc:unused]: missing.md
```
~~~
[bad](missing.md)
~~~
[good][doc:yes]
[doc:yes]: target.mdx
"""
        self.assertEqual(self.check(source), [])

    def test_inline_links_keep_balanced_parentheses(self):
        self.assertEqual(
            list(links.destinations('[x](folder/a(b).md "title")')), ["folder/a(b).md"]
        )
        self.assertEqual(self.check("[x](target.mdx#target)\n"), [])

    def test_explicit_html_anchor_and_repeated_heading_anchor(self):
        target = '# Target\n# Target\n<a id="stable"></a>\n'
        self.assertEqual(
            self.check(
                "[a][a] [b][b]\n[a]: target.mdx#target-1\n[b]: target.mdx#stable",
                target,
            ),
            [],
        )


if __name__ == "__main__":
    unittest.main()
