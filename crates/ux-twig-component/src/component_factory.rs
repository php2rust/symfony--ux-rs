//! Port of `Symfony\UX\TwigComponent\ComponentFactory`: finds a
//! component's metadata, creates the component and "mounts" it with the
//! data passed to it.
//!
//! PHP takes the Twig `Environment` only for its `EscaperRuntime`; this
//! port takes the `EscaperRuntime`. The event dispatcher can always say
//! whether an event has listeners (PHP's
//! `IntrospectableEventDispatcherInterface`).
//!
//! Upstream: symfony/ux-twig-component src/ComponentFactory.php

#![expect(
    clippy::disallowed_types,
    reason = "the factories of one service, on several threads, share their settings (Arc)"
)]

use std::collections::HashMap;
use std::error::Error as StdError;
use std::fmt::{Debug, Formatter, Result as FmtResult};
use std::sync::{Arc, Mutex, MutexGuard};

use php_value::reflection::{ParameterKind, engine};
use php_value::value::new_object;
use php_value::{Key, Object, PhpArray, PhpString, Thrown, Value};
use psr_container::ContainerInterface;
use symfony_event_dispatcher::EventDispatcherInterface;
use symfony_property_access::{PathArg, PropertyAccessorInterface};
use twig::Error;
use twig::runtime::escaper::EscaperRuntime;
use twig::runtime::to_php_string;

use crate::anonymous_component::AnonymousComponent;
use crate::component_attributes::ComponentAttributes;
use crate::component_metadata::ComponentMetadata;
use crate::component_template_finder_interface::ComponentTemplateFinderInterface;
use crate::event::post_mount_event::PostMountEvent;
use crate::event::pre_mount_event::PreMountEvent;
use crate::mounted_component::{
    ComponentAttributesHandle, MountedComponent, MountedComponentHandle,
};

/// A template finder that factories on other threads can share.
pub type SharedComponentTemplateFinder = Arc<dyn ComponentTemplateFinderInterface + Send + Sync>;

/// `$config` and `$componentTemplateFinder`: the configuration that
/// `metadataFor()` completes for anonymous components, and the finder of
/// their templates.
struct Settings {
    config: PhpArray,
    component_template_finder: SharedComponentTemplateFinder,
}

/// The `$config` and `$componentTemplateFinder` of a factory.
///
/// PHP has one factory service; the Rust service builds a factory on each thread that
/// renders (see `dependency_injection::service_objects`), and the
/// factories of one service share these, so that a change made through
/// one of them (as the Toolkit's `KitContextRunner` makes with
/// reflection) is seen by all.
#[derive(Clone)]
pub struct ComponentFactorySettings(Arc<Mutex<Settings>>);

impl Debug for ComponentFactorySettings {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        f.debug_struct("ComponentFactorySettings")
            .finish_non_exhaustive()
    }
}

impl ComponentFactorySettings {
    /// The settings of a new factory.
    #[must_use]
    pub fn new(component_template_finder: SharedComponentTemplateFinder, config: PhpArray) -> Self {
        Self(Arc::new(Mutex::new(Settings {
            config,
            component_template_finder,
        })))
    }

    fn lock(&self) -> Result<MutexGuard<'_, Settings>, Error> {
        self.0.lock().map_err(|_| poisoned())
    }
}

/// The caches that `reset()` clears.
#[derive(Debug, Default)]
struct State {
    /// `$writableProperties`: component name, then property.
    writable_properties: HashMap<Vec<u8>, HashMap<Vec<u8>, bool>>,
    /// `$metadata`.
    metadata: HashMap<Vec<u8>, ComponentMetadata>,
}

/// `ComponentFactory`.
pub struct ComponentFactory {
    settings: ComponentFactorySettings,
    components: Box<dyn ContainerInterface>,
    property_accessor: Box<dyn PropertyAccessorInterface>,
    event_dispatcher: Box<dyn EventDispatcherInterface>,
    /// `$classMap`: class name to component name.
    class_map: PhpArray,
    escaper: EscaperRuntime,
    state: Mutex<State>,
}

