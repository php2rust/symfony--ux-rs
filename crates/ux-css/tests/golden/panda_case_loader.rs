//! Port of `Symfony\UX\Css\Tests\Golden\PandaCaseLoader`.
//!
//! Upstream: symfony/ux-css tests/Golden/PandaCaseLoader.php

use std::collections::HashMap;
use std::fs;
use std::sync::Mutex;

use php_value::{Key, PhpArray, Value};

use crate::golden::panda_case::PandaCase;
use crate::{fixtures, json_file};

/// `PandaCaseLoader`, on `tests/fixtures/panda`.
#[derive(Debug, Default)]
pub struct PandaCaseLoader {
    configs: Mutex<HashMap<String, PhpArray>>,
}

impl PandaCaseLoader {
    /// `cases()`.
    pub fn cases() -> Vec<PandaCase> {
        let mut files: Vec<String> = fs::read_dir(fixtures().join("panda/cases"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        files.sort();
        files
            .iter()
            .flat_map(|file| {
                let data = json_file(&format!("panda/cases/{file}"));
                let cases = data.get(&"cases".into()).and_then(Value::as_array);
                cases
                    .unwrap()
                    .values()
                    .map(|case| PandaCase::from_array(case.as_array().unwrap()))
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// `config()`.
    pub fn config(&self, name: &str) -> PhpArray {
        self.configs
            .lock()
            .unwrap()
            .entry(name.to_owned())
            .or_insert_with(|| json_file(&format!("panda/configs/{name}.json")))
            .clone()
    }

    /// `configFor()`.
    pub fn config_for(&self, case: &PandaCase) -> PhpArray {
        let config = self.config(&case.config);
        match &case.config_patch {
            Some(patch) => Self::apply_config_patch(config, patch),
            None => config,
        }
    }

    /// `applyConfigPatch()`: null removes a key, `['$value' => ...]` sets
    /// it, any other array patches it, `['$order' => [...]]` lists the keys
    /// in their order.
    pub fn apply_config_patch(mut config: PhpArray, patch: &PhpArray) -> PhpArray {
        let order_key = Key::from("$order");
        for (key, value) in patch {
            if *key == order_key {
                continue;
            }
            let Value::Array(value) = value else {
                config.remove(key);
                continue;
            };
            let patched = value.get(&"$value".into()).cloned().unwrap_or_else(|| {
                let base = config.get(key).and_then(Value::as_array).cloned();
                Value::Array(Self::apply_config_patch(base.unwrap_or_default(), value))
            });
            config.insert(key.clone(), patched);
        }
        let Some(Value::Array(order)) = patch.get(&order_key) else {
            return config;
        };
        let mut ordered = PhpArray::new();
        for key in order.values() {
            let key = match key {
                Value::Int(key) => Key::from(*key),
                key => Key::from(crate::text(key)),
            };
            ordered.insert(key, Value::Null);
        }
        for (key, value) in &config {
            ordered.insert(key.clone(), value.clone());
        }
        ordered
    }
}
