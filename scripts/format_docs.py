#!/usr/bin/env python3
"""Format generated documentation navigation and EI tables, then validate links."""

from __future__ import annotations

import argparse
import importlib
import json
import os
import re
import subprocess
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from scripts.check_doc_links import check_file
from scripts.doc_topics import Registry
from scripts.update_doc_navigation import format_source

TABLE = re.compile(r"<!-- ei-node:(ei\.[a-z0-9_.]+@v0\.2):(ports|settings):start -->")


def cell(value: Any) -> str:
    return str(value).replace("|", r"\|").replace("\n", " ")


def table(headers: list[str], rows: list[list[Any]]) -> str:
    lines = [
        "| " + " | ".join(headers) + " |",
        "| " + " | ".join("---" for _ in headers) + " |",
    ]
    lines.extend("| " + " | ".join(cell(value) for value in row) + " |" for row in rows)
    return "\n".join(lines)


def replace_block(source: str, marker: str, content: str) -> str:
    start, end = f"<!-- {marker}:start -->", f"<!-- {marker}:end -->"
    if (
        source.count(start) != 1
        or source.count(end) != 1
        or source.index(start) > source.index(end)
    ):
        raise ValueError(f"Unbalanced or duplicate generated block: {marker}")
    first, last = source.index(start) + len(start), source.index(end)
    return source[:first] + "\n\n" + content + "\n\n" + source[last:]


def render_ports(spec: dict[str, Any], chinese: bool) -> str:
    headers = (
        ["方向", "端口", "数据类型", "数据类", "载体 / 交付", "连接 / 必需"]
        if chinese
        else [
            "Direction",
            "Port",
            "Data type",
            "Class",
            "Carrier / delivery",
            "Cardinality / required",
        ]
    )
    rows = []
    for direction in ("inputs", "outputs"):
        for port in spec[direction]:
            rows.append(
                [
                    ("输入" if direction == "inputs" else "输出")
                    if chinese
                    else ("Input" if direction == "inputs" else "Output"),
                    f"`{port['name']}`",
                    f"`{port['data_type']}`",
                    port["data_class"],
                    f"`{port['transport']}` / `{port['delivery_mode']}`",
                    f"{port['cardinality']} / {str(port['required']).lower()}",
                ]
            )
    return table(headers, rows)


def render_settings(spec: dict[str, Any], chinese: bool) -> str:
    headers = (
        ["设置", "类型 / 单位", "默认值", "必需", "限制"]
        if chinese
        else ["Setting", "Type / unit", "Default", "Required", "Limits"]
    )
    rows = []
    for field in spec["settings_fields"]:
        bounds = (
            f"{field.get('min', '—')}..{field.get('max', '—')}"
            if "min" in field or "max" in field
            else "—"
        )
        name = field["name"]
        data_type = field["data_type"]
        if unit := field.get("unit"):
            data_type = f"{data_type} / {unit}"
        default = (
            f"`{json.dumps(field['default'], ensure_ascii=False)}`"
            if "default" in field
            else "—"
        )
        if name == "execution":
            label = (
                "队列、发布及 Stop 限制"
                if chinese
                else "Queue, publication, and Stop limits"
            )
            bounds = f"[{label}][doc:sdk.ei.authoring.graph-connections-and-execution-settings]"
            default = "见链接" if chinese else "See linked settings"
        rows.append(
            [
                f"`{name}`",
                data_type,
                default,
                str(field.get("required", False)).lower(),
                bounds,
            ]
        )
    return table(headers, rows)


def render_registry(path: Path, root: Path, nodes: Any) -> str:
    chinese = path.is_relative_to(root / "docs_cn")
    headers = (
        ["类型", "层 / 组", "图执行"]
        if chinese
        else ["Type", "Layer / group", "Graph execution"]
    )
    rows = []
    linked = set()
    for definition in nodes.values():
        target = (root / "docs/specs/node" / definition.documentation).resolve()
        if chinese:
            relative = target.relative_to(root / "docs")
            target = root / "docs_cn" / relative.with_name(relative.stem + "_cn.md")
        link = Path(os.path.relpath(target, path.parent)).as_posix()
        label = definition.id
        if target not in linked:
            label = f"[{label}]({link})"
            linked.add(target)
        rows.append(
            [
                label,
                "/".join(definition.placement),
                definition.graph_error or ("可用" if chinese else "available"),
            ]
        )
    return table(headers, rows)


