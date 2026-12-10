//! Port of `Symfony\UX\LiveComponent\Util\LiveControllerAttributesCreator`
//! (internal): the attributes that activate the live controller on a
//! component's root element.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Util/LiveControllerAttributesCreator.php
#![expect(
    clippy::disallowed_types,
    reason = "the services are shared with the other services of their thread (Rc) or of the container (Arc), as PHP shares objects"
)]

use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use php_value::ops::to_string;
use php_value::{Handle, Key, Object, PhpArray, PhpString, Thrown, Value};
use symfony_routing::url_generator::{ReferenceType, UrlGeneratorInterface};
use symfony_ux_twig_component::component_attributes::ComponentAttributes;
use symfony_ux_twig_component::component_metadata::ComponentMetadata;
use symfony_ux_twig_component::mounted_component::MountedComponent;
use twig::Error;

use crate::attribute::as_live_component::AsLiveComponent;
use crate::live_component_hydrator::LiveComponentHydrator;
use crate::live_responder::LiveResponder;
use crate::metadata::live_component_metadata_factory::{
    Error as MetadataError, LiveComponentMetadataFactory, live_component_class,
};
use crate::twig::deterministic_twig_id_calculator::DeterministicTwigIdCalculator;
use crate::twig::template_map::TemplateMap;
use crate::util::dehydrated_props::DehydratedProps;
use crate::util::fingerprint_calculator::FingerprintCalculator;
use crate::util::live_attributes_collection::LiveAttributesCollection;
use crate::util::twig_attribute_helper_factory::TwigAttributeHelperFactory;

/// `KEY_PROP_NAME`: the prop that can be passed into a component to keep
/// it unique in a loop (it makes the child's id).
pub const KEY_PROP_NAME: &str = "key";

/// `class LiveControllerAttributesCreator`.
pub struct LiveControllerAttributesCreator {
    metadata_factory: Rc<LiveComponentMetadataFactory>,
    hydrator: Rc<LiveComponentHydrator>,
    attribute_helper: TwigAttributeHelperFactory,
    id_calculator: Arc<DeterministicTwigIdCalculator>,
    fingerprint_calculator: FingerprintCalculator,
    url_generator: Box<dyn UrlGeneratorInterface>,
    live_responder: Handle<LiveResponder>,
    template_map: TemplateMap,
    default_fetch_credentials: String,
}

impl fmt::Debug for LiveControllerAttributesCreator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LiveControllerAttributesCreator")
            .finish_non_exhaustive()
    }
}

/// A PHP exception as a Twig error.
fn thrown(error: Thrown) -> Error {
    error.into()
}

/// The metadata factory's error as a Twig error.
fn metadata_error(error: MetadataError) -> Error {
    match error {
        MetadataError::Twig(error) => error,
        MetadataError::Thrown(error) => thrown(error),
    }
}

/// `UrlGeneratorInterface::*` from the component's `url_reference_type`.
const fn reference_type(value: &Value) -> ReferenceType {
    match value {
        Value::Int(0) => ReferenceType::AbsoluteUrl,
        Value::Int(2) => ReferenceType::RelativePath,
        Value::Int(3) => ReferenceType::NetworkPath,
        _ => ReferenceType::AbsolutePath,
    }
}

/// `(string) $value`.
fn text(value: &Value) -> Result<String, Error> {
    Ok(to_string(value)
        .map_err(thrown)?
        .to_string_lossy()
        .into_owned())
}

/// `$metadata?->get($key) ?? $default`.
fn get_or(metadata: &ComponentMetadata, key: &str, default: &str) -> Result<String, Error> {
    match metadata.get(key, Value::Null) {
        Value::Null => Ok(default.to_owned()),
        value => text(&value),
    }
}

