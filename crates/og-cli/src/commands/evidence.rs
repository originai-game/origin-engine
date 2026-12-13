//! Content references for author measurements. Coverage means the requested
//! measurements ran, not that the game or asset met a quality threshold.
use og_cook::cook::materials::hash;
use serde::Serialize;
use serde_json::{Value, json};

pub(super) fn receipt(
    source: &str,
    locator: &str,
    inputs: impl Serialize,
    data: impl Serialize,
    coverage: &str,
) -> Value {
    json!({
        "source": source, "locator": locator, "producer": og_core::build_identity::host_build(),
        "inputsSha256":hash(&serde_json::to_vec(&inputs).unwrap()),
        "dataSha256":hash(&serde_json::to_vec(&data).unwrap()), "coverage":coverage
    })
}