def tables(source: str, path: Path, root: Path, nodes: Any) -> str:
    chinese = path.is_relative_to(root / "docs_cn")
    starts = list(TABLE.finditer(source))
    expected = {f"ei-node:{match[1]}:{match[2]}" for match in starts}
    ends = set(
        re.findall(
            r"<!-- (ei-node:ei\.[a-z0-9_.]+@v0\.2:(?:ports|settings)):end -->", source
        )
    )
    if expected != ends:
        raise ValueError(f"Unbalanced EI table markers: {path}")
    for match in starts:
        identifier, kind = match.groups()
        if identifier not in nodes:
            raise ValueError(f"Unknown EI node in documentation: {identifier}")
        spec = nodes[identifier].catalog()
        rendered = (
            render_ports(spec, chinese)
            if kind == "ports"
            else render_settings(spec, chinese)
        )
        source = replace_block(source, f"ei-node:{identifier}:{kind}", rendered)
    if "<!-- ei-builtins:" in source:
        source = replace_block(
            source, "ei-builtins", render_registry(path, root, nodes)
        )
    return source


def format_json_example(value: object, depth: int = 0) -> str:
    if not isinstance(value, dict) or not value:
        return json.dumps(value, ensure_ascii=False)

    indent = "  " * (depth + 1)
    members = [
        f"{indent}{json.dumps(key, ensure_ascii=False)}: "
        f"{format_json_example(member, depth + 1)}"
        for key, member in value.items()
    ]
    return "{\n" + ",\n".join(members) + "\n" + "  " * depth + "}"


def markdown_source(source: str) -> str:
    """Normalize prose and JSON without rewriting code or generated references."""
    lines = source.splitlines()
    output: list[str] = []
    paragraph: list[str] = []
    generated_end = ""
    fence = ""
    width = 0
    in_list = False

    def flush() -> None:
        if paragraph:
            output.append(" ".join(line.strip() for line in paragraph))
            paragraph.clear()

    def blank() -> None:
        if output and output[-1].strip():
            output.append("")

    index = 0
    while index < len(lines):
        line = lines[index]
        if generated_end:
            output.append(line)
            if generated_end in line:
                generated_end = ""
            index += 1
            continue
        generated = re.fullmatch(
            r"<!-- (doc-navigation|doc-links|ei-[^ ]+):start -->", line
        )
        if generated:
            flush()
            generated_end = f"<!-- {generated[1]}:end -->"
            output.append(line)
            index += 1
            continue
        if line.startswith("$$"):
            flush()
            blank()
            output.append(line)
            index += 1
            if line.count("$$") < 2:
                while index < len(lines):
                    output.append(lines[index])
                    index += 1
                    if "$$" in output[-1]:
                        break
            if index < len(lines) and lines[index].strip():
                blank()
            continue
        opening = re.match(r"^( {0,3})(`{3,}|~{3,})([^`]*)$", line)
        if opening:
            flush()
            indent, marker, language = opening.groups()
            fence, width = marker[0], len(marker)
            close = index + 1
            while close < len(lines) and not re.fullmatch(
                rf" {{0,3}}{re.escape(fence)}{{{width},}}\s*", lines[close]
            ):
                close += 1
            if not indent:
                blank()
            output.append(line)
            body = lines[index + 1 : close]
            if language.strip() == "json":
                try:
                    value = json.loads("\n".join(body))
                    body = [
                        indent + part
                        for part in format_json_example(value).splitlines()
                    ]
                except json.JSONDecodeError:
                    pass  # The documentation checker reports invalid authored JSON.
            output.extend(body)
            if close < len(lines):
                output.append(lines[close])
                if not indent and close + 1 < len(lines) and lines[close + 1].strip():
                    blank()
            index = close + 1
            continue
        if re.fullmatch(r'(?:<a id="[^"]+"></a>\s*)+', line):
            flush()
            anchor_lines = [line.strip()]
            next_anchor = index + 1
            while next_anchor < len(lines):
                if not lines[next_anchor].strip():
                    next_anchor += 1
                    continue
                if not re.fullmatch(r'(?:<a id="[^"]+"></a>\s*)+', lines[next_anchor]):
                    break
                index = next_anchor
                anchor_lines.append(lines[index].strip())
                next_anchor += 1
            output.append("".join(anchor_lines))
            index += 1
            continue
        if not line.strip():
            flush()
            blank()
            in_list = False
        elif re.match(r"^#{1,6} ", line):
            flush()
            blank()
            output.append(line.rstrip())
            if index + 1 < len(lines) and lines[index + 1].strip():
                blank()
            in_list = False
        elif re.match(r"^\s*(?:[-+*]|\d+[.)]) ", line):
            flush()
            if not line.startswith(" ") and not in_list:
                blank()
            output.append(line.rstrip())
            in_list = True
        elif line.startswith("|"):
            flush()
            if output and not output[-1].startswith("|"):
                blank()
            output.append(line.rstrip())
        elif (
            line.startswith((" ", "\t", ">", "<"))
            or re.match(r"^\[[^]]+\]:", line)
            or re.fullmatch(r"(?:-{3,}|\*{3,}|_{3,})", line)
            or in_list
        ):
            flush()
            output.append(line.rstrip())
        else:
            paragraph.append(line)
            trailing_backslashes = len(line) - len(line.rstrip("\\"))
            if trailing_backslashes % 2:
                flush()
        index += 1
    flush()
    return "\n".join(output).rstrip() + "\n"


