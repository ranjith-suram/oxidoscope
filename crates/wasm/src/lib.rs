//! Browser entry point for tier S analysis. Returns the graph as a JSON string so the UI
//! needs no extra glue beyond `wasm-bindgen`.

use oxidoscope_ir::ViewKind;
use wasm_bindgen::prelude::*;

/// `view` is the camelCase name of an `oxidoscope_ir::ViewKind`, e.g. `"flowchart"`.
#[wasm_bindgen(js_name = analyzeFile)]
pub fn analyze_file(text: &str, view: &str) -> Result<String, JsError> {
    let view: ViewKind = serde_json::from_value(serde_json::Value::String(view.to_owned()))
        .map_err(|_| JsError::new(&format!("unknown view: {view}")))?;
    let graph = oxidoscope_syntax::analyze_file(text, view);
    serde_json::to_string(&graph).map_err(|e| JsError::new(&e.to_string()))
}
