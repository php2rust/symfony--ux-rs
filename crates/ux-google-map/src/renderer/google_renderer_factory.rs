//! Port of `Symfony\UX\Map\Bridge\Google\Renderer\GoogleRendererFactory`:
//! makes the Google Maps renderer for `google://` DSNs.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-google-map src/Renderer/GoogleRendererFactory.php

#![expect(
    clippy::disallowed_types,
    reason = "renderers and services are shared (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::{PhpArray, PhpString, Value, php_array};
use symfony_stimulus_bundle::helper::stimulus_helper::StimulusHelper;
use symfony_ux_map::error::INVALID_ARGUMENT_EXCEPTION;
use symfony_ux_map::exception::unsupported_scheme_exception;
use symfony_ux_map::icon::ux_icon_renderer::UxIconRenderer;
use symfony_ux_map::renderer::abstract_renderer_factory::AbstractRendererFactory;
use symfony_ux_map::renderer::dsn::Dsn;
use symfony_ux_map::renderer::renderer_factory_interface::RendererFactoryInterface;
use symfony_ux_map::renderer::renderer_interface::RendererInterface;
use symfony_ux_map::{Error, args};

use super::google_renderer::{GoogleRenderer, GoogleRendererOptions};
use super::spread;

/// `GoogleRendererFactory::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\Bridge\\Google\\Renderer\\GoogleRendererFactory";

/// `GoogleRenderer::__construct`, for the argument errors.
const RENDERER_CONSTRUCT: &str =
    "Symfony\\UX\\Map\\Bridge\\Google\\Renderer\\GoogleRenderer::__construct";

/// `getSupportedSchemes()`.
const SUPPORTED_SCHEMES: &[&str] = &["google"];

/// `final class GoogleRendererFactory extends AbstractRendererFactory`.
#[derive(Debug, Clone)]
pub struct GoogleRendererFactory {
    parent: AbstractRendererFactory,
    default_map_id: Option<PhpString>,
}

impl GoogleRendererFactory {
    /// `new GoogleRendererFactory($stimulus, $uxIconRenderer,
    /// $defaultMapId)`.
    #[must_use]
    pub const fn new(
        stimulus: StimulusHelper,
        ux_icon_renderer: Arc<UxIconRenderer>,
        default_map_id: Option<PhpString>,
    ) -> Self {
        Self {
            parent: AbstractRendererFactory::new(stimulus, ux_icon_renderer),
            default_map_id,
        }
    }
}

/// A `?string` argument of the renderer.
fn optional_string(position: usize, name: &str, value: &Value) -> Result<Option<PhpString>, Error> {
    let value = args::typed(RENDERER_CONSTRUCT, position, name, "?string", value)?;
    Ok(args::string(&value))
}

/// An `array` argument of the renderer.
fn array(position: usize, name: &str, value: &Value) -> Result<PhpArray, Error> {
    let value = args::typed(RENDERER_CONSTRUCT, position, name, "array", value)?;
    Ok(args::array_value(&value))
}

impl RendererFactoryInterface for GoogleRendererFactory {
    fn create(&self, dsn: &Dsn) -> Result<Arc<dyn RendererInterface>, Error> {
        if !self.supports(dsn) {
            return Err(unsupported_scheme_exception::new(dsn));
        }

        let api_key = args::nullable(dsn.get_user().cloned());
        if !api_key.is_truthy() {
            return Err(Error::new(
                INVALID_ARGUMENT_EXCEPTION,
                "The Google Maps renderer requires an API key as the user part of the DSN.",
            ));
        }

        let mut libraries = php_array!["maps", "marker"];
        match dsn.get_option("libraries", Value::Array(PhpArray::new())) {
            Value::Array(extra) => spread(&mut libraries, &extra),
            _ => {
                return Err(Error::new(
                    "Error",
                    "Only arrays and Traversables can be unpacked",
                ));
            }
        }

        let options = GoogleRendererOptions {
            key: args::string(&args::typed(
                RENDERER_CONSTRUCT,
                3,
                "key",
                "string",
                &api_key,
            )?)
            .unwrap_or_default(),
            v: optional_string(4, "v", &dsn.get_option("v", Value::from("weekly")))?,
            language: optional_string(5, "language", &dsn.get_option("language", Value::Null))?,
            region: optional_string(6, "region", &dsn.get_option("region", Value::Null))?,
            libraries,
            auth_referrer_policy: optional_string(
                8,
                "authReferrerPolicy",
                &dsn.get_option("authReferrerPolicy", Value::Null),
            )?,
            map_ids: array(
                9,
                "mapIds",
                &dsn.get_option("mapIds", Value::Array(PhpArray::new())),
            )?,
            channel: optional_string(10, "channel", &dsn.get_option("channel", Value::Null))?,
            solution_channel: optional_string(
                11,
                "solutionChannel",
                &dsn.get_option("solutionChannel", Value::Null),
            )?,
            default_map_id: self.default_map_id.clone(),
        };

        Ok(Arc::new(GoogleRenderer::new(
            self.parent.stimulus.clone(),
            Arc::clone(&self.parent.ux_icon_renderer),
            options,
        )))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractRendererFactory::supports(dsn, SUPPORTED_SCHEMES)
    }
}
