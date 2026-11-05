"""The front-end: text -> normalised words -> phonemes, for Vietnamese, English and the two mixed.

    g2p = G2P(user_lexicon="brands.tsv")
    result = g2p.phonemize("Mã OTP của bạn là 123456, hiệu lực đến 10:30.")
    result.to_string()        # phoneme tokens, `|` between words
    result.guessed()          # words whose phonemes were not looked up

The stages, in order: Unicode NFC -> `segment.Tagger` (typed segments, explicit tags) -> `lid.LanguageID` (language of each
word) -> language of the remaining segments from their neighbours -> verbalisation (`vi/`, `en/`) -> per word: user lexicon,
then Vietnamese syllable rules, or English dictionary / inflection / compound / learned model / spelling.

The two halves also work apart. `normalize(text)` stops after verbalisation and returns text in which every number, date,
abbreviation... has been said, English words are wrapped in `<en>...</en>` (Vietnamese is the unmarked language; the other way
round when `default_lang="en"`) and spelled or hand-phonemised words carry `<spell>` / `<phoneme>`. `convert(text)` reads such
text: no pattern matching and no language detection, only lookups, so it is the fast half. `convert(normalize(x))` equals
`phones(x)`. Lists are processed by several processes with `workers=`.
"""
from __future__ import annotations

import hashlib
import multiprocessing
import os
import re
import unicodedata
from pathlib import Path
from typing import Dict, List, Optional, Sequence, Tuple, Union

from . import phoneset
from .en import arpabet
from .en import heteronyms
from .en.lexicon import Lexicon
from .en.verbalize import EnVerbalizer
from .lid import LanguageID
from .schema import G2PResult, Token
from .segment import Segment, Tagger
from .tables import DATA_DIR, Tables
from .userlex import UserEntry, UserLexicon
from .vi import numbers as vi_numbers
from .vi import orthography as orth
from .vi import syllable as vi_syllable
from .vi.verbalize import ViVerbalizer
from .words import Context, Word

VERSION = "0.0.1"
_SENTENCE_END = ".!?"
_NEUTRAL_FROM_USER = ("word", "acronym", "code", "abbrev")
_USER_LOOKUP_KINDS = frozenset(_NEUTRAL_FROM_USER)


_MIN_CHUNK = 64
_MIN_PER_WORKER = 250
_CACHE_LIMIT = 500_000  # entries per memo before it is emptied: bounded memory on very long, very noisy runs
_ACTIVE: Optional["G2P"] = None  # the G2P whose method the worker processes run (inherited through fork)

_PLACEHOLDER = re.compile(rb"\x01(\d+)\x02")
_CONVERT = re.compile(
    r"""
    (?P<spell><spell>(?P<spelled>[^<]*)</spell>)
    |(?P<phoneme><phoneme\s+ph="(?P<ph>[^"]*)"(?P<src>\s+src="user")?>(?P<said>[^<]*)</phoneme>)
    |(?P<open><(?P<lang>en|vi)>)
    |(?P<close></(?:en|vi)>)
    |(?P<word>[^\W\d_]+(?:['’][^\W\d_]+)*)
    |(?P<punct>[.,!?;:…]+)
    |(?P<digits>\d+)
    |(?P<blank>[\s\u00ad\u200b-\u200f\u2060\ufeff]+)
    |(?P<other>.)
    """,
    re.VERBOSE | re.IGNORECASE | re.DOTALL,
)


def _run_chunk(job):
    method, chunk, marks = job
    if method == "phones" and _ACTIVE._rs is not None:
        return _ACTIVE._batch(method, chunk, marks, 1)
    function = getattr(_ACTIVE, method)
    return [function(text, **marks) for text in chunk]


def _punct_mark(text: str) -> Optional[str]:
    """The pause/terminator a run of punctuation stands for, or None (quotes, brackets: not read)."""
    for mark in ("?", "!"):
        if mark in text:
            return mark
    if "." in text or "…" in text:
        return "."
    if any(c in text for c in ",;:"):
        return ","
    return None


