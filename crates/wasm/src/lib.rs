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

/// Flowchart of one function (`name`, `Type::method`, …); `undefined` charts the first one.
#[wasm_bindgen]
pub fn flowchart(text: &str, function: Option<String>) -> Result<String, JsError> {
    let graph = oxidoscope_syntax::flowchart(text, function.as_deref());
    serde_json::to_string(&graph).map_err(|e| JsError::new(&e.to_string()))
}

/// Flowcharts of every function, as a JSON array in source order (parses the file once).
#[wasm_bindgen(js_name = flowchartAll)]
pub fn flowchart_all(text: &str) -> Result<String, JsError> {
    let graphs: Vec<_> =
        oxidoscope_syntax::flowchart_all(text, &oxidoscope_syntax::FlowchartOptions::default())
            .into_iter()
            .map(|(_, graph)| graph)
            .collect();
    serde_json::to_string(&graphs).map_err(|e| JsError::new(&e.to_string()))
}

/// Names accepted by [`flowchart`], as a JSON array of strings.
#[wasm_bindgen(js_name = listFunctions)]
pub fn list_functions(text: &str) -> Result<String, JsError> {
    let names: Vec<_> = oxidoscope_syntax::list_functions(text)
        .into_iter()
        .map(|f| f.name)
        .collect();
    serde_json::to_string(&names).map_err(|e| JsError::new(&e.to_string()))
}
