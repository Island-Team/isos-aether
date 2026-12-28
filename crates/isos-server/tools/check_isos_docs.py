#!/usr/bin/env python3
"""Check the bilingual documentation system, layout, examples, and local links.

The historical executable name remains for existing repository callers.
"""

import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "scripts"))
from check_doc_links import anchors, check_file, visible_lines


def pages(tree: str) -> dict[str, Path]:
    return {
        str(path.relative_to(ROOT / tree)).replace("_cn.mdx", ".mdx"): path
        for path in (ROOT / tree).rglob("*.mdx")
    }


def layout_errors(tree: str) -> list[str]:
    base = ROOT / tree
    suffix = "_cn" if tree == "docs_cn" else ""
    errors = []
    required = [
        "architecture",
        "contributing",
        "changelog",
        "api",
        "api/node/authoring",
        "api/node/native",
        "api/type/descriptors",
        "api/server/package-admission",
        "specs/core/isos/node-sdk",
        "specs/core/ei/node-sdk",
        "specs/core/eos/node-sdk",
        "api/server/isos",
        "api/server/ei",
        "api/server/eos",
        "start",
        *(
            f"start/{name}"
            for name in ("commands", "configuration", "debug", "ei", "eos", "packages")
        ),
        "specs/core/ei",
        "specs/core/eos",
        "specs/core/isos",
    ]
    for stem in required:
        if not (base / f"{stem}{suffix}.mdx").is_file():
            errors.append(f"missing entry point: {tree}/{stem}{suffix}.mdx")

    overview_sections = {
        "api": {
            "doc-api-nodes",
            "doc-api-packages",
            "doc-api-datatypes",
            "doc-api-servers",
        },
        "architecture": {"doc-documentation-map", "doc-specs-core", "doc-specs-nodes"},
        "start": {"doc-start-gui", "doc-start-cli", "doc-start-tui"},
    }
    for stem, section_ids in overview_sections.items():
        document = base / f"{stem}{suffix}.mdx"
        if document.is_file():
            for section_id in sorted(section_ids - anchors(document)):
                errors.append(
                    f"missing overview section: {tree}/{document.name}#{section_id}"
                )

    for section, children in (
        ("api", {"node", "package", "type", "server"}),
        ("specs", {"core", "node"}),
    ):
        directory = base / section
        if not directory.is_dir():
            errors.append(f"missing documentation section: {tree}/{section}")
            continue
        for entry in directory.iterdir():
            if entry.name not in children:
                errors.append(
                    f"unexpected documentation entry: {entry.relative_to(ROOT)}"
                )
        for child in children:
            if not (directory / child).is_dir():
                errors.append(f"missing detail directory: {tree}/{section}/{child}")

    node_dir = base / "specs/node"
    for path in node_dir.rglob("*.mdx"):
        parts = path.relative_to(node_dir).parts
        if len(parts) == 1 and path.stem.removesuffix(suffix) in {"ei", "eos", "isos"}:
            continue
        if (
            len(parts) not in (2, 3, 4)
            or parts[0] not in {"ei", "eos", "isos"}
            or not re.fullmatch(r"[a-z0-9_-]+", parts[1].removesuffix(f"{suffix}.mdx"))
        ):
            errors.append(f"node layout: {path.relative_to(ROOT)}")
    module_root = base / "specs/core"
    module_owners = {"isos", "ei", "eos"}
    for path in module_root.rglob("*.mdx"):
        parts = path.relative_to(module_root).parts
        if (
            path.parent == module_root
            and path.stem.removesuffix(suffix) in module_owners
        ):
            continue
        if len(parts) != 2 or parts[0] not in module_owners:
            errors.append(f"core module layout: {path.relative_to(ROOT)}")
    for directory in (
        base / "api/node/built-ins",
        *(base / "api/node" / owner for owner in ("ei", "eos", "isos")),
    ):
        if any(directory.rglob("*.mdx")):
            errors.append(
                f"owner-specific node docs in API: {directory.relative_to(ROOT)}"
            )
    for directory in (base / "core", base / "node", base / "package", base / "api/sdk"):
        if any(directory.rglob("*.mdx")):
            errors.append(f"obsolete documentation tree: {directory.relative_to(ROOT)}")
    for path in (base / "specs").rglob("architecture*.mdx"):
        errors.append(f"duplicate architecture: {path.relative_to(ROOT)}")
    return errors


def heading_levels(path: Path) -> list[int]:
    return [
        len(match.group(1))
        for _, line in visible_lines(path.read_text())
        if (match := re.match(r"^(#{1,6}) ", line))
    ]


