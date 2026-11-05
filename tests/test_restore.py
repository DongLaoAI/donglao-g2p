import pytest

from donglaog2p import G2P
from donglaog2p import restore

needs_model = pytest.mark.skipif(not restore.DEFAULT_MODEL.exists(), reason="the package does not ship a restoration model")


def test_train_save_load_and_restore_a_tiny_model(tmp_path):
    lines = ["tôi muốn mua vé", "tôi muốn đi", "mua vé máy bay", "vé máy bay đi hà nội"] * 3
    unigrams, bigrams = restore.train(lines)
    path = tmp_path / "m.tsv.gz"
    restore.save(path, unigrams, bigrams)
    model = restore.AccentRestorer(path)
    assert model.restore(["toi", "muon", "mua", "ve"]) == ["tôi", "muốn", "mua", "vé"]
    assert model.restore(["ve", "may", "bay"]) == ["vé", "máy", "bay"]
    assert model.restore([]) == []


def test_marked_syllables_are_kept_and_unknown_ones_are_cleaned_only(tmp_path):
    unigrams, bigrams = restore.train(["tôi muốn đi"] * 3)
    restore.save(tmp_path / "m.tsv.gz", unigrams, bigrams)
    model = restore.AccentRestorer(tmp_path / "m.tsv.gz")
    assert model.restore(["tôi", "muon", "zzz", "Đi"]) == ["tôi", "muốn", "zzz", "đi"]


def test_case_is_kept_when_restoring_text(tmp_path):
    unigrams, bigrams = restore.train(["hà nội đẹp lắm"] * 3)
    restore.save(tmp_path / "m.tsv.gz", unigrams, bigrams)
    model = restore.AccentRestorer(tmp_path / "m.tsv.gz")
    assert model.restore_text("Ha Noi dep lam, HA NOI dep!") == "Hà Nội đẹp lắm, HÀ NỘI đẹp!"
    assert restore.match_case("Ha", "hà") == "Hà" and restore.match_case("HA", "hà") == "HÀ" and restore.match_case("ha", "hà") == "hà"


@needs_model
def test_the_shipped_model_restores_everyday_sentences():
    model = restore.AccentRestorer()
    assert model.restore_text("toi muon mua ve may bay di Ha Noi") == "tôi muốn mua vé máy bay đi Hà Nội"
    assert model.restore_text("Xin chao ban, toi can ho tro the tin dung") == "Xin chào bạn, tôi cần hỗ trợ thẻ tín dụng"


@needs_model
def test_pipeline_option_is_off_by_default_and_changes_the_version():
    off, on = G2P(en_model=None), G2P(en_model=None, restore_accents=True)
    assert off.normalize("toi muon mua ve") == "toi muon mua ve"
    assert on.normalize("toi muon mua ve") == "tôi muốn mua vé"
    assert on.version != off.version


@needs_model
def test_the_pipeline_restores_only_vietnamese_words_and_stops_at_numbers_and_english():
    g = G2P(en_model=None, restore_accents=True)
    assert g.normalize("toi co 3 con meo") == "tôi có ba con mèo"
    assert g.normalize("toi muon <en>go to the market</en>") == "tôi muốn <en>go to the market</en>"
    assert g.normalize("Giá vé máy bay đi Đà Nẵng") == "Giá vé máy bay đi Đà Nẵng"  # nothing to restore: the spelling is kept


@needs_model
def test_restored_text_is_read_with_its_tones():
    g = G2P(en_model=None, restore_accents=True)
    assert g.phones("toi co ba con meo") == g.phones("tôi có ba con mèo")
    assert g.phones("toi co ba con meo") != G2P(en_model=None).phones("toi co ba con meo")


def test_a_missing_model_is_a_clear_error(tmp_path):
    with pytest.raises(FileNotFoundError, match="does not ship"):
        G2P(en_model=None, restore_accents=tmp_path / "none.tsv.gz")
