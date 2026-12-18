"""Mission skill library unit tests and an example catalog smoke test."""

from pathlib import Path

import pytest
from ei.core.mission.memory import SkillInfo, SkillLibrary, SkillLibraryError


def _write(root: Path, name: str, description: str = "Check evidence") -> Path:
  directory = root / name
  directory.mkdir()
  path = directory / "SKILL.md"
  path.write_text(
    f"---\nname: {name}\ndescription: {description}\n---\n# Instructions\n---\nOnlyBody",
    encoding="utf-8",
  )
  return path


def test_example_catalog() -> None:
  library = SkillLibrary.load(Path(__file__).resolve().parents[3] / "examples/skills")
  assert [item.name for item in library.list_skills()] == [
    "inspect-scene",
    "task-recovery",
    "verify-task",
  ]
  (match,) = library.search("观察场景", limit=1)
  assert match.name == "inspect-scene"
  assert library.get_skill(match.name).content.startswith("# Inspect a scene")
  assert library.search("ERROR")[0].name == "task-recovery"
  assert library.search("任务验证")[0].name == "verify-task"


def test_empty_and_missing(tmp_path: Path) -> None:
  (tmp_path / "README.md").touch()
  library = SkillLibrary.load(str(tmp_path))
  assert library.list_skills() == ()
  assert not library.exists("missing")
  with pytest.raises(KeyError):
    library.get_skill("../missing")
  with pytest.raises(SkillLibraryError):
    SkillLibrary.load(tmp_path / "missing")


def test_rank_and_metadata(tmp_path: Path) -> None:
  _write(tmp_path, "zulu", "Check evidence: failures")
  _write(tmp_path, "beta")
  _write(tmp_path, "alpha")
  library = SkillLibrary.load(tmp_path)
  assert library.exists("beta")
  assert library.list_skills()[0] == SkillInfo("alpha", "Check evidence")
  assert library.get_skill("alpha").content == "# Instructions\n---\nOnlyBody"
  assert [i.name for i in library.search("failures CHECK check", 2)] == [
    "zulu",
    "alpha",
  ]
  assert library.search("beta") == (library.get_skill("beta").info,)
  assert library.search("OnlyBody") == library.search("  ") == ()
  assert library.search("check", 0) == library.search("check", -1) == ()


@pytest.mark.parametrize(
  "header",
  [
    "name: other\ndescription: ok",
    "name: test",
    "description: ok",
    "name: test\ndescription: ",
    "name: test\ndescription: " + "a" * 1025,
    "name: test\nname: test\ndescription: ok",
    "name: test\ndescription: ok\nunknown: true",
    "name: test\ndescription: ok\ntags: [",
    "name: test\ndescription: ok\ntags: {}",
    "name: test\ndescription: ok\ntags: [1]",
    'name: test\ndescription: ok\ntags: [" "]',
  ],
)
def test_reject_invalid_metadata(tmp_path: Path, header: str) -> None:
  path = _write(tmp_path, "test")
  path.write_text(f"---\n{header}\n---\nBody", encoding="utf-8")
  with pytest.raises(SkillLibraryError, match="test/SKILL.md"):
    SkillLibrary.load(tmp_path)


@pytest.mark.parametrize("name", ["Bad", "a--b", "-a", "a-", "a" * 65])
def test_invalid_name(tmp_path: Path, name: str) -> None:
  _write(tmp_path, name)
  with pytest.raises(SkillLibraryError):
    SkillLibrary.load(tmp_path)


def test_reload_and_failure_isolation(tmp_path: Path) -> None:
  path = _write(tmp_path, "first")
  previous = SkillLibrary.load(tmp_path)
  original = path.read_bytes()
  _write(tmp_path, "second")
  for invalid in (
    b"\xff",
    b"missing header",
    b"---\nname: first",
    original.split(b"#")[0],
    original + b"x" * (1024 * 1024),
  ):
    path.write_bytes(invalid)
    with pytest.raises(SkillLibraryError):
      SkillLibrary.load(tmp_path)
  path.unlink()
  with pytest.raises(SkillLibraryError):
    SkillLibrary.load(tmp_path)
  assert not previous.exists("second")
  assert previous.get_skill("first").content.endswith("OnlyBody")
  path.write_bytes(original.replace(b"\n", b"\r\n"))
  assert SkillLibrary.load(tmp_path).exists("second")


def test_reject_links(tmp_path: Path) -> None:
  root = tmp_path / "catalog"
  root.mkdir()
  source = _write(tmp_path, "sample")
  link = tmp_path / "link"
  link.symlink_to(root)
  with pytest.raises(SkillLibraryError):
    SkillLibrary.load(link)
  entry = root / "sample"
  entry.symlink_to(source.parent)
  with pytest.raises(SkillLibraryError):
    SkillLibrary.load(root)
  entry.unlink()
  entry.mkdir()
  (entry / "SKILL.md").symlink_to(source)
  with pytest.raises(SkillLibraryError):
    SkillLibrary.load(root)
