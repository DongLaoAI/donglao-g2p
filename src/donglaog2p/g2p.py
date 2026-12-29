"""The public API: normalize text, generate phonemes, and supply a lexicon. The work is done by the Rust core (`_native.Core`)."""
from collections.abc import Mapping, Sequence
from typing import Callable, overload

from ._native import Core

LANGUAGES = ("vi", "en")


class G2P:
    def __init__(self, language: str | None = None, *, lexicon: Mapping[str, str] | None = None, compact: bool = False) -> None:
        """Use a language code to fix the reading language, or None to detect Vietnamese/English automatically.
        compact=True makes phones write one char per symbol (see donglaog2p.notation); the lexicon is still written in IPA."""
        if language is not None and (not isinstance(language, str) or language not in LANGUAGES):
            raise ValueError(f"language must be None or one of {LANGUAGES}, got {language!r}")
        if not isinstance(compact, bool):
            raise TypeError("compact must be a bool")
        entries = _entries(lexicon)
        self._args = (language, dict(entries), compact)
        self._core = Core(language, entries, compact)

    def __reduce__(self):
        """Pickle the settings, not the native object, so an instance can be sent to worker processes."""
        return _rebuild, (type(self), *self._args)

    @overload
    def normalize(self, text: str) -> str: ...

    @overload
    def normalize(self, text: Sequence[str]) -> list[str]: ...

    def normalize(self, text: str | Sequence[str]) -> str | list[str]:
        """Expand numbers, dates, money, units and abbreviations for speech; retain language/spelling markers for phones."""
        return self._apply(text, self._core.normalize)

    @overload
    def phones(self, text: str, *, normalized: bool = False) -> str: ...

    @overload
    def phones(self, text: Sequence[str], *, normalized: bool = False) -> list[str]: ...

    def phones(self, text: str | Sequence[str], *, normalized: bool = False) -> str | list[str]:
        """Normalize and pronounce text. Set normalized=True for text returned by normalize with the same configuration."""
        if not isinstance(normalized, bool):
            raise TypeError("normalized must be a bool")
        return self._apply(text, lambda value: self._core.phones(value, normalized))

    @staticmethod
    def _apply(text: str | Sequence[str], function: Callable[[str], str]) -> str | list[str]:
        if isinstance(text, str):
            return function(text)
        if isinstance(text, (bytes, bytearray)) or not isinstance(text, Sequence) or not all(isinstance(item, str) for item in text):
            raise TypeError("text must be a string or a sequence of strings")
        return [function(item) for item in text]


def _rebuild(cls: type, language: str | None, lexicon: dict[str, str], compact: bool) -> "G2P":
    return cls(language, lexicon=lexicon, compact=compact)


def _entries(lexicon: Mapping[str, str] | None) -> list[tuple[str, str]]:
    """The (word, phonemes) pairs of a user lexicon; the Rust core checks what they say."""
    if lexicon is None:
        return []
    if not isinstance(lexicon, Mapping):
        raise TypeError("lexicon must be a mapping of words to phoneme strings")
    for word, phones in lexicon.items():
        if not isinstance(word, str):
            raise ValueError(f"lexicon keys must be single non-empty words, got {word!r}")
        if not isinstance(phones, str):
            raise ValueError(f"lexicon[{word!r}] must be a phoneme string")
    return list(lexicon.items())
