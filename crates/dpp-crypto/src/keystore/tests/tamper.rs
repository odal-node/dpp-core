//! Every integrity-covered envelope field is protected by the store HMAC.

use serde_json::Value;

use super::super::store::KeyStore;
use super::common::temp_store_at;

fn collect_leaf_paths(value: &Value, path: &mut Vec<String>, paths: &mut Vec<Vec<String>>) {
    match value {
        Value::Object(object) => {
            for (key, value) in object {
                path.push(key.clone());
                collect_leaf_paths(value, path, paths);
                path.pop();
            }
        }
        Value::Array(values) => {
            for (index, value) in values.iter().enumerate() {
                path.push(index.to_string());
                collect_leaf_paths(value, path, paths);
                path.pop();
            }
        }
        _ => paths.push(path.clone()),
    }
}

fn leaf_mut<'a>(mut value: &'a mut Value, path: &[String]) -> &'a mut Value {
    for segment in path {
        value = match value {
            Value::Object(object) => object.get_mut(segment).expect("object path exists"),
            Value::Array(values) => values
                .get_mut(segment.parse::<usize>().expect("array index"))
                .expect("array path exists"),
            _ => panic!("leaf path remains inside its parent"),
        };
    }
    value
}

fn different_value(value: &Value) -> Value {
    match value {
        Value::Null => Value::Bool(true),
        Value::Bool(value) => Value::Bool(!*value),
        Value::Number(value) => {
            if let Some(value) = value.as_i64() {
                Value::Number((value + 1).into())
            } else if let Some(value) = value.as_u64() {
                Value::Number((value + 1).into())
            } else {
                Value::Number(
                    serde_json::Number::from_f64(value.as_f64().expect("finite JSON number") + 1.0)
                        .expect("finite replacement"),
                )
            }
        }
        Value::String(value) => Value::String(format!("{value}-tampered")),
        Value::Array(_) | Value::Object(_) => panic!("only leaves are changed"),
    }
}

fn assert_rejected(path: &std::path::Path, passphrase: &str, bytes: &[u8], change: &str) {
    std::fs::write(path, bytes).expect("write tampered envelope");
    assert!(
        KeyStore::open(path, passphrase).is_err(),
        "opening must reject tampered {change} without panicking"
    );
}

#[test]
fn every_integrity_covered_leaf_and_truncated_file_is_rejected() {
    let (store, path) = temp_store_at("tamper-matrix", "tamper-matrix-test");
    store.generate_key("issuer-one").expect("first key");
    store.generate_key("issuer-two").expect("second key");
    drop(store);

    let original = std::fs::read(&path).expect("read envelope");
    let envelope: Value = serde_json::from_slice(&original).expect("valid envelope JSON");
    let mut paths = Vec::new();
    collect_leaf_paths(&envelope, &mut Vec::new(), &mut paths);

    // `version` selects the record-binding migration path; the integrity tag
    // authenticates `kdf`, `salt`, and `keys`, not this format marker.
    for leaf_path in paths
        .into_iter()
        .filter(|path| path.first().is_none_or(|segment| segment != "version"))
    {
        let mut tampered = envelope.clone();
        let leaf = leaf_mut(&mut tampered, &leaf_path);
        *leaf = different_value(leaf);
        let bytes = serde_json::to_vec(&tampered).expect("serialize tampered envelope");
        assert_rejected(&path, "tamper-matrix-test", &bytes, &leaf_path.join("."));
        std::fs::write(&path, &original).expect("restore envelope bytes");
    }

    let mut downgraded = envelope;
    downgraded["kdf"] = Value::Null;
    let bytes = serde_json::to_vec(&downgraded).expect("serialize downgraded envelope");
    assert_rejected(&path, "tamper-matrix-test", &bytes, "kdf=null");

    for step in 1..=8 {
        let offset = original.len() * step / 9;
        assert_rejected(
            &path,
            "tamper-matrix-test",
            &original[..offset],
            &format!("truncation at {offset}"),
        );
    }

    let _ = std::fs::remove_file(&path);
}
