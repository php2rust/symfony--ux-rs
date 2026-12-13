//! Port of `Symfony\UX\LiveComponent\Metadata\LiveComponentMetadata`: a
//! component's metadata and its live props.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Metadata/LiveComponentMetadata.php

use php_value::{Key, Object, PhpArray, Thrown};
use symfony_ux_twig_component::component_metadata::ComponentMetadata;

use super::live_prop_metadata::LivePropMetadata;
use super::url_mapping::UrlMapping;

/// `class LiveComponentMetadata`.
#[derive(Debug, Clone, PartialEq)]
pub struct LiveComponentMetadata {
    component_metadata: ComponentMetadata,
    live_props_metadata: Vec<LivePropMetadata>,
}

impl LiveComponentMetadata {
    /// `new LiveComponentMetadata($componentMetadata, $livePropsMetadata)`:
    /// the props without a modifier first (`uasort()` is stable).
    #[must_use]
    pub fn new(
        component_metadata: ComponentMetadata,
        mut live_props_metadata: Vec<LivePropMetadata>,
    ) -> Self {
        live_props_metadata.sort_by_key(LivePropMetadata::has_modifier);
        Self {
            component_metadata,
            live_props_metadata,
        }
    }

    /// `getComponentMetadata()`.
    #[must_use]
    pub const fn get_component_metadata(&self) -> &ComponentMetadata {
        &self.component_metadata
    }

    /// `getAllLivePropsMetadata($component)`: each prop with the
    /// component's modifier applied.
    ///
    /// # Errors
    ///
    /// What `LivePropMetadata::withModifier()` throws.
    pub fn get_all_live_props_metadata(
        &self,
        component: Option<&Object>,
    ) -> Result<Vec<LivePropMetadata>, Thrown> {
        self.live_props_metadata(component).collect()
    }

    /// `getAllLivePropsMetadata($component)` as PHP's generator gives it:
    /// a modifier runs when its prop is reached, so it sees what the
    /// loop did to the component with the props before it (the props
    /// without a modifier come first).
    pub fn live_props_metadata<'a>(
        &'a self,
        component: Option<&'a Object>,
    ) -> impl Iterator<Item = Result<LivePropMetadata, Thrown>> + 'a {
        self.live_props_metadata
            .iter()
            .map(move |metadata| metadata.with_modifier(component))
    }

    /// `getOnlyPropsThatAcceptUpdatesFromParent($inputProps)`: the input
    /// props whose live prop accepts updates from the parent, in the
    /// input's order.
    #[must_use]
    pub fn get_only_props_that_accept_updates_from_parent(
        &self,
        input_props: &PhpArray,
    ) -> PhpArray {
        let names: Vec<Key> = self
            .live_props_metadata
            .iter()
            .filter(|metadata| metadata.accept_updates_from_parent())
            .map(|metadata| Key::from(metadata.get_name()))
            .collect();
        let mut props = PhpArray::new();
        for (key, value) in input_props.iter() {
            if names.contains(key) {
                props.insert(key.clone(), value.clone());
            }
        }
        props
    }

    /// `getAllUrlMappings($component)`: the URL mapping of each prop that
    /// has one, by field name (a later prop replaces an earlier one of
    /// the same field name, in its place).
    ///
    /// # Errors
    ///
    /// What a modifier or `calculateFieldName()` throws.
    pub fn get_all_url_mappings(
        &self,
        component: &Object,
    ) -> Result<Vec<(String, UrlMapping)>, Thrown> {
        let mut url_mappings: Vec<(String, UrlMapping)> = Vec::new();
        for metadata in self.get_all_live_props_metadata(Some(component))? {
            let Some(url_mapping) = metadata.url_mapping() else {
                continue;
            };
            let field = metadata.calculate_field_name(&**component, metadata.get_name())?;
            match url_mappings.iter_mut().find(|(name, _)| *name == field) {
                Some((_, mapping)) => mapping.clone_from(url_mapping),
                None => url_mappings.push((field, url_mapping.clone())),
            }
        }
        Ok(url_mappings)
    }

    /// `hasQueryStringBindings($component)`.
    ///
    /// # Errors
    ///
    /// What a modifier throws.
    pub fn has_query_string_bindings(&self, component: &Object) -> Result<bool, Thrown> {
        Ok(self
            .get_all_live_props_metadata(Some(component))?
            .iter()
            .any(|metadata| metadata.url_mapping().is_some()))
    }
}