/// The error for a lock that a panic left poisoned.
fn poisoned() -> Error {
    Error::exception("Error", "The ComponentFactory state is not available")
}

/// What a listener or a service threw.
fn from_throwable(error: &(dyn StdError + Send + Sync + 'static)) -> Error {
    if let Some(error) = error.downcast_ref::<Error>() {
        return error.clone();
    }
    if let Some(thrown) = error.downcast_ref::<Thrown>() {
        return thrown.clone().into();
    }
    Error::exception("Exception", error.to_string())
}

/// `levenshtein($a, $b)`: insertions, replacements and deletions cost 1.
fn levenshtein(a: &[u8], b: &[u8]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, &ca) in a.iter().enumerate() {
        let mut previous = row[0];
        row[0] = i + 1;
        for (j, &cb) in b.iter().enumerate() {
            let current = row[j + 1];
            row[j + 1] = if ca == cb {
                previous
            } else {
                1 + previous.min(current).min(row[j])
            };
            previous = current;
        }
    }
    row[b.len()]
}

/// The bytes of a PHP string.
fn bytes(s: &PhpString) -> Vec<u8> {
    s.as_bytes().to_vec()
}

impl ComponentFactory {
    /// `new ComponentFactory($componentTemplateFinder, $components,
    /// $propertyAccessor, $eventDispatcher, $config, $classMap, $twig)`.
    #[must_use]
    pub fn new(
        component_template_finder: SharedComponentTemplateFinder,
        components: Box<dyn ContainerInterface>,
        property_accessor: Box<dyn PropertyAccessorInterface>,
        event_dispatcher: Box<dyn EventDispatcherInterface>,
        config: PhpArray,
        class_map: PhpArray,
        escaper: EscaperRuntime,
    ) -> Self {
        Self::with_settings(
            ComponentFactorySettings::new(component_template_finder, config),
            components,
            property_accessor,
            event_dispatcher,
            class_map,
            escaper,
        )
    }

    /// A factory whose `$config` and `$componentTemplateFinder` are
    /// `settings`, which other factories may share.
    #[must_use]
    pub fn with_settings(
        settings: ComponentFactorySettings,
        components: Box<dyn ContainerInterface>,
        property_accessor: Box<dyn PropertyAccessorInterface>,
        event_dispatcher: Box<dyn EventDispatcherInterface>,
        class_map: PhpArray,
        escaper: EscaperRuntime,
    ) -> Self {
        Self {
            settings,
            components,
            property_accessor,
            event_dispatcher,
            class_map,
            escaper,
            state: Mutex::new(State::default()),
        }
    }

    /// The private `$config` property, as reflection reads it.
    ///
    /// # Errors
    ///
    /// None in practice: only a lock that a panic poisoned.
    pub fn config(&self) -> Result<PhpArray, Error> {
        Ok(self.settings.lock()?.config.clone())
    }

    /// Sets the private `$config` property, as reflection does.
    ///
    /// # Errors
    ///
    /// None in practice: only a lock that a panic poisoned.
    pub fn set_config(&self, config: PhpArray) -> Result<(), Error> {
        self.settings.lock()?.config = config;
        Ok(())
    }

    /// The private `$componentTemplateFinder` property, as reflection
    /// reads it.
    ///
    /// # Errors
    ///
    /// None in practice: only a lock that a panic poisoned.
    pub fn component_template_finder(&self) -> Result<SharedComponentTemplateFinder, Error> {
        Ok(Arc::clone(&self.settings.lock()?.component_template_finder))
    }

    /// Sets the private `$componentTemplateFinder` property, as
    /// reflection does.
    ///
    /// # Errors
    ///
    /// None in practice: only a lock that a panic poisoned.
    pub fn set_component_template_finder(
        &self,
        finder: SharedComponentTemplateFinder,
    ) -> Result<(), Error> {
        self.settings.lock()?.component_template_finder = finder;
        Ok(())
    }

