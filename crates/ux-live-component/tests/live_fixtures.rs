//! The fixture classes of the integration tests: class metadata, its
//! `#[LiveProp]`s and objects with a property store, as upstream's
//! fixture classes and anonymous classes give them to reflection.
//!
//! Upstream: none

use std::fmt;

use php_value::reflection::{ClassInfo, PropertyInfo, PropertyStore};
use php_value::value::new_object;
use php_value::{Object, PhpArray, PhpObject, Thrown, Value};
use symfony_type_info::class_table;
use symfony_ux_live_component::attribute::LiveComponentClass;
use symfony_ux_live_component::attribute::live_prop::{LiveProp, LivePropArgs, Writable};
use symfony_ux_live_component::metadata::live_component_metadata_factory::register_live_component_class;

/// An object of a fixture class.
pub struct Instance {
    info: ClassInfo,
    store: PropertyStore,
    returns: Vec<(String, Value)>,
}

impl fmt::Debug for Instance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Instance")
            .field("class", &self.info.name)
            .finish_non_exhaustive()
    }
}

impl PhpObject for Instance {
    fn class(&self) -> &str {
        &self.info.name
    }

    fn properties(&self) -> PhpArray {
        self.store.to_array()
    }

    fn methods(&self) -> Vec<String> {
        self.info.methods.iter().map(|m| m.name.clone()).collect()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        // the fixtures' methods return a constant
        self.methods()
            .iter()
            .any(|method| method.eq_ignore_ascii_case(name))
            .then(|| {
                Ok(self
                    .returns
                    .iter()
                    .find(|(method, _)| method.eq_ignore_ascii_case(name))
                    .map_or(Value::Null, |(_, value)| value.clone()))
            })
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&self.info)
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.store)
    }
}

/// A fixture class: its metadata and `#[LiveProp]`s.
pub struct FixtureClass {
    /// The class.
    pub info: ClassInfo,
    returns: Vec<(String, Value)>,
}

impl FixtureClass {
    /// Declares `class` (for the property info extractor and the metadata
    /// factory).
    pub fn declare(class: LiveComponentClass) -> Self {
        class_table::declare_class(class.info.clone());
        let info = class.info.clone();
        register_live_component_class(class);
        Self {
            info,
            returns: Vec::new(),
        }
    }

    /// A class that is not a live component (declared for the property
    /// info extractor only).
    pub fn plain(info: ClassInfo) -> Self {
        class_table::declare_class(info.clone());
        Self {
            info,
            returns: Vec::new(),
        }
    }

    /// `new Class()`.
    /// With `method` returning `value` (the other methods return null).
    #[must_use]
    pub fn returning(mut self, method: &str, value: Value) -> Self {
        self.returns.push((method.to_owned(), value));
        self
    }

    /// `new Class()`.
    pub fn create(&self) -> Object {
        new_object(Instance {
            store: PropertyStore::new(&self.info),
            info: self.info.clone(),
            returns: self.returns.clone(),
        })
    }

    /// `$object->name`.
    pub fn get(object: &Object, name: &str) -> Value {
        object
            .property_store()
            .and_then(|store| store.get(name))
            .unwrap_or_default()
    }
}

/// A public typed property with a default.
pub fn typed(class: &str, name: &str, ty: &str, default: Value) -> PropertyInfo {
    let mut property = PropertyInfo::new(name).typed(ty).default_value(default);
    class.clone_into(&mut property.class);
    property
}

/// `#[LiveProp(...)]`.
pub fn live_prop(args: LivePropArgs) -> LiveProp {
    LiveProp::new(args).unwrap()
}

/// `#[LiveProp(writable: true)]`.
pub fn writable() -> LiveProp {
    live_prop(LivePropArgs {
        writable: Writable::Bool(true),
        ..LivePropArgs::default()
    })
}

/// `#[LiveProp(updateFromParent: true)]`.
pub fn update_from_parent() -> LiveProp {
    live_prop(LivePropArgs {
        update_from_parent: true,
        ..LivePropArgs::default()
    })
}

/// A live prop of a fixture class: name, type, default and `#[LiveProp]`.
pub type LivePropSpec<'a> = (&'a str, &'a str, Value, LiveProp);

/// A class with live props.
pub fn class_with(name: &str, props: Vec<LivePropSpec<'_>>) -> FixtureClass {
    class_with_plain(name, props, Vec::new())
}

/// A class with live props, then properties that are not live props.
pub fn class_with_plain(
    name: &str,
    props: Vec<LivePropSpec<'_>>,
    plain: Vec<PropertyInfo>,
) -> FixtureClass {
    let mut info = ClassInfo::new(name);
    for (prop, ty, default, _) in &props {
        info.properties.push(typed(name, prop, ty, default.clone()));
    }
    info.properties.extend(plain);
    let mut class = LiveComponentClass::new(info);
    for (prop, _, _, live_prop) in props {
        class = class.live_prop(prop, live_prop);
    }
    FixtureClass::declare(class)
}