def repository_mirror_errors(root: Path, paths: list[Path]) -> list[str]:
    """Check reader-facing Markdown outside the two mirrored documentation trees."""
    errors = []
    for path in sorted(set(paths)):
        relative = path.relative_to(root)
        # Agent instructions and the runtime prompt are operational inputs, not a reader-facing guide.
        if (
            not path.is_file()
            or relative.parts[0] in {"docs", "docs_cn"}
            or relative.as_posix() in {"AGENTS.md", "config/prompt.md"}
        ):
            continue
        if path.stem.endswith("_cn"):
            english = path.with_name(path.stem[:-3] + ".md")
            if not english.is_file():
                errors.append(f"orphan Chinese mirror: {relative}")
            continue
        chinese = path.with_name(path.stem + "_cn.md")
        if not chinese.is_file():
            errors.append(f"missing Chinese mirror: {relative}")
        elif heading_levels(path) != heading_levels(chinese):
            errors.append(f"heading levels: {relative}")
    return errors


def markdown_structure_errors(source: str) -> list[tuple[int, str]]:
    errors = []
    marker = ""
    width = 0
    opened = 0
    table_columns = None
    for number, line in enumerate(source.splitlines(), 1):
        if not marker:
            if "\t" in line:
                errors.append((number, "tab outside a code fence"))
            if line.startswith("|"):
                columns = len(re.split(r"(?<!\\)\|", line.strip().strip("|")))
                if table_columns is not None and columns != table_columns:
                    errors.append((number, "table row has a different cell count"))
                table_columns = columns if table_columns is None else table_columns
            else:
                table_columns = None
        if marker:
            if re.fullmatch(rf" {{0,3}}{re.escape(marker)}{{{width},}}\s*", line):
                marker = ""
        elif match := re.match(r"^ {0,3}(`{3,}|~{3,})(.*)$", line):
            marker, width, opened = match[1][0], len(match[1]), number
            if not match[2].strip():
                errors.append((number, "code fence needs a language"))
    if marker:
        errors.append((opened, "unclosed code fence"))
    previous_level = 0
    h1_count = 0
    for number, line in visible_lines(source):
        if match := re.match(r"^(#{1,6}) ", line):
            level = len(match[1])
            h1_count += level == 1
            if level > previous_level + 1:
                errors.append((number, "skipped heading level"))
            previous_level = level
    if h1_count != 1:
        errors.append((1, "expected one document title"))
    return errors


def main() -> int:
    errors = layout_errors("docs") + layout_errors("docs_cn")
    english_pages = pages("docs")
    chinese_pages = pages("docs_cn")
    english, chinese = set(english_pages), set(chinese_pages)
    if english != chinese:
        errors.append(
            f"tree parity: EN-only={sorted(english - chinese)} CN-only={sorted(chinese - english)}"
        )
    for relative in sorted(english & chinese):
        if heading_levels(english_pages[relative]) != heading_levels(
            chinese_pages[relative]
        ):
            errors.append(f"heading levels: {relative}")

    checked_pages = set(english_pages.values()) | set(chinese_pages.values())
    # Include new mirrors before staging and follow root, example and fixture links.
    repository_pages = [
        ROOT / name
        for name in subprocess.check_output(
            [
                "git",
                "ls-files",
                "--cached",
                "--others",
                "--exclude-standard",
                "--",
                "*.md",
            ],
            cwd=ROOT,
            text=True,
        ).splitlines()
        if name not in {"config/mission.md", "config/prompt.md"}
    ]
    errors.extend(repository_mirror_errors(ROOT, repository_pages))
    checked_pages.update(
        path
        for path in repository_pages
        if path.is_file() and "assets" not in path.parts
    )
    cache = {}
    examples = 0
    for page in sorted(checked_pages):
        errors.extend(
            f"{page.relative_to(ROOT)}:{number}: {message}"
            for number, message in markdown_structure_errors(page.read_text())
        )
        errors.extend(check_file(page, cache))
        for index, raw in enumerate(
            re.findall(r"```json\s*\n(.*?)\n```", page.read_text(), re.DOTALL), 1
        ):
            try:
                json.loads(raw)
                examples += 1
            except json.JSONDecodeError as exc:
                errors.append(f"invalid JSON: {page.relative_to(ROOT)} #{index}: {exc}")

    print(
        f"{len(english)} English / {len(chinese)} Chinese pages; {examples} JSON examples; {len(errors)} issues"
    )
    for error in errors:
        print(error)
    return int(bool(errors))


if __name__ == "__main__":
    sys.exit(main())