def format_tree(
    root: Path, *, check: bool, nodes: Any, files: list[Path] | None = None
) -> int:
    pending = {}
    trees = (root / "docs", root / "docs_cn")
    files = (
        sorted(set(files))
        if files is not None
        else sorted(path for tree in trees for path in tree.rglob("*.md"))
    )
    # Standalone planning documents maintain their own layout and outbound links.
    plans = {root / name for name in ("roadmap.md", "roadmap_cn.md", "type.md")}
    # Configuration Markdown is applied byte-for-byte.
    config = {root / "config" / name for name in ("prompt.md", "mission.md")}
    # The skill reader consumes one metadata field per line in these data files.
    config.update((root / "examples/skills").glob("*/SKILL.md"))
    files = [path for path in files if path not in plans and path not in config]
    registry = Registry.load(root) if (root / "docs/topics.toml").is_file() else None
    for path in files:
        tree = next((tree for tree in trees if path.is_relative_to(tree)), None)
        source = path.read_text(encoding="utf-8")
        rendered = tables(source, path, root, nodes) if tree else source
        if registry:
            rendered = registry.render(path, rendered)
        if tree:
            include_navigation = (
                registry is None or registry.includes_folder_navigation(path)
            )
            rendered = format_source(
                path, tree, rendered, include_navigation=include_navigation
            )
        rendered = markdown_source(rendered)
        if rendered != source:
            pending[path] = rendered
    if not check:
        for path, content in pending.items():
            path.write_text(content, encoding="utf-8")
    errors, cache = (registry.audit(files) if registry else []), {}
    for path in files:
        errors.extend(check_file(path, cache))
    for error in errors:
        print(error, file=sys.stderr)
    print(
        f"Documentation: {len(files)} pages, {len(pending)} {'stale' if check else 'formatted'}, {len(errors)} broken links."
    )
    if check:
        for path in pending:
            print(path.relative_to(root))
    return int(bool(errors) or (check and bool(pending)))


def check_ei_settings_coverage(nodes: Any) -> None:
    for node in nodes.values():
        if not node.catalog()["settings_fields"]:
            continue
        english = (ROOT / "docs/specs/node" / node.documentation).resolve()
        relative = english.relative_to(ROOT / "docs")
        chinese = ROOT / "docs_cn" / relative.with_name(relative.stem + "_cn.md")
        marker = f"<!-- ei-node:{node.id}:settings:start -->"
        for path in (english, chinese):
            if marker not in path.read_text(encoding="utf-8"):
                raise ValueError(f"Missing settings table for {node.id} in {path}")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--check", action="store_true", help="report drift without writing"
    )
    args = parser.parse_args(argv)
    # The repository workflow requires its registry even when no links changed.
    Registry.load(ROOT)
    nodes = importlib.import_module("ei.core.system.builtins").definitions()
    check_ei_settings_coverage(nodes)
    names = subprocess.check_output(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard", "--", "*.md"],
        cwd=ROOT,
        text=True,
    ).splitlines()
    files = [ROOT / name for name in names if (ROOT / name).is_file()]
    return format_tree(ROOT, check=args.check, nodes=nodes, files=files)


if __name__ == "__main__":
    raise SystemExit(main())
