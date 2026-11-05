import pytest

from donglaog2p import G2P


@pytest.fixture(scope="session")
def g2p():
    # en_model=None: no learned model, so results do not depend on whether a checkpoint has been trained
    return G2P(en_model=None)
