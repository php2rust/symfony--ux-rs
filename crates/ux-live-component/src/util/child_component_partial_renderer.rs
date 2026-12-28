//! Port of `Symfony\UX\LiveComponent\Util\ChildComponentPartialRenderer`.
//!
//! Internal: when a parent re-renders, a child whose props did not
//! change renders as an empty element; one whose props changed renders
//! as an element with its new fingerprint and the props it accepts from
//! the parent.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Util/ChildComponentPartialRenderer.php
#![expect(
    clippy::disallowed_types,
    reason = "the services are shared with the other services of their thread (Rc), as PHP shares objects"
)]

use std::fmt;
use std::rc::Rc;

use php_value::{Key, PhpArray, Value};
use symfony_ux_twig_component::component_attributes::ComponentAttributes;
use symfony_ux_twig_component::component_factory::ComponentFactory;
use twig::Error;
use twig::runtime::escaper::EscaperRuntime;

use crate::exception::bad_request;
use crate::live_component_hydrator::{CHECKSUM_SLOT_PROPS_FROM_PARENT, LiveComponentHydrator};
use crate::metadata::live_component_metadata_factory::{
    Error as MetadataError, LiveComponentMetadataFactory,
};
use crate::util::fingerprint_calculator::FingerprintCalculator;
use crate::util::live_controller_attributes_creator::LiveControllerAttributesCreator;
use crate::util::twig_attribute_helper_factory::TwigAttributeHelperFactory;

/// `class ChildComponentPartialRenderer`.
///
/// Upstream reads the component
/// factory, the metadata factory, the hydrator and the attributes creator
/// from its service locator; here they are the services of the thread
/// that renders.
pub struct ChildComponentPartialRenderer {
    fingerprint_calculator: FingerprintCalculator,
    attribute_helper_factory: TwigAttributeHelperFactory,
    escaper: EscaperRuntime,
    component_factory: Rc<ComponentFactory>,
    live_component_metadata_factory: Rc<LiveComponentMetadataFactory>,
    live_component_hydrator: Rc<LiveComponentHydrator>,
    attributes_creator: Rc<LiveControllerAttributesCreator>,
}

impl fmt::Debug for ChildComponentPartialRenderer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ChildComponentPartialRenderer")
            .finish_non_exhaustive()
    }
}

/// The metadata factory's error as a Twig error.
fn metadata_error(error: MetadataError) -> Error {
    match error {
        MetadataError::Twig(error) => error,
        MetadataError::Thrown(error) => error.into(),
    }
}

