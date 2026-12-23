use pyo3::prelude::*;

/// GST in paise, rounded half up.
#[pyfunction]
fn gst_paise(amount_paise: u64, rate_percent: u64) -> PyResult<u64> {
    use pyo3::exceptions::{PyOverflowError, PyValueError};
    if rate_percent > 100 {
        return Err(PyValueError::new_err("rate_percent must be at most 100"));
    }
    amount_paise
        .checked_mul(rate_percent)
        .and_then(|x| x.checked_add(50))
        .map(|x| x / 100)
        .ok_or_else(|| PyOverflowError::new_err("amount too large"))
}

/// Sum of a list of amounts, computed in Rust.
#[pyfunction]
fn total_paise(amounts: Vec<u64>) -> u64 {
    amounts.iter().sum()
}

#[pymodule]
fn acme_tax(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(gst_paise, m)?)?;
    m.add_function(wrap_pyfunction!(total_paise, m)?)?;
    Ok(())
}
