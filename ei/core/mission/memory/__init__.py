"""Memory stores and lazy vector recall with separate write paths.

Working, episodic, reference, and local context stores are implemented services.
Future graph nodes may expose these as distinct read, write, and consolidation
roles; no such node registration or second storage implementation lives here.
"""

from __future__ import annotations

from typing import TYPE_CHECKING

from ei.core.mission.memory.consolidate import memory_consolidation_entry
from ei.core.mission.memory.docs import index_docs_corpus, load_docs_corpus
from ei.core.mission.memory.local import LocalMemoryStore
from ei.core.mission.memory.recall import RecallService
from ei.core.mission.memory.reference import ReferenceStore
from ei.core.mission.memory.retrieval import KeywordRetriever, SkillRetriever
from ei.core.mission.memory.skill_context import SkillContext, SkillSelection
from ei.core.mission.memory.skills import (
  Skill,
  SkillInfo,
  SkillLibrary,
  SkillLibraryError,
)
from ei.core.mission.memory.store import EpisodicStore
from ei.core.mission.memory.working import WorkingStore

if TYPE_CHECKING:
  from ei.core.mission.memory.vec import SqliteVecIndex

__all__ = [
  "EpisodicStore",
  "KeywordRetriever",
  "LocalMemoryStore",
  "RecallService",
  "ReferenceStore",
  "Skill",
  "SkillContext",
  "SkillInfo",
  "SkillLibrary",
  "SkillLibraryError",
  "SkillRetriever",
  "SkillSelection",
  "SqliteVecIndex",
  "WorkingStore",
  "index_docs_corpus",
  "load_docs_corpus",
  "memory_consolidation_entry",
]


def __getattr__(name: str) -> object:
  if name == "SqliteVecIndex":
    from ei.core.mission.memory.vec import SqliteVecIndex

    return SqliteVecIndex
  raise AttributeError(f"module {__name__!r} has no attribute {name!r}")
