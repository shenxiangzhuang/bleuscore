use bleuscore::RefLenMethod;
use serde::{Deserialize, Serialize};
use tsify::Tsify;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(typescript_type = "string[]")]
    #[derive(Debug)]
    pub type VecString;

    #[wasm_bindgen(typescript_type = "string[][]")]
    #[derive(Debug)]
    pub type VecVecString;
}

impl VecString {
    pub fn convert(self) -> Result<Vec<String>, JsError> {
        serde_wasm_bindgen::from_value(self.into())
            .map_err(|_| JsError::new("TypeError: expected array of string"))
    }
}

impl VecVecString {
    pub fn convert(self) -> Result<Vec<Vec<String>>, JsError> {
        serde_wasm_bindgen::from_value(self.into())
            .map_err(|_| JsError::new("TypeError: expected array of string arrays"))
    }
}

#[derive(Debug, Default, Tsify, Serialize, Deserialize)]
pub struct BleuScore {
    pub bleu: f64,
    pub precisions: Vec<f64>,
    pub brevity_penalty: f64,
    pub length_ratio: f64,
    pub translation_length: usize,
    pub reference_length: usize,
}

impl From<bleuscore::BleuScore> for BleuScore {
    fn from(res: bleuscore::BleuScore) -> Self {
        Self {
            bleu: res.bleu,
            precisions: res.precisions,
            brevity_penalty: res.brevity_penalty,
            length_ratio: res.length_ratio,
            translation_length: res.translation_length,
            reference_length: res.reference_length,
        }
    }
}

fn parse_max_order(max_order: f64) -> Result<usize, String> {
    let max_supported = bleuscore::bleu::MAX_ORDER;
    if !max_order.is_finite() || max_order.fract() != 0.0 {
        return Err(format!(
            "max_order must be a finite integer between 1 and {max_supported}, got {max_order}"
        ));
    }
    if max_order < 1.0 {
        return Err(bleuscore::BleuError::ZeroMaxOrder.to_string());
    }
    if max_order > max_supported as f64 {
        return Err(format!(
            "max_order ({max_order}) exceeds maximum supported order ({max_supported})"
        ));
    }
    Ok(max_order as usize)
}

#[wasm_bindgen(unchecked_return_type = "BleuScore")]
pub fn compute_score(
    references_js_array: VecVecString,
    predictions_js_array: VecString,
    max_order: f64,
    smooth: bool,
    ref_len_method: &str,
) -> Result<JsValue, JsError> {
    let references_vec = references_js_array.convert()?;
    let predictions_vec = predictions_js_array.convert()?;
    let max_order = parse_max_order(max_order).map_err(|msg| JsError::new(&msg))?;
    let method: RefLenMethod = ref_len_method
        .parse()
        .map_err(|err: bleuscore::BleuError| JsError::new(&err.to_string()))?;
    let score: BleuScore =
        bleuscore::try_compute_score(&references_vec, &predictions_vec, max_order, smooth, method)
            .map_err(|err| JsError::new(&err.to_string()))?
            .into();
    serde_wasm_bindgen::to_value(&score).map_err(|e| JsError::new(&e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compute_direct(
        references: &[Vec<String>],
        predictions: &[String],
        max_order: usize,
        smooth: bool,
    ) -> BleuScore {
        bleuscore::compute_score(
            references,
            predictions,
            max_order,
            smooth,
            RefLenMethod::Shortest,
        )
        .into()
    }

    #[test]
    fn test_compute_direct_basic_and_parameters() {
        let references = vec![vec!["hello world test".to_string()]];
        let predictions = vec!["hello world test".to_string()];

        let score_1 = compute_direct(&references, &predictions, 1, false);
        let score_4 = compute_direct(&references, &predictions, 4, false);
        let score_smooth = compute_direct(&references, &predictions, 4, true);

        assert_eq!(score_1.precisions.len(), 1);
        assert_eq!(score_4.precisions.len(), 4);
        assert!(score_smooth.bleu >= score_4.bleu);
    }

    #[test]
    fn test_binding_interface_signature() {
        let _: fn(VecVecString, VecString, f64, bool, &str) -> Result<JsValue, JsError> =
            compute_score;
    }

    #[test]
    fn test_parse_max_order_validation() {
        let max_supported = bleuscore::bleu::MAX_ORDER;
        assert_eq!(parse_max_order(1.0), Ok(1));
        assert_eq!(parse_max_order(4.0), Ok(4));
        assert_eq!(parse_max_order(max_supported as f64), Ok(max_supported));

        for invalid in [
            -1.0,
            -0.0,
            0.0,
            1.9,
            -1.5,
            4_294_967_295.0,
            4_294_967_297.0,
            (max_supported + 1) as f64,
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ] {
            assert!(
                parse_max_order(invalid).is_err(),
                "expected error for max_order={invalid}"
            );
        }
    }

    #[test]
    fn test_unicode_and_multi_ref() {
        let refs = vec![vec!["こんにちは世界".to_string()]];
        let preds = vec!["こんにちは世界".to_string()];
        let score = compute_direct(&refs, &preds, 4, false);
        assert!(score.bleu >= 0.0 && score.bleu <= 1.0);
        assert!(score.translation_length > 0 && score.reference_length > 0);

        let refs = vec![
            vec!["hello world".to_string(), "hi earth".to_string()],
            vec!["foo bar".to_string()],
        ];
        let preds = vec!["hello world".to_string(), "foo bar".to_string()];
        let score = compute_direct(&refs, &preds, 4, false);
        assert!(score.bleu >= 0.0 && score.bleu <= 1.0);
    }
}
