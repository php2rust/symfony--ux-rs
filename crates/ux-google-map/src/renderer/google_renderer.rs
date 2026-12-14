//! Port of `Symfony\UX\Map\Bridge\Google\Renderer\GoogleRenderer`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-google-map src/Renderer/GoogleRenderer.php

#![expect(
    clippy::disallowed_types,
    reason = "options and services are shared (Arc), as PHP shares objects"
)]

use std::any::Any;
use std::sync::Arc;

use php_value::{PhpArray, PhpString, Value, php_array, url};
use symfony_stimulus_bundle::helper::stimulus_helper::StimulusHelper;
use symfony_ux_map::icon::ux_icon_renderer::UxIconRenderer;
use symfony_ux_map::map::Map;
use symfony_ux_map::map_options_interface::MapOptionsInterface;
use symfony_ux_map::map_options_normalizer::GOOGLE_OPTIONS;
use symfony_ux_map::renderer::abstract_renderer::{AbstractRenderer, MapRenderer};
use symfony_ux_map::renderer::renderer_interface::RendererInterface;
use symfony_ux_map::{Error, args};

use super::{array_filter, push, spread};
use crate::google_options::GoogleOptions;

/// The arguments of `new GoogleRenderer()` after the two services; they
/// follow the `APIOptions` of `@googlemaps/js-api-loader`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GoogleRendererOptions {
    /// `$key` (a `#[\SensitiveParameter]`).
    pub key: PhpString,
    /// `$v`.
    pub v: Option<PhpString>,
    /// `$language`.
    pub language: Option<PhpString>,
    /// `$region`.
    pub region: Option<PhpString>,
    /// `$libraries`.
    pub libraries: PhpArray,
    /// `$authReferrerPolicy`.
    pub auth_referrer_policy: Option<PhpString>,
    /// `$mapIds`.
    pub map_ids: PhpArray,
    /// `$channel`.
    pub channel: Option<PhpString>,
    /// `$solutionChannel`.
    pub solution_channel: Option<PhpString>,
    /// `$defaultMapId`.
    pub default_map_id: Option<PhpString>,
}

impl GoogleRendererOptions {
    /// The options with only the API key set.
    #[must_use]
    pub fn new(key: impl Into<PhpString>) -> Self {
        Self {
            key: key.into(),
            ..Self::default()
        }
    }
}

/// `final class GoogleRenderer extends AbstractRenderer`.
#[derive(Debug, Clone)]
pub struct GoogleRenderer {
    parent: AbstractRenderer,
    options: GoogleRendererOptions,
}

impl GoogleRenderer {
    /// `new GoogleRenderer($stimulusHelper, $uxIconRenderer, ...)`.
    #[must_use]
    pub const fn new(
        stimulus: StimulusHelper,
        ux_icon_renderer: Arc<UxIconRenderer>,
        options: GoogleRendererOptions,
    ) -> Self {
        Self {
            parent: AbstractRenderer::new(stimulus, ux_icon_renderer),
            options,
        }
    }

    /// The `array_filter()`ed API options, with `mapIds` given.
    fn api_options(&self, map_ids: PhpArray) -> PhpArray {
        let o = &self.options;
        array_filter(&php_array![
            "v" => args::nullable(o.v.clone()),
            "language" => args::nullable(o.language.clone()),
            "region" => args::nullable(o.region.clone()),
            "libraries" => Value::Array(o.libraries.clone()),
            "authReferrerPolicy" => args::nullable(o.auth_referrer_policy.clone()),
            "mapIds" => Value::Array(map_ids),
            "channel" => args::nullable(o.channel.clone()),
            "solutionChannel" => args::nullable(o.solution_channel.clone()),
        ])
    }
}

impl MapRenderer for GoogleRenderer {
    fn get_name(&self) -> &'static str {
        "google"
    }

    fn get_provider_options(&self) -> PhpArray {
        let o = &self.options;
        let default_map_id = args::nullable(o.default_map_id.clone());
        let map_ids = if default_map_id.is_truthy()
            && !o.map_ids.values().any(|id| id.identical(&default_map_id))
        {
            let mut map_ids = PhpArray::new();
            spread(&mut map_ids, &o.map_ids);
            push(&mut map_ids, default_map_id);
            map_ids
        } else {
            o.map_ids.clone()
        };
        let mut options = self.api_options(map_ids);
        options.union(&php_array!["key" => o.key.clone()]);
        options
    }

    fn get_default_map_options(&self) -> Arc<dyn MapOptionsInterface> {
        let mut options = GoogleOptions::default();
        options.map_id(self.options.default_map_id.clone());
        Arc::new(options)
    }

    fn tap_options(
        &self,
        options: Arc<dyn MapOptionsInterface>,
    ) -> Result<Arc<dyn MapOptionsInterface>, Error> {
        let class = options.class().to_owned();
        let any: Arc<dyn Any + Send + Sync> = options;
        let Ok(google) = any.downcast::<GoogleOptions>() else {
            return Err(Error::new(
                "InvalidArgumentException",
                format!(
                    "The options must be an instance of \"{GOOGLE_OPTIONS}\", got \"{class}\" instead."
                ),
            ));
        };

        if google.has_map_id() {
            return Ok(google);
        }
        // PHP sets the map id on the object the caller passed; here the
        // map gets a copy with the id set.
        let mut tapped = (*google).clone();
        tapped.map_id(self.options.default_map_id.clone());
        Ok(Arc::new(tapped))
    }
}

impl RendererInterface for GoogleRenderer {
    fn render_map(&self, map: &mut Map, attributes: &PhpArray) -> Result<String, Error> {
        self.parent.render_map(self, map, attributes)
    }

    fn to_php_string(&self) -> String {
        let query = url::http_build_query(&self.api_options(self.options.map_ids.clone()), b"&")
            .unwrap_or_default();
        format!(
            "google://{}@default/?{}",
            "*".repeat(self.options.key.as_bytes().len()),
            String::from_utf8_lossy(&query)
        )
    }
}
