"""Resolve canonical bilingual documentation topics and render native Markdown links."""

from __future__ import annotations

import os
import re
from pathlib import Path
from urllib.parse import unquote, urlsplit

import tomllib
from check_doc_links import (
    anchors,
    link_destinations,
    visible_lines,
    without_inline_code,
)
from check_doc_links import (
    reference_uses as markdown_references,
)

IDENTITY = re.compile(r"[a-z][a-z0-9]*(?:[.-][a-z0-9]+)*\Z")
MARKER = re.compile(
    r"<!-- (doc-navigation|doc-reading|doc-links|ei-[^ ]+):(start|end) -->"
)


def generated_blocks(source: str, name: str | None = None) -> list[tuple[int, int]]:
    """Locate real generated blocks, preserving marker examples inside code."""
    offsets = [0]
    for line in source.splitlines(keepends=True):
        offsets.append(offsets[-1] + len(line))
    ranges = []
    active = None
    for number, line in visible_lines(source):
        for match in MARKER.finditer(without_inline_code(line)):
            if name is not None and match[1] != name:
                continue
            if match[2] == "start" and active is None:
                active = (match[1], offsets[number - 1] + match.start())
            elif match[2] == "end" and active is not None and active[0] == match[1]:
                ranges.append((active[1], offsets[number - 1] + match.end()))
                active = None
            else:
                raise ValueError(f"Unbalanced or duplicate generated block: {match[1]}")
    if active:
        raise ValueError(f"Unbalanced or duplicate generated block: {active[0]}")
    return ranges


def without_generated(source: str) -> str:
    for start, end in reversed(generated_blocks(source)):
        source = source[:start] + source[end:]
    return source


def reference_uses(source: str) -> set[str]:
    return {
        label for _, label, _ in markdown_references(source) if label.startswith("doc:")
    }


def block(source: str, name: str, body: str) -> str:
    """Replace one generated block, rejecting malformed or duplicate markers."""
    start, end = f"<!-- {name}:start -->", f"<!-- {name}:end -->"
    ranges = generated_blocks(source, name)
    if not ranges:
        return source.rstrip() + f"\n\n{start}\n{body}\n{end}\n"
    if len(ranges) != 1:
        raise ValueError(f"Unbalanced or duplicate generated block: {name}")
    first, last = ranges[0]
    return source[:first] + f"{start}\n{body}\n{end}" + source[last:]


