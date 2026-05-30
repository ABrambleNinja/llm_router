use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::value::Value;

/// A catch-all structure that can gobble up all extra keys and values from JSON
/// objects.
///
/// Note: this is assumed to not contain overrides of "model".
#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub struct UnstructuredData(pub HashMap<String, Value>);

impl UnstructuredData {
    /// Merges self and other, prioritizing values from other.
    pub fn merge(&mut self, other: UnstructuredData) {
        use std::collections::hash_map::Entry;

        for (new_key, new_value) in other.0 {
            match self.0.entry(new_key) {
                Entry::Occupied(mut occupied) => {
                    merge(occupied.get_mut(), new_value);
                }
                Entry::Vacant(vacant) => {
                    vacant.insert(new_value);
                }
            }
        }
    }
}

/// Merges left and right, prioritizing right.
fn merge(left: &mut Value, right: Value) {
    match (left, right) {
        (Value::Object(obj1), Value::Object(obj2)) => {
            for (k, v) in obj2 {
                if v.is_null() {
                    obj1.remove(&k);
                } else {
                    merge(obj1.entry(k).or_insert(Value::Null), v);
                }
            }
        }
        (left, right) => {
            *left = right;
        }
    }
}