    fn state(&self) -> Result<MutexGuard<'_, State>, Error> {
        self.state.lock().map_err(|_| poisoned())
    }

    /// `metadataFor($name)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an unknown component (with the
    /// names that look like it).
    pub fn metadata_for(&self, name: &[u8]) -> Result<ComponentMetadata, Error> {
        let mut state = self.state()?;
        let mut settings = self.settings.lock()?;
        if let Some(metadata) = state.metadata.get(name) {
            return Ok(metadata.clone());
        }

        if let Some(Value::Array(config)) = settings.config.get(&Key::from_bytes(name))
            && !config.is_empty()
        {
            let metadata = ComponentMetadata::new(config.clone());
            state.metadata.insert(name.to_vec(), metadata.clone());
            return Ok(metadata);
        }

        let finder = Arc::clone(&settings.component_template_finder);
        if let Some(template) = finder
            .find_anonymous_component_template(name)?
            .filter(|t| !t.is_empty() && t != b"0")
        {
            let mut config = PhpArray::new();
            config.insert("key", Value::String(PhpString::from(name)));
            config.insert("template", Value::String(PhpString::from(template)));
            settings
                .config
                .insert(Key::from_bytes(name), Value::Array(config.clone()));
            let metadata = ComponentMetadata::new(config);
            state.metadata.insert(name.to_vec(), metadata.clone());
            return Ok(metadata);
        }

        if let Some(mapped_name) = self
            .class_map
            .get(&Key::from_bytes(name))
            .and_then(Value::to_php_string)
            .filter(|n| !n.is_empty() && n.as_bytes() != b"0")
        {
            let mapped_name = bytes(&mapped_name);
            if let Some(Value::Array(config)) = settings.config.get(&Key::from_bytes(&mapped_name))
                && !config.is_empty()
            {
                let config = config.clone();
                let metadata = state
                    .metadata
                    .entry(mapped_name)
                    .or_insert_with(|| ComponentMetadata::new(config))
                    .clone();
                state.metadata.insert(name.to_vec(), metadata.clone());
                return Ok(metadata);
            }

            return Err(Error::exception(
                "InvalidArgumentException",
                format!("Unknown component \"{}\".", String::from_utf8_lossy(name)),
            ));
        }

        drop(state);
        Err(Self::unknown_component_exception(&settings.config, name))
    }

    /// `create($name, $data)`: creates the component and "mounts" it with
    /// the passed data.
    ///
    /// # Errors
    ///
    /// `metadataFor()`'s errors, the container's, and what mounting
    /// throws.
    pub fn create(&self, name: &[u8], data: PhpArray) -> Result<MountedComponentHandle, Error> {
        let metadata = self.metadata_for(name)?;

        let component = self.component_object(&metadata)?;
        self.mount_from_object(component, data, &metadata)
    }

    /// `get($name)`: the "unmounted" component.
    ///
    /// # Errors
    ///
    /// `metadataFor()`'s errors and the container's.
    pub fn get(&self, name: &[u8]) -> Result<Object, Error> {
        let metadata = self.metadata_for(name)?;

        self.component_object(&metadata)
    }

    fn component_object(&self, metadata: &ComponentMetadata) -> Result<Object, Error> {
        if metadata.is_anonymous() {
            return Ok(new_object(AnonymousComponent::new()));
        }

        match self
            .components
            .get(metadata.name()?.as_bytes())
            .map_err(|e| from_throwable(e.as_ref()))?
        {
            Value::Object(component) => Ok(component),
            other => Err(Error::exception(
                "TypeError",
                format!(
                    "Symfony\\UX\\TwigComponent\\ComponentFactory::mountFromObject(): Argument #1 ($component) must be of type object, {} given",
                    other.debug_type()
                ),
            )),
        }
    }

    /// `mountFromObject($component, $data, $componentMetadata)`.
    ///
    /// # Errors
    ///
    /// What the listeners, the mount hooks and the property accessor
    /// throw.
    pub fn mount_from_object(
        &self,
        component: Object,
        mut data: PhpArray,
        component_metadata: &ComponentMetadata,
    ) -> Result<MountedComponentHandle, Error> {
        let original_data = data.clone();
        let dispatch_pre_mount = self
            .event_dispatcher
            .has_listeners(Some(PreMountEvent::CLASS));
        let anonymous = component.downcast_ref::<AnonymousComponent>();

        // Without mount listeners, nothing can change the data of an anonymous component: it has no hooks and no properties
        let extra_metadata = if let Some(anonymous) = anonymous
            && !dispatch_pre_mount
            && !self
                .event_dispatcher
                .has_listeners(Some(PostMountEvent::CLASS))
        {
            anonymous.mount(data.clone())?;
            PhpArray::new()
        } else {
            self.pre_mount(
                &component,
                &mut data,
                component_metadata,
                dispatch_pre_mount,
            )?;

            Self::mount(&component, &mut data, component_metadata)?;

            if !component_metadata.is_anonymous() {
                // set data that wasn't set in mount on the component directly
                let name = bytes(&component_metadata.name()?);
                for (property, value) in data.clone().iter() {
                    let property_bytes = property.bytes().into_owned();
                    if self.is_writable(&name, &component, &property_bytes)? {
                        let path = String::from_utf8_lossy(&property_bytes).into_owned();
                        self.property_accessor
                            .set_value(
                                &mut Value::Object(component.clone()),
                                PathArg::String(&path),
                                value.clone(),
                            )
                            .map_err(|e| Error::from(e.to_thrown()))?;
                        data.remove(property);
                    }
                }
            }

            self.post_mount(&component, &mut data, component_metadata)?
        };

        // create attributes from "attributes" key if exists
        let attributes_var = Key::from(component_metadata.attributes_var());
        let attributes = match data.remove(&attributes_var) {
            Some(Value::Array(attributes)) => attributes,
            Some(Value::Null) | None => PhpArray::new(),
            Some(other) => {
                return Err(Error::exception(
                    "Error",
                    format!(
                        "Only arrays and Traversables can be unpacked, {} given",
                        other.debug_type()
                    ),
                ));
            }
        };

        let keys: Vec<Key> = data.keys().cloned().collect();
        for key in keys {
            if let Some(value) = data.get_mut(&key)
                && let Value::Object(o) = value
                && o.is_stringable()
            {
                *value = Value::String(to_php_string(value)?);
            }
        }

        // [...$attributes, ...$data]
        let mut merged = PhpArray::new();
        for (key, value) in attributes.iter().chain(data.iter()) {
            let value = value.clone();
            match key {
                Key::Int(_) => {
                    let _ = merged.push(value);
                }
                Key::Str(_) => merged.insert(key.clone(), value),
            }
        }

        Ok(MountedComponentHandle::new(MountedComponent::new(
            component_metadata.name()?.as_bytes(),
            component,
            ComponentAttributesHandle::new(ComponentAttributes::new(merged, self.escaper.clone())),
            Some(original_data),
            extra_metadata,
        )))
    }

    /// `$this->writableProperties[$name][$property] ??=
    /// $this->propertyAccessor->isWritable($component, $property)`.
    fn is_writable(&self, name: &[u8], component: &Object, property: &[u8]) -> Result<bool, Error> {
        if let Some(&writable) = self
            .state()?
            .writable_properties
            .get(name)
            .and_then(|properties| properties.get(property))
        {
            return Ok(writable);
        }
        let path = String::from_utf8_lossy(property).into_owned();
        let writable = self
            .property_accessor
            .is_writable(&Value::Object(component.clone()), PathArg::String(&path))
            .map_err(|e| Error::from(e.to_thrown()))?;
        self.state()?
            .writable_properties
            .entry(name.to_vec())
            .or_default()
            .insert(property.to_vec(), writable);
        Ok(writable)
    }

    fn mount(
        component: &Object,
        data: &mut PhpArray,
        component_metadata: &ComponentMetadata,
    ) -> Result<(), Error> {
        if let Some(anonymous) = component.downcast_ref::<AnonymousComponent>() {
            anonymous.mount(data.clone())?;

            return Ok(());
        }

        if component_metadata.mounts().is_empty() {
            return Ok(());
        }

        let mount = component
            .class_info()
            .and_then(|class| {
                class
                    .methods
                    .iter()
                    .find(|m| m.name.eq_ignore_ascii_case("mount"))
                    .cloned()
            })
            .ok_or_else(|| {
                Error::exception(
                    "ReflectionException",
                    format!("Method {}::mount() does not exist", component.class()),
                )
            })?;

        let mut parameters = Vec::new();
        for parameter in &mount.parameters {
            let key = Key::from(parameter.name.as_str());
            if let Some(value) = data.remove(&key) {
                parameters.push(value);
                // remove the data element so it isn't used to set the property directly.
            } else if parameter.kind == ParameterKind::Optional
                && let Some(default) = &parameter.default
            {
                parameters.push(default.clone());
            } else if parameter.kind == ParameterKind::Variadic {
                // a variadic parameter has no default and takes nothing
            } else {
                return Err(Error::exception(
                    "LogicException",
                    format!(
                        "\"{}::mount()\" has a required ${} parameter. Make sure to pass it or give it a default value.",
                        component.class(),
                        parameter.name
                    ),
                ));
            }
        }

        engine::call(component, "mount", &parameters)?;

        Ok(())
    }

    fn pre_mount(
        &self,
        component: &Object,
        data: &mut PhpArray,
        component_metadata: &ComponentMetadata,
        dispatch: bool,
    ) -> Result<(), Error> {
        if dispatch {
            let mut event =
                PreMountEvent::new(component.clone(), data.clone(), component_metadata.clone());
            self.event_dispatcher
                .dispatch(&mut event, None)
                .map_err(|e| from_throwable(e.as_ref()))?;
            *data = event.into_data();
        }

        for pre_mount in component_metadata.pre_mounts() {
            if let Value::Array(new_data) =
                engine::call(component, &pre_mount, &[Value::Array(data.clone())])?
            {
                *data = new_data;
            }
        }

        Ok(())
    }

    /// The extra metadata collected by the listeners.
    fn post_mount(
        &self,
        component: &Object,
        data: &mut PhpArray,
        component_metadata: &ComponentMetadata,
    ) -> Result<PhpArray, Error> {
        let mut extra_metadata = PhpArray::new();
        if self
            .event_dispatcher
            .has_listeners(Some(PostMountEvent::CLASS))
        {
            let mut event = PostMountEvent::new(
                component.clone(),
                data.clone(),
                Some(component_metadata.clone()),
                PhpArray::new(),
            );
            self.event_dispatcher
                .dispatch(&mut event, None)
                .map_err(|e| from_throwable(e.as_ref()))?;
            (*data, extra_metadata) = event.into_parts();
        }

        for post_mount in component_metadata.post_mounts() {
            if let Value::Array(new_data) =
                engine::call(component, &post_mount, &[Value::Array(data.clone())])?
            {
                *data = new_data;
            }
        }

        Ok(extra_metadata)
    }

    fn unknown_component_exception(config: &PhpArray, name: &[u8]) -> Error {
        let mut message = format!("Unknown component \"{}\".", String::from_utf8_lossy(name));
        let lower_name = name.to_ascii_lowercase();
        let name_length = lower_name.len();
        let mut alternatives = Vec::new();

        for ty in config.keys() {
            let ty = ty.bytes();
            let lower_type = ty.to_ascii_lowercase();
            let lev = levenshtein(&lower_name, &lower_type);

            // $lev <= $nameLength / 3, a float division
            if lev * 3 <= name_length
                || lower_type
                    .windows(lower_name.len().max(1))
                    .any(|w| w == lower_name.as_slice())
                || lower_name.is_empty()
            {
                alternatives.push(String::from_utf8_lossy(&ty).into_owned());
            }
        }

        if alternatives.is_empty() {
            message.push_str(" And no matching anonymous component template was found.");
        } else {
            if alternatives.len() == 1 {
                message.push_str(" Did you mean this: \"");
            } else {
                message.push_str(" Did you mean one of these: \"");
            }

            message.push_str(&alternatives.join("\", \""));
            message.push_str("\"?");
        }

        Error::exception("InvalidArgumentException", message)
    }

    /// `reset()`.
    ///
    /// # Errors
    ///
    /// None in practice: only a lock that a panic poisoned.
    pub fn reset(&self) -> Result<(), Error> {
        {
            let mut state = self.state()?;
            state.writable_properties.clear();
            state.metadata.clear();
        }
        Ok(())
    }
}