class Registry:
    def __init__(self, root: Path, data: dict):
        self.root = root.resolve()
        if data.get("version") != 1:
            raise ValueError("Documentation registry requires version = 1")
        self.pages = data.get("pages", {})
        self.topics = data.get("topics", {})
        self.paths: dict[Path, tuple[str, str]] = {}
        self.errors: list[str] = []
        self._validate()
        if self.errors:
            raise ValueError("\n".join(self.errors))

    @classmethod
    def load(cls, root: Path) -> Registry:
        with (root / "docs/topics.toml").open("rb") as source:
            return cls(root, tomllib.load(source))

    def _validate(self) -> None:
        roots = []
        for identity, page in self.pages.items():
            if not IDENTITY.fullmatch(identity):
                self.errors.append(f"Invalid page ID: {identity}")
            if not page.get("parent"):
                roots.append(identity)
            elif page["parent"] not in self.pages:
                self.errors.append(
                    f"Unknown reading parent for {identity}: {page['parent']}"
                )
            for language in ("en", "zh"):
                relative = page.get(language)
                if not relative or Path(relative).is_absolute():
                    self.errors.append(
                        f"Missing or invalid {language} page for {identity}"
                    )
                    continue
                path = (self.root / relative).resolve()
                if (
                    not path.is_relative_to(self.root)
                    or path.suffix != ".md"
                    or not path.is_file()
                ):
                    self.errors.append(
                        f"Missing or invalid documentation target: {relative}"
                    )
                if path in self.paths:
                    self.errors.append(
                        f"Duplicate documentation destination: {relative}"
                    )
                self.paths[path] = (identity, language)
        if (
            roots != ["project"]
            or self.pages.get("project", {}).get("en") != "README.md"
            or self.pages.get("project", {}).get("zh") != "README_cn.md"
        ):
            self.errors.append(
                "The bilingual root README (project) must be the sole reading root"
            )
        for identity in self.pages:
            visited = set()
            current = identity
            while current in self.pages:
                if current in visited:
                    self.errors.append(f"Reading hierarchy cycle: {identity}")
                    break
                visited.add(current)
                parent = self.pages[current].get("parent")
                if not parent:
                    if current != "project":
                        self.errors.append(
                            f"Page unreachable from root README: {identity}"
                        )
                    break
                current = parent
        targets = set()
        for identity, topic in self.topics.items():
            if not IDENTITY.fullmatch(identity) or identity in self.pages:
                self.errors.append(f"Invalid or duplicate topic ID: {identity}")
            page, anchor = topic.get("page"), topic.get("anchor")
            if (
                page not in self.pages
                or not isinstance(anchor, str)
                or not re.fullmatch(r"doc-[a-z0-9-]+", anchor)
            ):
                self.errors.append(f"Invalid topic target: {identity}")
                continue
            target = (page, anchor)
            if target in targets:
                self.errors.append(f"Duplicate canonical topic destination: {identity}")
            targets.add(target)
            for language in ("en", "zh"):
                relative = self.pages[page].get(language)
                if (
                    relative
                    and (self.root / relative).is_file()
                    and anchor not in anchors(self.root / relative)
                ):
                    self.errors.append(
                        f"Missing {language} anchor for {identity}: {relative}#{anchor}"
                    )

    def target(self, reference: str, language: str) -> Path:
        identity, selected, _ = self.resolve(reference, language)
        return self.root / self.pages[identity][selected]

    def resolve(self, reference: str, language: str) -> tuple[str, str, str]:
        parts = reference.split(":")
        if (
            len(parts) not in (2, 3)
            or parts[0] != "doc"
            or (len(parts) == 3 and parts[2] not in {"en", "zh"})
        ):
            raise ValueError(f"Invalid documentation reference: {reference}")
        identity = parts[1]
        selected = parts[2] if len(parts) == 3 else language
        if identity in self.pages:
            return identity, selected, ""
        if identity in self.topics:
            topic = self.topics[identity]
            return topic["page"], selected, topic["anchor"]
        raise ValueError(f"Unknown documentation topic: {identity}")

    def title(self, identity: str, language: str) -> str:
        source = (self.root / self.pages[identity][language]).read_text()
        for _, line in visible_lines(source):
            if line.startswith("# "):
                return line[2:].strip()
        return identity

    def reading(self, path: Path, source: str) -> str:
        entry = self.paths.get(path.resolve())
        if not entry:
            return source
        identity, language = entry
        if identity == "project":
            return source
        parent = self.pages[identity]["parent"]
        root_label, parent_label, next_label = (
            ("项目 README", "上一级", "深入阅读")
            if language == "zh"
            else ("Project README", "Read before this", "Read next")
        )
        punctuation = "：" if language == "zh" else ":"
        lines = [f"**{parent_label}{punctuation}** [{root_label}][doc:project]"]
        if parent != "project":
            lines[0] += f" → [{self.title(parent, language)}][doc:{parent}]"
        children = [
            child
            for child, value in self.pages.items()
            if value.get("parent") == identity
        ]
        if children:
            lines.extend(["", f"**{next_label}{punctuation}**", ""])
            lines.extend(
                f"- [{self.title(child, language)}][doc:{child}]" for child in children
            )
        return block(source, "doc-reading", "\n".join(lines))

    def render(self, path: Path, source: str) -> str:
        source = self.reading(path, source)
        entry = self.paths.get(path.resolve())
        language = entry[1] if entry else "en"
        uses = reference_uses(source)
        definitions = []
        for reference in sorted(uses):
            identity, selected, fragment = self.resolve(reference, language)
            relative = Path(
                os.path.relpath(self.root / self.pages[identity][selected], path.parent)
            ).as_posix()
            destination = relative + (f"#{fragment}" if fragment else "")
            definitions.append(f"[{reference}]: <{destination}>")
        if definitions or "<!-- doc-links:start -->" in source:
            source = block(source, "doc-links", "\n".join(definitions))
        return source

    def audit(self, files: list[Path]) -> list[str]:
        errors = []
        for path in files:
            if path.name != "AGENTS.md" and path.resolve() not in self.paths:
                errors.append(
                    f"Guide is not reachable from the root README: {path.relative_to(self.root)}"
                )
            content = without_generated(path.read_text())
            for number, destination in link_destinations(content):
                parts = urlsplit(destination)
                if (
                    parts.scheme
                    or parts.netloc
                    or not parts.path
                    or parts.path.startswith("/")
                ):
                    continue
                target = (path.parent / unquote(parts.path)).resolve()
                if (
                    target.suffix == ".md"
                    and target in self.paths
                    and target != path.resolve()
                ):
                    errors.append(
                        f"{path.relative_to(self.root)}:{number}: use a canonical doc: reference for {destination}"
                    )
        # The root has no generated child list: its authored introductions must
        # actually expose each first-level journey, not merely register parents.
        for language in ("en", "zh"):
            root = self.root / self.pages["project"][language]
            uses = reference_uses(without_generated(root.read_text()))
            linked = {
                self.resolve(ref, language)[0]
                for ref in uses
                if self.resolve(ref, language)[1] == language
            }
            for identity, page in self.pages.items():
                if page.get("parent") == "project" and identity not in linked:
                    errors.append(
                        f"Root README {language} does not introduce its child guide: {identity}"
                    )
        return errors
