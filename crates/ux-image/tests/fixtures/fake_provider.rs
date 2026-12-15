//! `FakeProvider`: a provider that writes every option as a query
//! parameter.
//!
//! Upstream: symfony/ux-image tests/Fixtures/FakeProvider.php

use std::any::Any;

use php_value::Value;
use symfony_ux_image::provider::{PathEncoder, ProviderInterface};
use symfony_ux_image::{Error, ImageTransformation};

/// `final class FakeProvider`.
#[derive(Debug, Clone, Copy)]
pub struct FakeProvider {
    auto_format: bool,
}

impl Default for FakeProvider {
    fn default() -> Self {
        Self { auto_format: true }
    }
}

impl FakeProvider {
    /// `new FakeProvider(autoFormat: $autoFormat)`.
    pub const fn new(auto_format: bool) -> Self {
        Self { auto_format }
    }
}

impl ProviderInterface for FakeProvider {
    fn get_name(&self) -> String {
        "fake".to_owned()
    }

    fn generate_url(&self, transformation: &ImageTransformation) -> Result<String, Error> {
        let path = PathEncoder::encode(&transformation.path);
        let mut params = Vec::new();
        if let Some(width) = transformation.width {
            params.push(format!("w={width}"));
        }
        params.push(format!(
            "fm={}",
            transformation.format.as_deref().unwrap_or_default()
        ));
        if let Some(height) = transformation.height {
            params.push(format!("h={height}"));
        }
        if let Some(fit) = transformation.fit {
            params.push(format!("fit={}", fit.value()));
        }
        if let Some(quality) = transformation.quality {
            params.push(format!("q={quality}"));
        }
        for (key, value) in transformation.operations.iter() {
            let text = |v: &Value| {
                v.to_php_string()
                    .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
            };
            params.push(format!(
                "{}={}",
                text(&Value::from(key.clone())),
                text(value)
            ));
        }
        Ok(format!("/{path}?{}", params.join("&")))
    }

    fn get_supported_operations(&self) -> Vec<String> {
        vec!["sharpen".to_owned()]
    }

    fn get_supported_formats(&self) -> Vec<String> {
        ["avif", "webp", "jpeg"].map(str::to_owned).to_vec()
    }

    fn supports_auto_format(&self) -> bool {
        self.auto_format
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
