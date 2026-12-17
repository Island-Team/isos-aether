"""Standard library interfaces shared with CPython 3.10."""

import sys

__all__ = ["StrEnum", "timeout", "tomllib"]

if sys.version_info >= (3, 11):
  from asyncio import timeout
  from enum import StrEnum

  import tomllib
else:
  from enum import Enum

  import tomli as tomllib
  from async_timeout import timeout

  class StrEnum(str, Enum):
    __str__ = str.__str__
    __format__ = str.__format__