class G2P:
    def __init__(
        self,
        *,
        user_lexicon: Union[None, str, Path, Sequence[Union[str, Path]]] = None,
        tables_dir: Optional[str] = None,
        en_model: Union[None, str, Path] = "auto",
        default_lang: str = "vi",
        numbers: str = "north",
        glottal_onset: bool = False,
        switch_cost: float = 2.0,
        model_device: str = "cpu",
        native: Union[bool, str, Path, None] = "auto",
        restore_accents: Union[bool, str, Path] = False,
    ) -> None:
        if default_lang not in ("vi", "en"):
            raise ValueError(f"default_lang must be 'vi' or 'en', got {default_lang!r}")
        if numbers not in ("north", "south"):
            raise ValueError(f"numbers must be 'north' or 'south', got {numbers!r}")
        self.default_lang = default_lang
        self.glottal_onset = glottal_onset
        self.tables = Tables(tables_dir)
        self.lexicon = Lexicon()
        self.user = UserLexicon(user_lexicon)
        self.vi = ViVerbalizer(self.tables, vi_numbers.NORTH if numbers == "north" else vi_numbers.SOUTH)
        self.en = EnVerbalizer(self.tables)
        self.acronyms: Dict[str, Tuple[str, bool]] = {
            key: (row[0], len(row) > 1 and row[1] == "any") for key, row in self.tables.mapping("acronyms.tsv").items()
        }
        function_words = frozenset(row[0].lower() for row in self.tables.rows("en/function_words.tsv"))
        self.lid = LanguageID(self.lexicon, function_words, default_lang, switch_cost)
        self.tagger = Tagger(
            units=sorted(set(self.vi.unit_names) | set(self.en.unit_names)),
            abbreviations=sorted(set(self.vi.abbreviations) | set(self.en.abbreviations)),
        )
        self._has_user = bool(self.user.entries)
        self._acronym_any = frozenset(key for key, (_, anywhere) in self.acronyms.items() if anywhere)
        self._heteronyms = frozenset(w for w in self.lexicon.entries if heteronyms.is_heteronym(w))
        # Reading a word is a pure function of its spelling (heteronyms excepted), and a language has few distinct words: memoise.
        self._vi_cache: Dict[str, Tuple[tuple, ...]] = {}
        self._en_cache: Dict[str, tuple] = {}
        self._syllable_cache: Dict[str, Optional[Tuple[str, ...]]] = {}
        self._model = None  # an en.model.OovModel when a checkpoint is available; torch is only imported then
        model_path = DATA_DIR / "en" / "g2p.pt" if en_model == "auto" else en_model
        if model_path and Path(model_path).exists():
            from .en.model import OovModel

            self._model = OovModel(Path(model_path), model_device)
        self._restorer = None  # restore.AccentRestorer: toneless Vietnamese words get their accents back
        self._restorer_path: Optional[Path] = None
        if restore_accents:
            from .restore import DEFAULT_MODEL, AccentRestorer

            self._restorer_path = DEFAULT_MODEL if restore_accents is True else Path(restore_accents)
            self._restorer = AccentRestorer(self._restorer_path)
        self.version = self._version(model_path if self._model else None)
        self._native = None  # a native.NativeEngine when the Rust core is in use (the second half, `convert`)
        self._rs = None  # the same engine when it may also read the first half, `normalize`
        self._nc = None  # the native module, imported only when asked for
        self._native_args = (default_lang, numbers, switch_cost, tables_dir)
        self.native_status = "disabled"
        if native not in (False, None):
            self._init_native(native)

    @property
    def model(self):
        return self._model

    @model.setter
    def model(self, value) -> None:
        self._model = value
        self._en_cache.clear()  # cached readings may have come from the old model

    def _init_native(self, spec) -> None:
        """Use the native core if there is a build that matches this checkout (see `native.py`). It reads the second half
        (`convert`) always; the first half (`normalize`) only when the options it does not implement are off (user lexicon,
        accent restoration), with the Python code as the fallback."""
        from . import native as native_core

        directory = native_core.BUILD_DIR if spec in (True, "auto") else Path(spec)
        reason = native_core.usable(directory, self.lexicon, self.glottal_onset)
        if reason is None:
            default_lang, numbers, switch_cost, tables_dir = self._native_args
            try:
                self._native = native_core.NativeEngine(directory, default_lang, numbers, switch_cost, tables_dir)
                self._nc = native_core
                self.native_status = f"native ({directory})"
                if self._has_user or self._restorer is not None:
                    self.native_status += "; normalize in Python (user lexicon or accent restoration in use)"
                else:
                    self._rs = self._native
                return
            except (OSError, RuntimeError) as error:
                reason = f"cannot load the native core: {error}"
        self.native_status = reason
        if spec is True:
            raise RuntimeError(reason)

    def _version(self, model_path: Optional[Path]) -> str:
        digest = hashlib.sha256(VERSION.encode())
        digest.update(self.lexicon.path.read_bytes())
        digest.update(self.tables.fingerprint().encode())
        for path in self.user.files:
            digest.update(Path(path).read_bytes())
        if model_path:
            digest.update(Path(model_path).read_bytes())
        if self._restorer_path is not None:
            digest.update(self._restorer_path.read_bytes())
        digest.update(f"{self.default_lang}{self.glottal_onset}{self.vi.style}".encode())
        return f"{VERSION}+{digest.hexdigest()[:12]}"

    # -- public --------------------------------------------------------------------------------------------------------
    def phonemize(self, text: str) -> G2PResult:
        """Text to a `G2PResult` (tokens with language, source and span, in the original text)."""
        words, text, dropped = self._words(text)
        return G2PResult(text, tuple(self._read_all(words)), self.version, dropped)

    def normalize(self, text: Union[str, Sequence[str]], workers: Optional[int] = None) -> Union[str, List[str]]:
        """First half: say numbers, dates, abbreviations...; return text with language runs tagged (see the module docstring)."""
        if not isinstance(text, str):
            return self._many("normalize", text, workers)
        if self._rs is not None:
            done = self._rs.normalize(text)
            if done is not None:
                return done
        return self._serialize(self._words(text)[0])

    def convert(self, text: Union[str, Sequence[str]], workers: Optional[int] = None, **marks) -> Union[str, List[str]]:
        """Second half: phoneme string of normalised text. Untagged words are read in `default_lang`; nothing is detected."""
        if not isinstance(text, str):
            return self._many("convert", text, workers, marks)
        if self._native is not None:
            done = self._convert_native(text, marks)
            if done is not None:
                return done
        return self._convert_python(text, marks)

    def phones(self, text: Union[str, Sequence[str]], workers: Optional[int] = None, **marks) -> Union[str, List[str]]:
        """Both halves in one go: the phoneme string of a text, or of each text of a list."""
        if not isinstance(text, str):
            return self._many("phones", text, workers, marks)
        if self._native is not None:  # same result as phonemize(text), with the second half in C
            done = self._convert_native(self.normalize(text), marks)
            if done is not None:
                return done
        return self.phonemize(text).to_string(**marks)

    def phonemize_batch(self, texts: Sequence[str], workers: Optional[int] = None) -> List[G2PResult]:
        return self._many("phonemize", texts, workers)

    # -- the native second half -----------------------------------------------------------------------------------------
    _NATIVE_MARKS = frozenset({"syllable_marks", "word_marks", "lang_marks"})

    def _native_flags(self, marks: dict) -> Optional[Tuple[int, bool, bool]]:
        """`(native flags, syllable marks, word marks)`, or None for marks the core does not implement."""
        if not self._NATIVE_MARKS.issuperset(marks):
            return None
        native_core = self._nc
        syllables, word_marks = bool(marks.get("syllable_marks", False)), bool(marks.get("word_marks", True))
        flags = (native_core.SYLLABLES if syllables else 0) | (native_core.LANG_MARKS if marks.get("lang_marks") else 0) | (
            native_core.WORD_MARKS if word_marks else 0)
        return flags, syllables, word_marks

    def _convert_native(self, text: str, marks: dict) -> Optional[str]:
        """`convert` with the native core doing the scan and the lookups; the words it hands back are read by the Python code that
        `convert` would have used, so the result is the same. None means "use the Python path" (text the core does not scan,
        unusual marks, a word that reads as nothing)."""
        spec = self._native_flags(marks)
        if spec is None:
            return None
        flags, syllables, word_marks = spec
        try:
            data = text.encode("utf-8")
        except UnicodeEncodeError:
            return None
        result = self._native.convert(data, 0 if self.default_lang == "vi" else 1, flags)
        if result is None:
            return None
        return self._resolve(data, result[0], result[1], syllables, word_marks)

    def _resolve(self, data: bytes, out: bytes, misses: list, syllables: bool, word_marks: bool) -> Optional[str]:
        """The phoneme string of normalised text `data`, given the native stream `out` with placeholders and the `misses` it handed
        back: the words it could not decide are read here. None: a word read as nothing, let the Python path settle it."""
        native_core = self._nc
        if not misses:
            return out.decode("utf-8")
        expansions: List[bytes] = []
        for kind, lang_id, start, end, prev_start, prev_end, next_start, next_end, first in misses:
            lang = "en" if lang_id == 1 else "vi"
            source = data[start:end].decode("utf-8")
            if kind == native_core.MISS_WORD:
                word = Word(source, lang)
                if lang == "vi":
                    tokens = self._read_vi(word)
                else:
                    prev = data[prev_start:prev_end].decode("utf-8").lower() if prev_start >= 0 else None
                    nxt = data[next_start:next_end].decode("utf-8").lower() if next_start >= 0 else None
                    tokens = [self._read_en(word, prev, nxt, bool(first))]
            else:  # spelled words, explicit phonemes, digits: one word, no context needed
                words, _ = self._parse(source, lang)
                tokens = self._read_all(words)
            items = []
            for token in tokens:
                phones: List[str] = []
                for k, syllable in enumerate(token.syllables):
                    if k and syllables:
                        phones.append(phoneset.SYLLABLE_BOUNDARY)
                    phones.extend(syllable)
                if not phones:
                    return None  # a token without phonemes shifts the separators: let the Python path settle it
                items.append(" ".join(phones))
            if not items:
                return None
            expansions.append((" | " if word_marks else " ").join(items).encode("utf-8"))
        return _PLACEHOLDER.sub(lambda m: expansions[int(m.group(1))], out).decode("utf-8")

    # -- many texts, several processes -----------------------------------------------------------------------------------
    def _many(self, method: str, texts: Sequence[str], workers: Optional[int], marks: Optional[dict] = None) -> list:
        """`method` over a list. `workers=None` or 1 runs here; 0 uses every core; n uses at most n processes (fork, so the
        dictionary and the caches are inherited, not pickled). Short lists are not worth a pool and run here."""
        marks = marks or {}
        texts = list(texts)
        if workers == 0:
            workers = os.cpu_count() or 1
        # A process costs a fork and its share of the pickling: give each at least _MIN_PER_WORKER texts.
        workers = min(workers or 1, max(1, len(texts) // _MIN_PER_WORKER))
        chunk = max(_MIN_CHUNK, -(-len(texts) // (workers * 4)))
        if self._native is not None and (method == "convert" or (self._rs is not None and method in ("normalize", "phones"))):
            # native threads, no processes: the Rust core does not hold the GIL, nothing is forked or pickled. `phones` has Python
            # work left per text (the words the core hands back), which threads would serialise: it goes to processes below, each
            # reading its share in one native call.
            if method != "phones" or workers == 1:
                return self._batch(method, texts, marks, workers)
        if workers == 1:
            return [getattr(self, method)(t, **marks) for t in texts]
        if "fork" not in multiprocessing.get_all_start_methods():
            raise RuntimeError("workers needs the fork start method (Linux, macOS with fork); run with workers=None here")
        global _ACTIVE
        _ACTIVE = self
        jobs = [(method, texts[i:i + chunk], marks) for i in range(0, len(texts), chunk)]
        with multiprocessing.get_context("fork").Pool(min(workers, len(jobs))) as pool:
            parts = pool.map(_run_chunk, jobs, chunksize=1)
        return [item for part in parts for item in part]

    def _batch(self, method: str, texts: List[str], marks: dict, threads: int) -> list:
        """`normalize`, `convert` or `phones` over a list with the native core reading every text in one call (on `threads` native
        threads); the texts it hands back, and the words it leaves, are read by the Python code, so the results are the same as one
        text at a time."""
        native_core = self._nc
        if method == "normalize":
            tagged = self._rs.normalize_many(texts, threads)
            return [done if done is not None else self._serialize(self._words(t)[0]) for t, done in zip(texts, tagged)]
        spec = self._native_flags(marks)
        if spec is None:
            return [getattr(self, method)(t, **marks) for t in texts]
        flags, syllables, word_marks = spec
        encoded = []
        for t in texts:
            try:
                encoded.append(t.encode("utf-8"))
            except UnicodeEncodeError:
                encoded.append(b"\xff")  # the core refuses it and the Python code reads the text
        both = method == "phones"
        mode = native_core.MODE_NORMALIZE | native_core.MODE_CONVERT if both else native_core.MODE_CONVERT
        items = self._native.run_batch(encoded, mode, threads, 0 if self.default_lang == "vi" else 1, flags)
        out = []
        for t, data, (status, tagged, stream, misses) in zip(texts, encoded, items):
            result = None
            if status == native_core.ST_DONE:
                result = stream.decode("utf-8")
            elif status == native_core.ST_MISSES:
                result = self._resolve(tagged if both else data, stream, misses, syllables, word_marks)
            elif both and status == native_core.ST_REFUSED:
                result = self._convert_native(self._serialize(self._words(t)[0]), marks)
            if result is None:
                result = self.phonemize(t).to_string(**marks) if both else self._convert_python(t, marks)
            out.append(result)
        return out

    def _convert_python(self, text: str, marks: dict) -> str:
        words, _ = self._parse(text)
        return G2PResult(text, tuple(self._read_all(words)), self.version).to_string(**marks)

    def _words(self, text: str) -> Tuple[List[Word], str, Tuple[str, ...]]:
        """The first half: `(words to read, text after NFC, characters not read)`."""
        text = unicodedata.normalize("NFC", text)
        tagged = self.tagger.tag(text)
        segments = self._expand_aliases(list(tagged.segments))
        languages = self._languages(segments)
        if self._restorer is not None:
            segments = self._restore_accents(segments, languages)
        return self._verbalize(segments, languages), text, tagged.dropped

    def _serialize(self, words: List[Word]) -> str:
        """Words -> normalised text: runs in the non-default language are tagged, spelled and hand-phonemised words carry their
        own tag, punctuation sticks to the word before it."""
        other = "en" if self.default_lang == "vi" else "vi"
        out: List[str] = []
        run = self.default_lang
        for word in words:
            if word.mode == "punct":
                if out:
                    out[-1] += word.text
                else:
                    out.append(word.text)
                continue
            piece = word.text
            if word.mode == "spell":
                piece = f"<spell>{piece}</spell>"
            elif word.mode == "phones":
                source = ' src="user"' if word.source == "user" else ""
                piece = f'<phoneme ph="{" ".join(word.phones)}"{source}>{piece}</phoneme>'
            if word.lang != run:
                if run == other:
                    out[-1] += f"</{other}>"
                run = word.lang
                if run == other:
                    piece = f"<{other}>{piece}"
            out.append(piece)
        if run == other and out:
            out[-1] += f"</{other}>"
        return " ".join(out)

    def _parse(self, text: str, lang: Optional[str] = None) -> Tuple[List[Word], Tuple[str, ...]]:
        """Normalised text -> words, by one pass of a small scanner: tags, words, punctuation, digits."""
        words: List[Word] = []
        dropped: List[str] = []
        lang = lang or self.default_lang
        for m in _CONVERT.finditer(text):
            kind = m.lastgroup
            if kind == "word":
                words.append(Word(m.group(), lang, "word", m.span()))
            elif kind == "blank":
                continue
            elif kind == "punct":
                mark = _punct_mark(m.group())
                if mark:
                    words.append(Word(mark, lang, "punct", m.span()))
            elif kind == "open":
                lang = m.group("lang").lower()
            elif kind == "close":
                lang = self.default_lang
            elif kind == "spell":
                words.append(Word(m.group("spelled"), lang, "spell", m.span()))
            elif kind == "phoneme":
                tokens = tuple(m.group("ph").split())
                if phoneset.check(tokens) or not tokens:
                    raise ValueError(f"<phoneme> needs ph tokens from the phoneme vocabulary, got {m.group('ph')!r}")
                words.append(Word(m.group("said"), lang, "phones", m.span(), tokens, "user" if m.group("src") else "explicit"))
            elif kind == "digits":
                words.append(Word(m.group(), lang, "spell", m.span()))
            else:
                dropped.append(m.group())
        return words, tuple(dict.fromkeys(dropped))

    def _expand_aliases(self, segments: List[Segment], depth: int = 0) -> List[Segment]:
        """A user-lexicon alias is replaced by the segments of its text, which then go through language assignment like any
        other text (so "south telecom" is read as English inside a Vietnamese sentence)."""
        if not self.user.entries:
            return segments
        out: List[Segment] = []
        for seg in segments:
            user = self._user_entry(seg)
            if user is None or user.kind != "alias" or depth >= 3:
                out.append(seg)
                continue
            forced = seg.lang or (user.lang if user.lang != "any" else None)
            for inner in self._expand_aliases(list(self.tagger.tag(user.value).segments), depth + 1):
                out.append(Segment(inner.kind, inner.text, seg.start, seg.end, forced or inner.lang, inner.data))
        return out

    # -- language ------------------------------------------------------------------------------------------------------
    def _user_entry(self, seg: Segment) -> Optional[UserEntry]:
        return self.user.get(seg.text) if self._has_user and seg.kind in _USER_LOOKUP_KINDS else None

    def _acronym_like(self, seg: Segment) -> bool:
        """A lower- or mixed-case token that is an acronym for sure (otp, eKYC); ordinary-word acronyms need capitals."""
        return seg.kind == "word" and seg.text.lower() in self._acronym_any

    def _languages(self, segments: List[Segment]) -> List[str]:
        n = len(segments)
        known: List[Optional[str]] = [None] * n
        lid_index: List[int] = []
        acronym_any, has_user = self._acronym_any, self._has_user
        for i, seg in enumerate(segments):
            if seg.lang:
                known[i] = seg.lang
            elif has_user and (user := self._user_entry(seg)) is not None:
                if user.lang != "any":
                    known[i] = user.lang
            elif seg.kind == "word" and seg.text.lower() not in acronym_any:
                lid_index.append(i)
        assigned = self.lid.assign([segments[i].text for i in lid_index], [segments[i].lang for i in lid_index])
        for i, lang in zip(lid_index, assigned):
            known[i] = lang
        # Everything else (numbers, dates, acronyms, units...) reads in the language of its neighbours: the previous one in the
        # same sentence, else the next one, else the default.
        resolved: List[str] = []
        for i in range(n):
            if known[i] is not None:
                resolved.append(known[i])
                continue
            lang = None
            for j in range(i - 1, -1, -1):
                if segments[j].kind == "punct" and any(c in segments[j].text for c in _SENTENCE_END):
                    break
                if segments[j].kind != "punct":
                    lang = resolved[j]
                    break
            if lang is None:
                lang = next((known[j] for j in range(i + 1, n) if known[j] is not None), self.default_lang)
            resolved.append(lang)
        return resolved

    def _restore_accents(self, segments: List[Segment], languages: List[str]) -> List[Segment]:
        """Give toneless Vietnamese words their accents, run by run: consecutive Vietnamese `word` segments are restored together
        (marked words stay and anchor their neighbours); a number, an English word or punctuation ends a run."""
        from .restore import match_case

        def restorable(i: int) -> bool:
            seg = segments[i]
            return (seg.kind == "word" and languages[i] == "vi" and seg.text.lower() not in self._acronym_any
                    and not (self._has_user and self._user_entry(seg) is not None))

        out = list(segments)
        i, n = 0, len(segments)
        while i < n:
            if not restorable(i):
                i += 1
                continue
            j = i
            while j < n and restorable(j):
                j += 1
            for k, restored in zip(range(i, j), self._restorer.restore([segments[k].text for k in range(i, j)])):
                original = segments[k].text
                if orth.clean(original) != restored:  # only words that changed; the rest keep their exact spelling
                    out[k] = segments[k]._replace(text=match_case(original, restored))
            i = j
        return out

    # -- verbalisation -------------------------------------------------------------------------------------------------
    def _context(self, segments: List[Segment], i: int, lang: str) -> Context:
        prev = segments[i - 1] if i else None
        nxt = segments[i + 1] if i + 1 < len(segments) else None
        return Context(
            lang,
            prev.text.lower() if prev is not None and prev.kind == "word" else None,
            nxt.text.lower() if nxt is not None and nxt.kind == "word" else None,
            lambda word: self.lexicon.known(word),
        )

    def _verbalize(self, segments: List[Segment], languages: List[str]) -> List[Word]:
        words: List[Word] = []
        plain = not self._has_user  # without a user lexicon a word is only special if it is an acronym that is never a word
        acronym_any = self._acronym_any
        for i, seg in enumerate(segments):
            lang, span = languages[i], (seg.start, seg.end)
            if plain and seg.kind == "word" and seg.text.lower() not in acronym_any:
                words.append(Word(seg.text, lang, "word", span))
                continue
            words.extend(w.at(span) for w in self._segment_words(segments, i, lang))
        return words

    def _segment_words(self, segments: List[Segment], i: int, lang: str) -> List[Word]:
        seg = segments[i]
        kind = seg.kind
        if kind == "punct":
            return self._punct_words(segments, i, lang)
        if kind == "phones":
            return [Word(seg.text, lang, "phones", phones=tuple(seg.data["phones"]))]
        user = self._user_entry(seg)
        if user is not None:
            return self._user_words(seg.text, user, lang)
        if kind == "word":
            if self._acronym_like(seg):
                return self._acronym_words(seg.text, lang)
            return [Word(seg.text, lang)]
        if kind == "acronym":
            return self._acronym_words(seg.text, lang)
        if kind == "abbrev":
            return self._abbreviation_words(seg.text, lang)
        if kind == "spell":
            return [Word(seg.text, lang, "spell")]
        verbalizer = self.vi if lang == "vi" else self.en
        return verbalizer.verbalize(seg, self._context(segments, i, lang))

    def _punct_words(self, segments: List[Segment], i: int, lang: str) -> List[Word]:
        seg = segments[i]
        if set(seg.text) <= set("–—-"):
            before = segments[i - 1] if i else None
            after = segments[i + 1] if i + 1 < len(segments) else None
            joined = before is not None and after is not None and before.end == seg.start and after.start == seg.end
            return [] if joined else [Word(",", lang, "punct")]
        mark = _punct_mark(seg.text)
        return [Word(mark, lang, "punct")] if mark else []

    def _user_words(self, text: str, user: UserEntry, lang: str) -> List[Word]:
        lang = lang if user.lang == "any" else user.lang
        if user.kind == "spell":
            return [Word(text, lang, "spell")]
        if user.kind == "alias":  # normally expanded earlier; this is the nesting limit
            return [Word(w, lang) for w in user.value.split()]
        if user.kind == "arpa":
            phones_list: List[str] = []
            for k, syllable in enumerate(arpabet.to_syllables(user.value)):
                if k:
                    phones_list.append(phoneset.SYLLABLE_BOUNDARY)
                phones_list.extend(syllable)
            phones = tuple(phones_list)
        else:
            phones = tuple(t for t in user.value.split())
        return [Word(text, lang, "phones", phones=phones, source="user")]

    def _acronym_words(self, text: str, lang: str) -> List[Word]:
        key = text.lower()
        entry = self.acronyms.get(key)
        if entry is not None:
            mode = entry[0]
        else:
            mode = "word" if len(text) >= 4 and self.lexicon.known(key) else "spell"
        return [Word(text, "en", "word")] if mode == "word" else [Word(text, lang, "spell")]

    def _abbreviation_words(self, text: str, lang: str) -> List[Word]:
        key = text.lower()
        order = ((self.vi.abbreviations, "vi"), (self.en.abbreviations, "en"))
        if lang == "en":
            order = order[::-1]
        for table, table_lang in order:
            if key in table:
                return [Word(w, table_lang) for w in table[key].split()]
        return [Word(text, lang)]

    # -- phonemes ------------------------------------------------------------------------------------------------------
    def _read_all(self, words: List[Word]) -> List[Token]:
        tokens: List[Token] = []
        seen_word = False  # something other than punctuation has been read
        sentence_start = True  # nothing read yet, or the last token ended a sentence
        for i, word in enumerate(words):
            mode = word.mode
            if mode == "punct":
                self._add_punct(tokens, word)
                sentence_start = word.text in _SENTENCE_END
                continue
            if mode == "phones":
                tokens.append(self._explicit(word))
            elif mode == "spell":
                tokens.extend(self._spell(word))
            elif word.lang == "vi":
                tokens.extend(self._read_vi(word))
            else:
                prev = self._english_neighbour(words, i, -1)
                nxt = self._english_neighbour(words, i, 1)
                tokens.append(self._read_en(word, prev, nxt, sentence_start or not seen_word))
            seen_word = True
            sentence_start = False
        return tokens

    @staticmethod
    def _english_neighbour(words: List[Word], i: int, step: int) -> Optional[str]:
        j = i + step
        if 0 <= j < len(words) and words[j].lang == "en" and words[j].mode == "word":
            return words[j].text.lower()
        return None

    @staticmethod
    def _add_punct(tokens: List[Token], word: Word) -> None:
        rank = {"?": 3, "!": 2, ".": 1, ",": 0}
        if tokens and tokens[-1].kind == "punct":
            if rank[word.text] > rank[tokens[-1].text]:
                tokens[-1] = Token(word.text, "sym", "punct", ((word.text,),), "punct", word.span)
            return
        tokens.append(Token(word.text, "sym", "punct", ((word.text,),), "punct", word.span))

    @staticmethod
    def _explicit(word: Word) -> Token:
        syllables, current = [], []
        for token in word.phones:
            if token == phoneset.SYLLABLE_BOUNDARY:
                if current:
                    syllables.append(tuple(current))
                current = []
            else:
                current.append(token)
        if current:
            syllables.append(tuple(current))
        return Token(word.text, word.lang, "word", tuple(syllables), word.source, word.span)

    # Vietnamese
    def _vi_syllable(self, text: str) -> Optional[Tuple[str, ...]]:
        cache = self._syllable_cache
        if text not in cache:
            if len(cache) >= _CACHE_LIMIT:
                cache.clear()
            phones = vi_syllable.phonemize(text, glottal_onset=self.glottal_onset)
            cache[text] = tuple(phones) if phones else None
        return cache[text]

    def _read_vi(self, word: Word) -> List[Token]:
        text = word.text
        entries = self._vi_cache.get(text)
        if entries is None:
            if len(self._vi_cache) >= _CACHE_LIMIT:
                self._vi_cache.clear()
            entries = self._vi_cache[text] = self._read_vi_uncached(text)
        return [Token(*entry, word.span) for entry in entries]

    def _read_vi_uncached(self, text: str) -> Tuple[tuple, ...]:
        """`(text, lang, kind, syllables, source)` per token of a Vietnamese word."""
        syllable = self._vi_syllable(text)
        if syllable:
            return ((text, "vi", "word", (syllable,), "rule"),)
        pieces = vi_syllable.split_syllables(text)  # a toneless run: "thongbao"
        if pieces and len(orth.strip_accents(text)) == len("".join(pieces)):
            return tuple((p, "vi", "word", (self._vi_syllable(p),), "rule") for p in pieces)
        tokens = self._spell(Word(text, "vi", "spell"), "spell" if len(text) == 1 else "fallback")
        return tuple(t[:5] for t in tokens)

    # English
    def _read_en(self, word: Word, prev: Optional[str], nxt: Optional[str], first: bool) -> Token:
        original = word.text
        entry = self._en_cache.get(original)
        if entry is not None:
            return Token(*entry, word.span)
        low = orth.strip_accents(original).replace("’", "'").replace("‘", "'")
        found = self._en_pron(low, prev, nxt, first, original[:1].isupper())
        if found is None and "'" in low:
            found = self._en_pron(low.replace("'", ""), prev, nxt, first, original[:1].isupper())
        if found is None:
            token = self._spell_token(Word(original, "en", "spell", word.span), False, "fallback")
        else:
            pron, source = found
            token = Token(original, "en", "word", arpabet.to_syllables(pron), source, word.span)
        if low not in self._heteronyms and low.replace("'", "") not in self._heteronyms:
            if len(self._en_cache) >= _CACHE_LIMIT:
                self._en_cache.clear()
            self._en_cache[original] = token[:5]  # the reading does not depend on the neighbours
        return token

    def _en_pron(self, low: str, prev, nxt, first, capitalised) -> Optional[Tuple[str, str]]:
        variants = self.lexicon.variants(low)
        if len(variants) > 1 and heteronyms.is_heteronym(low):
            index = heteronyms.choose(low, prev, nxt, first, capitalised)
            return variants[min(index, len(variants) - 1)], "lexicon"
        found = self.lexicon.lookup(low)
        if found is not None:
            return found
        segmented = self.lexicon.segment(low)
        if segmented is not None:
            return segmented, "segment"
        if self.model is not None:
            predicted = self.model(low)
            if predicted and arpabet.is_valid(predicted):
                return predicted, "model"
        return None

    # Spelling
    def _spell(self, word: Word, source: str = "spell") -> List[Token]:
        return [self._spell_token(Word(c, word.lang, "spell", word.span), True, source) for c in word.text if c.isalnum()]

    def _spell_token(self, word: Word, single: bool, source: str = "spell") -> Token:
        if not single:
            tokens = self._spell(word, source)
            syllables = tuple(s for t in tokens for s in t.syllables)
            return Token(word.text, word.lang, "spell", syllables, source, word.span)
        letter, text = word.text, word.text
        if word.lang == "vi":
            name = self.vi.spell_letter(letter) or ""
            syllables = tuple(s for s in (self._vi_syllable(part) for part in name.split()) if s)
            if letter.isdecimal():
                text = name  # the token shows the word that was read, never a digit
        else:
            if letter.isdecimal():
                text = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"][int(letter)]
                pron = self.lexicon.lookup(text)[0]
            else:
                pron = arpabet.spell_letter(letter) if letter.isascii() else ""
            syllables = arpabet.to_syllables(pron) if pron else ()
        return Token(text, word.lang, "spell", syllables, source, word.span)
