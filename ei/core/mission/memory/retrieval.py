"""Replaceable metadata retrieval for a single Mission skill snapshot."""

from __future__ import annotations

import re
import unicodedata
from collections import Counter
from typing import TYPE_CHECKING, Protocol

if TYPE_CHECKING:
  from ei.core.mission.memory.skills import SkillInfo


class SkillRetriever(Protocol):
  """Return distinct catalog names in rank order for a positive result limit."""

  def rank(self, query: str, limit: int) -> tuple[str, ...]: ...


_HAN = re.compile(r"([\u3400-\u4dbf\u4e00-\u9fff\U00020000-\U0002fa1f]+)")
_WORD = re.compile(r"[^\W_]+")
_STOP_WORDS = frozenset(
  [
    "a",
    "an",
    "and",
    "are",
    "as",
    "at",
    "be",
    "before",
    "by",
    "can",
    "did",
    "do",
    "does",
    "for",
    "from",
    "how",
    "i",
    "in",
    "is",
    "it",
    "me",
    "of",
    "on",
    "or",
    "please",
    "that",
    "the",
    "their",
    "this",
    "to",
    "was",
    "what",
    "when",
    "where",
    "whether",
    "which",
    "why",
    "with",
    "you",
  ]
)


def _normalize(text: str) -> str:
  return unicodedata.normalize("NFKC", text).casefold().strip()


def _terms(text: str) -> set[str]:
  # Captured Han runs occupy odd slots, so pairs never span punctuation or fields.
  terms: set[str] = set()
  for index, part in enumerate(_HAN.split(_normalize(text))):
    if index % 2:
      terms.update(part[i : i + 2] for i in range(len(part) - 1))
    else:
      terms.update(_WORD.findall(part))
  return terms - _STOP_WORDS


class KeywordRetriever:
  """Build postings once. Repeated terms cannot inflate a skill's score."""

  def __init__(self, catalog: tuple[SkillInfo, ...]) -> None:
    self._names = {info.name for info in catalog}
    self._postings: dict[str, dict[str, int]] = {}
    for info in catalog:
      for weight, fields in enumerate(
        ((info.description,), info.tags, (info.name,)), 1
      ):
        for field in fields:
          for term in _terms(field):
            self._postings.setdefault(term, {})[info.name] = weight

  def rank(self, query: str, limit: int) -> tuple[str, ...]:
    if limit <= 0:
      return ()
    scores: Counter[str] = Counter()
    for term in _terms(query):
      scores.update(self._postings.get(term, {}))
    exact = _normalize(query)
    if exact in self._names:
      scores.setdefault(exact, 0)
    ranked = sorted(scores, key=lambda name: (name != exact, -scores[name], name))
    return tuple(ranked[:limit])
