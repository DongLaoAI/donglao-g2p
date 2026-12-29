import re

import pytest

from donglaog2p import G2P


@pytest.fixture(scope="session")
def g2p():
    return G2P()


def words_with_language(g2p, text):
    """[(word, "vi" | "en")] read off the markers `normalize` writes (a word outside <en>...</en> is Vietnamese)."""
    out, lang = [], "vi"
    for m in re.finditer(r"<(en|vi)>|</(?:en|vi)>|<spell>(.*?)</spell>|([^\s<>.,]+)", g2p.normalize(text)):
        if m.group(1):
            lang = m.group(1)
        elif m.group(0).startswith("</"):
            lang = "vi"
        elif m.group(2) is not None:
            out.append((m.group(2), lang))
        elif m.group(3):
            out.append((m.group(3), lang))
    return out