/// `VALID_TAG`: `/\A[a-zA-Z][a-zA-Z0-9-]*+\z/`.
fn is_valid_tag(tag: &str) -> bool {
    let mut bytes = tag.bytes();
    bytes.next().is_some_and(|b| b.is_ascii_alphabetic())
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

impl ChildComponentPartialRenderer {
    /// `new ChildComponentPartialRenderer($fingerprintCalculator,
    /// $attributeHelperFactory, $twig, $container)`: the escaper is the
    /// Twig environment's `EscaperRuntime`; the services of the container
    /// follow.
    #[must_use]
    pub const fn new(
        fingerprint_calculator: FingerprintCalculator,
        attribute_helper_factory: TwigAttributeHelperFactory,
        escaper: EscaperRuntime,
        component_factory: Rc<ComponentFactory>,
        live_component_metadata_factory: Rc<LiveComponentMetadataFactory>,
        live_component_hydrator: Rc<LiveComponentHydrator>,
        attributes_creator: Rc<LiveControllerAttributesCreator>,
    ) -> Self {
        Self {
            fingerprint_calculator,
            attribute_helper_factory,
            escaper,
            component_factory,
            live_component_metadata_factory,
            live_component_hydrator,
            attributes_creator,
        }
    }

    /// `getSubscribedServices()`.
    #[must_use]
    pub const fn get_subscribed_services() -> [&'static str; 4] {
        [
            "Symfony\\UX\\TwigComponent\\ComponentFactory",
            "Symfony\\UX\\LiveComponent\\Metadata\\LiveComponentMetadataFactory",
            "Symfony\\UX\\LiveComponent\\LiveComponentHydrator",
            "Symfony\\UX\\LiveComponent\\Util\\LiveControllerAttributesCreator",
        ]
    }

    /// `renderChildComponent($deterministicId, $currentPropsFingerprint,
    /// $childTag, $componentName, $inputProps)`.
    ///
    /// # Errors
    ///
    /// Upstream's `BadRequestHttpException` for an invalid child tag, and
    /// what mounting the component and the attributes creator throw.
    pub fn render_child_component(
        &self,
        deterministic_id: &str,
        current_props_fingerprint: &str,
        child_tag: &str,
        component_name: &str,
        input_props: PhpArray,
    ) -> Result<Vec<u8>, Error> {
        let live_metadata = self
            .live_component_metadata_factory
            .get_metadata(component_name.as_bytes())
            .map_err(metadata_error)?;
        let new_props_fingerprint = self
            .fingerprint_calculator
            .calculate_fingerprint(&input_props, &live_metadata)?;

        if current_props_fingerprint == new_props_fingerprint {
            // the props passed to create this child have *not* changed
            // return an empty element so the frontend knows to keep the current child

            let mut attributes_collection = self.attribute_helper_factory.create();
            attributes_collection.set_live_id(deterministic_id);

            return self.create_html(attributes_collection.to_array()?, child_tag);
        }

        /*
         * The props passed to create this child HAVE changed.
         * Send back a fake element with:
         *      * id
         *      * data-live-fingerprint-value (new fingerprint)
         *      * data-live-props-value (dehydrated props that "accept updates from parent")
         */
        let mounted = self
            .component_factory
            .create(component_name.as_bytes(), input_props)?;
        let mut attributes_collection = self.attributes_creator.attributes_for_rendering(
            &mounted,
            &self
                .component_factory
                .metadata_for(component_name.as_bytes())?,
            true,
            Some(deterministic_id),
        )?;
        // the frontend matches the placeholder with the current child by its id, also
        // when the child got an explicit "id", which attributes_for_rendering() leaves
        // to the rendered template
        attributes_collection.set_live_id(deterministic_id);

        let props = attributes_collection.get_props()?;

        // only send back the props that are allowed to be updated from the parent
        let readonly_dehydrated_props =
            live_metadata.get_only_props_that_accept_updates_from_parent(&props);
        let readonly_dehydrated_props = self.live_component_hydrator.add_checksum_to_data(
            readonly_dehydrated_props,
            component_name,
            CHECKSUM_SLOT_PROPS_FROM_PARENT,
            deterministic_id,
        )?;

        attributes_collection.set_props_updated_from_parent(readonly_dehydrated_props);
        let mut attributes = attributes_collection.to_array()?;
        // optional, but these just aren't needed by the frontend at this point
        attributes.remove(&Key::from("data-controller"));
        attributes.remove(&Key::from("data-live-url-value"));
        attributes.remove(&Key::from("data-live-props-value"));

        self.create_html(attributes, child_tag)
    }

    /// `createHtml($attributes, $childTag)`.
    fn create_html(&self, mut attributes: PhpArray, child_tag: &str) -> Result<Vec<u8>, Error> {
        if !is_valid_tag(child_tag) {
            return Err(bad_request("Invalid child tag.").into());
        }

        attributes.insert(Key::from("data-live-preserve"), Value::Bool(true));
        let attributes = ComponentAttributes::new(attributes, self.escaper.clone());

        let mut html = format!("<{child_tag}").into_bytes();
        html.extend_from_slice(attributes.to_html()?.as_bytes());
        html.extend_from_slice(format!("></{child_tag}>").as_bytes());
        Ok(html)
    }
}
