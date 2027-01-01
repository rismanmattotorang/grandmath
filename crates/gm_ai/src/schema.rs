//! JSON schemas in the subset that every provider accepts in strict mode.

use schemars::JsonSchema;
use serde_json::{Map, Value};

/// The schema of a type: every field required, nothing else allowed, no extra keywords.
/// Optional fields may be `null`.
pub(crate) fn of<T: JsonSchema>() -> Value {
    let mut schema = schemars::schema_for!(T).to_value();
    strict(&mut schema);
    schema
}

fn strict(schema: &mut Value) {
    match schema {
        Value::Object(fields) => strict_object(fields),
        Value::Array(parts) => parts.iter_mut().for_each(strict),
        _ => {}
    }
}

fn strict_object(fields: &mut Map<String, Value>) {
    for keyword in [
        "$schema", "title", "format", "minimum", "maximum", "default", "minItems", "maxItems",
    ] {
        // A property may have one of these names. Then its value is a schema.
        if !fields.get(keyword).is_some_and(Value::is_object) {
            fields.remove(keyword);
        }
    }
    if let Some(choices) = fields.remove("oneOf") {
        fields.insert("anyOf".into(), choices);
    }
    if let Some(Value::Object(properties)) = fields.get("properties") {
        let names = properties.keys().cloned().map(Value::String).collect();
        fields.insert("required".into(), Value::Array(names));
        fields.insert("additionalProperties".into(), Value::Bool(false));
    } else if fields.get("type").is_some_and(|kind| kind == "object") {
        // A tool without input.
        fields.insert("properties".into(), Value::Object(Map::new()));
        fields.insert("required".into(), Value::Array(Vec::new()));
        fields.insert("additionalProperties".into(), Value::Bool(false));
    }
    fields.values_mut().for_each(strict);
}