impl LiveControllerAttributesCreator {
    /// `new LiveControllerAttributesCreator($metadataFactory, $hydrator,
    /// $attributeHelper, $idCalculator, $fingerprintCalculator,
    /// $urlGenerator, $liveResponder, $templateMap,
    /// $defaultFetchCredentials)`; PHP's default credentials are
    /// `same-origin`.
    #[must_use]
    #[expect(clippy::too_many_arguments, reason = "upstream's constructor")]
    pub fn new(
        metadata_factory: Rc<LiveComponentMetadataFactory>,
        hydrator: Rc<LiveComponentHydrator>,
        attribute_helper: TwigAttributeHelperFactory,
        id_calculator: Arc<DeterministicTwigIdCalculator>,
        fingerprint_calculator: FingerprintCalculator,
        url_generator: Box<dyn UrlGeneratorInterface>,
        live_responder: Handle<LiveResponder>,
        template_map: TemplateMap,
        default_fetch_credentials: &str,
    ) -> Self {
        Self {
            metadata_factory,
            hydrator,
            attribute_helper,
            id_calculator,
            fingerprint_calculator,
            url_generator,
            live_responder,
            template_map,
            default_fetch_credentials: default_fetch_credentials.to_owned(),
        }
    }

    /// `attributesForRendering($mounted, $metadata, $isChildComponent,
    /// $deterministicId)`: the extra attributes that activate the live
    /// controller on the component's root element.
    ///
    /// # Errors
    ///
    /// What generating the URL, the id calculator, the metadata factory,
    /// the template map or dehydrating throws.
    #[expect(clippy::too_many_lines, reason = "one method, as upstream's")]
    pub fn attributes_for_rendering(
        &self,
        mounted: &MountedComponent,
        metadata: &ComponentMetadata,
        is_child_component: bool,
        deterministic_id: Option<&str>,
    ) -> Result<LiveAttributesCollection, Error> {
        let name = String::from_utf8_lossy(mounted.name()).into_owned();
        let component = mounted.component();
        let mut attributes_collection = self.attribute_helper.create();
        attributes_collection.set_live_controller(&name);

        let mut parameters = PhpArray::new();
        parameters.insert(
            Key::from("_live_component"),
            Value::String(PhpString::from(mounted.name())),
        );
        let route = text(&metadata.get("route", Value::Null))?;
        let url = self
            .url_generator
            .generate(
                route.as_bytes(),
                parameters,
                reference_type(&metadata.get("url_reference_type", Value::Null)),
            )
            .map_err(|e| Error::exception(e.class().name(), e.message().as_bytes().to_vec()))?;
        attributes_collection.set_url(&url.to_string_lossy());

        let live_listeners = live_component_class(component.class())
            .map_or_else(Vec::new, |class| AsLiveComponent::live_listeners(&class));
        if !live_listeners.is_empty() {
            let mut listeners = PhpArray::new();
            for listener in live_listeners {
                let _ = listeners.push(Value::Array(listener));
            }
            attributes_collection.set_listeners(listeners);
        }

        let (events_to_emit, browser_events_to_dispatch) =
            self.live_responder.with_mut(|responder| {
                let events = responder.get_events_to_emit();
                let browser_events = responder.get_browser_events_to_dispatch();
                responder.reset();
                (events, browser_events)
            });
        if !events_to_emit.is_empty() {
            attributes_collection.set_events_to_emit(events_to_emit);
        }
        if !browser_events_to_dispatch.is_empty() {
            attributes_collection.set_browser_events_to_dispatch(browser_events_to_dispatch);
        }

        // a copy of the mounted attributes (defaults() returns a new object)
        let mut mounted_attributes = mounted
            .attributes()
            .defaults(&Value::Array(PhpArray::new()))?;

        if mounted.has_extra_metadata(b"hostTemplate")?
            && mounted.has_extra_metadata(b"embeddedTemplateIndex")?
        {
            let host_template = text(&mounted.extra_metadata(b"hostTemplate")?)?;
            let mut defaults = PhpArray::new();
            defaults.insert(
                Key::from("data-host-template"),
                Value::from(
                    self.template_map
                        .obscured_name(&host_template)
                        .map_err(thrown)?
                        .as_str(),
                ),
            );
            defaults.insert(
                Key::from("data-embedded-template-index"),
                mounted.extra_metadata(b"embeddedTemplateIndex")?,
            );
            mounted_attributes = mounted_attributes.defaults(&Value::Array(defaults))?;
        }

        if mounted_attributes
            .all()
            .get(&Key::from("id"))
            .is_none_or(Value::is_null)
        {
            let id = match deterministic_id {
                Some(id) if !id.is_empty() && id != "0" => id.to_owned(),
                _ => {
                    let key = match mounted.input_props()?.get(&Key::from(KEY_PROP_NAME)) {
                        None | Some(Value::Null) => None,
                        Some(key) => Some(text(key)?),
                    };
                    self.id_calculator
                        .calculate_deterministic_id(true, key.as_deref())
                        .map_err(thrown)?
                }
            };
            attributes_collection.set_live_id(&id);
            // we need to add this to the mounted attributes so that it is
            // will be included in the "attributes" part of the props data.
            let mut defaults = PhpArray::new();
            defaults.insert(Key::from("id"), Value::from(id.as_str()));
            mounted_attributes = mounted_attributes.defaults(&Value::Array(defaults))?;
        }

        let live_metadata = self
            .metadata_factory
            .get_metadata(mounted.name())
            .map_err(metadata_error)?;
        let request_method = get_or(live_metadata.get_component_metadata(), "method", "post")?;
        // set attribute if needed
        if request_method != "post" {
            attributes_collection.set_request_method(&request_method);
        }

        // Use component-specific fetchCredentials if set, otherwise use global default
        let fetch_credentials = get_or(
            live_metadata.get_component_metadata(),
            "fetch_credentials",
            &self.default_fetch_credentials,
        )?;
        // set attribute if needed
        if fetch_credentials != "same-origin" {
            attributes_collection.set_fetch_credentials(&fetch_credentials);
        }

        if live_metadata
            .has_query_string_bindings(component)
            .map_err(thrown)?
        {
            let mut mappings = PhpArray::new();
            for live_prop_metadata in live_metadata
                .get_all_live_props_metadata(Some(component))
                .map_err(thrown)?
            {
                if let Some(url_mapping) = live_prop_metadata.url_mapping() {
                    let frontend_name = live_prop_metadata
                        .calculate_field_name(&**component, live_prop_metadata.get_name())
                        .map_err(thrown)?;
                    let mut mapping = PhpArray::new();
                    mapping.insert(
                        Key::from("name"),
                        Value::from(url_mapping.as_.as_deref().unwrap_or(&frontend_name)),
                    );
                    mappings.insert(Key::from(frontend_name.as_str()), Value::Array(mapping));
                }
            }
            attributes_collection.set_query_url_mapping(mappings);
        }

        if is_child_component {
            let fingerprint = self
                .fingerprint_calculator
                .calculate_fingerprint(mounted.input_props()?, &live_metadata);
            if !fingerprint.is_empty() && fingerprint != "0" {
                attributes_collection.set_fingerprint(&fingerprint);
            }
        }

        let dehydrated_props =
            self.dehydrate_component(mounted.name(), component, &mounted_attributes)?;
        attributes_collection.set_props(dehydrated_props.get_props().clone());

        Ok(attributes_collection)
    }

    fn dehydrate_component(
        &self,
        name: &[u8],
        component: &Object,
        attributes: &ComponentAttributes,
    ) -> Result<DehydratedProps, Error> {
        let live_metadata = self
            .metadata_factory
            .get_metadata(name)
            .map_err(metadata_error)?;

        self.hydrator
            .dehydrate(component, attributes, &live_metadata)
            .map_err(thrown)
    }
}
