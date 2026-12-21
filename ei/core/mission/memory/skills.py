"""Read-only catalog of authored procedures for direct Mission callers."""

from __future__ import annotations

import json
import re
import stat
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path

from ei.core.mission.memory.retrieval import KeywordRetriever, SkillRetriever

_MAX_BYTES = 1024 * 1024
_NAME = re.compile(r"[a-z0-9]+(?:-[a-z0-9]+)*")


class SkillLibraryError(ValueError):
  """A source could not produce a complete catalog."""


@dataclass(frozen=True)
class SkillInfo:
  name: str
  description: str
  tags: tuple[str, ...] = ()


@dataclass(frozen=True)
class Skill:
  info: SkillInfo
  content: str


def _parse(directory: str, text: str) -> Skill:
  # Keep the body opaque, including any later Markdown horizontal rules.
  lines = iter(text.splitlines())
  if next(lines, None) != "---":
    raise SkillLibraryError("missing skill header")
  fields: dict[str, str] = {}
  for line in lines:
    if line == "---":
      break
    key, separator, value = line.partition(": ")
    if not separator or key not in {"name", "description", "tags"} or key in fields:
      raise SkillLibraryError("invalid or repeated skill field")
    fields[key] = value.strip()
  else:
    raise SkillLibraryError("unterminated skill header")

  name = fields.get("name", "")
  if name != directory or len(name) > 64 or not _NAME.fullmatch(name):
    raise SkillLibraryError("invalid skill name or directory mismatch")
  description = fields.get("description", "")
  if not 1 <= len(description) <= 1024:
    raise SkillLibraryError("invalid skill description")
  try:
    tags = json.loads(fields.get("tags", "[]"))
  except (ValueError, RecursionError):
    raise SkillLibraryError("invalid skill tags") from None
  if not isinstance(tags, list) or not all(
    isinstance(tag, str) and tag.strip() for tag in tags
  ):
    raise SkillLibraryError("expected nonempty text tags")
  content = "\n".join(lines).strip()
  if not content:
    raise SkillLibraryError("empty skill body")
  return Skill(SkillInfo(name, description, tuple(tags)), content)


def _read(directory: Path) -> Skill:
  path = directory / "SKILL.md"
  try:
    if not stat.S_ISREG(path.lstat().st_mode):
      raise SkillLibraryError("expected a regular skill file")
    with path.open("rb") as stream:
      raw = stream.read(_MAX_BYTES + 1)
    if len(raw) > _MAX_BYTES:
      raise SkillLibraryError("skill exceeds 1 MiB")
    return _parse(directory.name, raw.decode("utf-8"))
  except (OSError, UnicodeError):
    raise SkillLibraryError(
      f"{directory.name}/SKILL.md: unreadable UTF-8 file"
    ) from None
  except SkillLibraryError as error:
    raise SkillLibraryError(f"{directory.name}/SKILL.md: {error}") from None


_RetrieverFactory = Callable[[tuple[SkillInfo, ...]], SkillRetriever]


class SkillLibrary:
  """One snapshot. Refresh by replacing the instance after a successful load."""

  def __init__(
    self, root: Path | str, *, retriever: _RetrieverFactory = KeywordRetriever
  ) -> None:
    self._skills: dict[str, Skill] = {}
    path = Path(root)
    try:
      if not stat.S_ISDIR(path.lstat().st_mode):
        raise SkillLibraryError("expected a local skill directory")
      for child in sorted(path.iterdir()):
        mode = child.lstat().st_mode
        if stat.S_ISLNK(mode):
          raise SkillLibraryError("unexpected link in skill directory")
        if stat.S_ISDIR(mode):
          self._skills[child.name] = _read(child)
    except OSError:
      raise SkillLibraryError("cannot read skill directory") from None

    self._retriever = retriever(self.list_skills())

  @classmethod
  def load(
    cls, root: Path | str, *, retriever: _RetrieverFactory = KeywordRetriever
  ) -> SkillLibrary:
    return cls(root, retriever=retriever)

  def list_skills(self) -> tuple[SkillInfo, ...]:
    return tuple(skill.info for skill in self._skills.values())

  def exists(self, name: str) -> bool:
    return name in self._skills

  def get_skill(self, name: str) -> Skill:
    return self._skills[name]

  def search(self, query: str, limit: int = 5) -> tuple[SkillInfo, ...]:
    if limit <= 0 or not query.strip():
      return ()
    names = self._retriever.rank(query, limit)
    if (
      len(names) > limit
      or len(set(names)) != len(names)
      or any(name not in self._skills for name in names)
    ):
      raise SkillLibraryError("retriever returned invalid skill names")
    return tuple(self._skills[name].info for name in names)
