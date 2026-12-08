use bleuscore::bleu::{try_compute_score, RefLenMethod};
use bleuscore::tokenizer::{Tokenizer, Tokenizer13a, TokenizerRegex};

use pyo3::prelude::*;
use pyo3::types::PyDict;

#[pyfunction]
fn tokenizer_regex(line: &str) -> PyResult<Vec<String>> {
    Ok(TokenizerRegex::new().tokenize(line))
}

#[pyfunction]
fn tokenizer_13a(line: &str) -> PyResult<Vec<String>> {
    Ok(Tokenizer13a::new().tokenize(line))
}

#[pyfunction]
#[pyo3(signature = (references, predictions, max_order=4, smooth=false, ref_len_method="shortest"))]
fn compute(
    py: Python<'_>,
    references: Vec<Vec<String>>,
    predictions: Vec<String>,
    max_order: usize,
    smooth: bool,
    ref_len_method: &str,
) -> PyResult<Py<PyAny>> {
    let method: RefLenMethod = ref_len_method
        .parse()
        .map_err(|err: bleuscore::BleuError| {
            pyo3::exceptions::PyValueError::new_err(err.to_string())
        })?;
    let bleu = py
        .detach(|| try_compute_score(&references, &predictions, max_order, smooth, method))
        .map_err(|err| pyo3::exceptions::PyValueError::new_err(err.to_string()))?;
    let bleu_dict = PyDict::new(py);
    bleu_dict.set_item("bleu", bleu.bleu)?;
    bleu_dict.set_item("precisions", bleu.precisions)?;
    bleu_dict.set_item("brevity_penalty", bleu.brevity_penalty)?;
    bleu_dict.set_item("length_ratio", bleu.length_ratio)?;
    bleu_dict.set_item("translation_length", bleu.translation_length)?;
    bleu_dict.set_item("reference_length", bleu.reference_length)?;
    Ok(bleu_dict.into())
}

#[pymodule]
fn _bleuscore(_py: Python, m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(tokenizer_regex, m)?)?;
    m.add_function(wrap_pyfunction!(tokenizer_13a, m)?)?;
    m.add_function(wrap_pyfunction!(compute, m)?)?;
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    Ok(())
}
