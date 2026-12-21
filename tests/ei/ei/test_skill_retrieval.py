"""Fixed bilingual relevance judgments against temporary catalog metadata."""

import json
from collections import Counter
from pathlib import Path

import pytest
from ei.core.mission.memory import (
  KeywordRetriever,
  SkillInfo,
  SkillLibrary,
  SkillLibraryError,
)

_CASES = Path(__file__).resolve().parents[1] / "fixtures/skill_queries.jsonl"
_METADATA = _CASES.with_name("skill_metadata.jsonl")


@pytest.fixture
def catalog_dir(tmp_path: Path) -> Path:
  for line in _METADATA.read_text(encoding="utf-8").splitlines():
    info = json.loads(line)
    name = info["name"]
    directory = tmp_path / name
    directory.mkdir()
    (directory / "SKILL.md").write_text(
      f"---\nname: {name}\ndescription: {info['description']}\n"
      f"tags: {json.dumps(info['tags'], ensure_ascii=False)}\n---\nTest body.",
      encoding="utf-8",
    )
  return tmp_path


def test_bilingual_retrieval(catalog_dir: Path) -> None:
  library = SkillLibrary.load(catalog_dir)
  counts: Counter[str] = Counter()
  correct: Counter[str] = Counter()
  failures = []
  for line in _CASES.read_text(encoding="utf-8").splitlines():
    case = json.loads(line)
    group, query, expected = case["group"], case["query"], case["expected"]
    assert expected is None or library.exists(expected)
    results = library.search(query, limit=1)
    actual = results[0].name if results else None
    counts[group] += 1
    if expected == actual:
      correct[group] += 1
    else:
      failures.append((query, expected, actual))
  for group, count in counts.items():
    print(f"{group} {correct[group]}/{count}")
  assert set(counts) == {"zh", "en", "mixed", "negative"}
  assert not failures, failures


def test_field_weights_and_exact_name() -> None:
  ranker = KeywordRetriever(
    (
      SkillInfo("alpha", "camera camera", ("camera", "camera")),
      SkillInfo("beta", "camera"),
      SkillInfo("camera-view", "camera"),
      SkillInfo("camera", "optics"),
      SkillInfo("the", "article"),
    )
  )
  assert ranker.rank("ＣＡＭＥＲＡ", 4) == ("camera", "camera-view", "alpha", "beta")
  assert ranker.rank("camera camera", 2) == ("camera", "camera-view")
  assert ranker.rank("the", 1) == ("the",)
  assert ranker.rank("camera", 0) == ()


def test_boundaries_and_ties() -> None:
  ranker = KeywordRetriever(
    (
      SkillInfo("zulu", "检测物体", ("object",)),
      SkillInfo("alpha", "识别物体", ("object",)),
    )
  )
  assert ranker.rank("OBJECT物体！", 5) == ("alpha", "zulu")
  assert ranker.rank("物", 5) == ()
  assert ranker.rank("测，物", 5) == ()
  assert ranker.rank("objective", 5) == ()
  assert ranker.rank("ject", 5) == ()
  assert ranker.rank("the and a", 5) == ()


def test_injected_retriever(catalog_dir: Path) -> None:
  calls = []

  class Alternate:
    def __init__(self, catalog: tuple[SkillInfo, ...]) -> None:
      assert all(isinstance(item, SkillInfo) for item in catalog)
      self.names = tuple(item.name for item in reversed(catalog))

    def rank(self, query: str, limit: int) -> tuple[str, ...]:
      calls.append((query, limit))
      return self.names[:limit]

  library = SkillLibrary.load(catalog_dir, retriever=Alternate)
  assert library.search(" ", 1) == library.search("a", 0) == ()
  assert library.search("any", 2) == tuple(reversed(library.list_skills()))[:2]
  assert calls == [("any", 2)]


@pytest.mark.parametrize(
  "names",
  [
    ("unknown",),
    ("inspect-scene", "inspect-scene"),
    ("verify-task", "inspect-scene", "task-recovery"),
  ],
)
def test_invalid_ranking(catalog_dir: Path, names: tuple[str, ...]) -> None:
  class Invalid:
    def rank(self, query: str, limit: int) -> tuple[str, ...]:
      return names

  library = SkillLibrary.load(catalog_dir, retriever=lambda _: Invalid())
  with pytest.raises(SkillLibraryError, match="retriever"):
    library.search("invalid", 2)


def test_literal_name_precedes_equivalent_tokens() -> None:
  ranker = KeywordRetriever(
    (
      SkillInfo("scene-inspect", ""),
      SkillInfo("inspect-scene", ""),
    )
  )
  assert ranker.rank("SCENE-INSPECT", 1) == ("scene-inspect",)


def test_backend_failure_propagates(catalog_dir: Path) -> None:
  class Offline:
    def rank(self, query: str, limit: int) -> tuple[str, ...]:
      raise RuntimeError("index unavailable")

  library = SkillLibrary.load(catalog_dir, retriever=lambda _: Offline())
  with pytest.raises(RuntimeError, match="index unavailable"):
    library.search("scene")
  assert library.exists("inspect-scene")
