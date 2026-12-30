//! The Python extension module `donglaog2p._native`: a thin shell around `crate::core`.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

/// The whole pipeline in Rust, for Python's `G2P`.
#[pyclass(name = "Core")]
pub struct Core {
    inner: crate::core::normalizer::Normalizer,
    compact: bool,
}

#[pymethods]
impl Core {
    #[new]
    #[pyo3(signature = (language, lexicon, compact=false))]
    fn new(
        language: Option<String>,
        lexicon: Vec<(String, String)>,
        compact: bool,
    ) -> PyResult<Self> {
        let lexicon =
            crate::core::phonemes::validate_lexicon(&lexicon).map_err(PyValueError::new_err)?;
        crate::core::normalizer::Normalizer::new(language.as_deref(), lexicon)
            .map(|inner| Self { inner, compact })
            .map_err(PyValueError::new_err)
    }

    fn normalize(&self, py: Python<'_>, text: &str) -> PyResult<String> {
        py.detach(|| self.inner.normalize(text))
            .map_err(PyValueError::new_err)
    }

    #[pyo3(signature = (text, normalized=false))]
    fn phones(&self, py: Python<'_>, text: &str, normalized: bool) -> PyResult<String> {
        py.detach(|| {
            let phones: String = self.inner.phones(text, normalized)?;
            Ok::<_, String>(if self.compact {
                crate::core::phonemes::compact(&phones)
            } else {
                phones
            })
        })
        .map_err(PyValueError::new_err)
    }
}

/// The symbols of the output notation.
#[pyfunction]
fn vocab() -> Vec<&'static str> {
    crate::core::phonemes::vocab()
}

/// Cut a result into symbols (longest match); ValueError on a character outside the notation.
#[pyfunction]
fn tokenize(text: &str) -> PyResult<Vec<String>> {
    crate::core::phonemes::tokenize(text).map_err(pyo3::exceptions::PyValueError::new_err)
}

/// The characters of `text` that are not part of the notation.
#[pyfunction]
fn check(text: &str) -> Vec<String> {
    crate::core::phonemes::check(text)
}

/// A compact result back in IPA.
#[pyfunction]
fn expand(text: &str) -> String {
    crate::core::phonemes::expand(text)
}

/// Every char a compact result can hold.
#[pyfunction]
fn nonverbal() -> Vec<(String, &'static str)> {
    crate::core::phonemes::NONVERBAL
        .iter()
        .map(|t| (format!("[{}]", t.0), t.2))
        .collect()
}

#[pyfunction]
fn compact_vocab() -> Vec<String> {
    crate::core::phonemes::compact_vocab()
}

#[pymodule]
#[pyo3(name = "_native")]
fn native_module(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Core>()?;
    m.add_function(wrap_pyfunction!(vocab, m)?)?;
    m.add_function(wrap_pyfunction!(tokenize, m)?)?;
    m.add_function(wrap_pyfunction!(check, m)?)?;
    m.add_function(wrap_pyfunction!(expand, m)?)?;
    m.add_function(wrap_pyfunction!(compact_vocab, m)?)?;
    m.add_function(wrap_pyfunction!(nonverbal, m)?)?;
    Ok(())
}
