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

fn parse_ref_len_method(value: &str) -> Result<bleuscore::bleu::RefLenMethod, JsError> {
    match value {
        "shortest" | "hf" => Ok(bleuscore::bleu::RefLenMethod::Shortest),
        "closest" | "sacrebleu" => Ok(bleuscore::bleu::RefLenMethod::Closest),
        other => Err(JsError::new(&format!(
            "Unknown ref_len_method {other:?}. Valid values: \"shortest\", \"hf\", \"closest\", \"sacrebleu\"."
        ))),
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

#[wasm_bindgen(unchecked_return_type = "BleuScore")]
pub fn compute_score(
    references_js_array: VecVecString,
    predictions_js_array: VecString,
    max_order: usize,
    smooth: bool,
    ref_len_method: &str,
) -> Result<JsValue, JsError> {
    let references_vec = references_js_array.convert()?;
    let predictions_vec = predictions_js_array.convert()?;
    let method = parse_ref_len_method(ref_len_method)?;
    let score: BleuScore =
        bleuscore::compute_score(&references_vec, &predictions_vec, max_order, smooth, method)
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
            bleuscore::RefLenMethod::Shortest,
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
        let _: fn(VecVecString, VecString, usize, bool, &str) -> Result<JsValue, JsError> =
            compute_score;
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

    #[test]
    fn test_parse_ref_len_method() {
        assert!(matches!(
            parse_ref_len_method("shortest"),
            Ok(bleuscore::RefLenMethod::Shortest)
        ));
        assert!(matches!(
            parse_ref_len_method("hf"),
            Ok(bleuscore::RefLenMethod::Shortest)
        ));
        assert!(matches!(
            parse_ref_len_method("closest"),
            Ok(bleuscore::RefLenMethod::Closest)
        ));
        assert!(matches!(
            parse_ref_len_method("sacrebleu"),
            Ok(bleuscore::RefLenMethod::Closest)
        ));
        assert!(std::panic::catch_unwind(|| parse_ref_len_method("unknown")).is_err());
        assert!(std::panic::catch_unwind(|| parse_ref_len_method("")).is_err());
    }
}
