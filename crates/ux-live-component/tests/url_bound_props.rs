//! tests/Fixtures/Component/ComponentWithUrlBoundProps.php and
//! tests/Fixtures/Dto/Address.php: the class with its `#[LiveProp]`s, and
//! an object of it whose methods do what the fixture's methods do.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "the serializer's class registry takes a shared closure (Instantiator, an Arc)"
)]

use std::fmt;
use std::sync::Arc;

use php_value::reflection::{
    ClassInfo, MethodInfo, PropertyInfo, PropertyStore, Type as ReflectionType,
};
use php_value::value::new_object;
use php_value::{Object, PhpArray, PhpObject, Thrown, Value, php_array};
use symfony_serializer::php::{self as serializer_php, attribute as serializer_attribute};
use symfony_type_info::class_table;
use symfony_ux_live_component::attribute::LiveComponentClass;
use symfony_ux_live_component::attribute::live_prop::{LiveProp, LivePropArgs, Writable};
use symfony_ux_live_component::live_component_hydrator::register_instantiator;
use symfony_ux_live_component::metadata::live_component_metadata_factory::register_live_component_class;
use symfony_ux_live_component::metadata::url_mapping::UrlMapping;

use crate::kernel_components::response;

pub const COMPONENT_WITH_URL_BOUND_PROPS: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Component\\ComponentWithUrlBoundProps";
pub const ADDRESS: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Dto\\Address";

/// `?T`.
pub fn nullable(name: &str) -> ReflectionType {
    ReflectionType::Union(vec![
        ReflectionType::Named(name.to_owned()),
        ReflectionType::Named("null".to_owned()),
    ])
}

/// A public typed property of the fixture.
pub fn property(name: &str, ty: ReflectionType) -> PropertyInfo {
    let mut property = PropertyInfo::new(name);
    COMPONENT_WITH_URL_BOUND_PROPS.clone_into(&mut property.class);
    property.ty = Some(ty);
    property
}

/// `new LiveProp(...)`.
pub fn live_prop(args: LivePropArgs) -> LiveProp {
    LiveProp::new(args).unwrap()
}

/// `new LiveProp(url: $url)`.
pub fn url(url: UrlMapping) -> LivePropArgs {
    LivePropArgs {
        url: Some(url),
        ..LivePropArgs::default()
    }
}

/// `new UrlMapping(as: $as)`.
pub fn alias(alias: &str) -> UrlMapping {
    UrlMapping {
        as_: Some(alias.to_owned()),
        map_path: false,
    }
}

/// `new UrlMapping(mapPath: true)`.
pub fn path(alias: Option<&str>) -> UrlMapping {
    UrlMapping {
        as_: alias.map(str::to_owned),
        map_path: true,
    }
}

/// The fixture's live props: name, declared type and `#[LiveProp]`.
pub fn url_bound_props() -> Vec<(&'static str, ReflectionType, LivePropArgs)> {
    let string = || nullable("string");
    let array = || ReflectionType::Named("array".to_owned());
    vec![
        ("stringProp", string(), url(UrlMapping::default())),
        ("intProp", nullable("int"), url(UrlMapping::default())),
        ("arrayProp", array(), url(UrlMapping::default())),
        ("arrayPropAlias", array(), url(alias("arr_alias"))),
        (
            "arrayPropFieldName",
            array(),
            LivePropArgs {
                writable: Writable::Bool(true),
                field_name: Some("getArrayFieldName()".to_owned()),
                ..url(UrlMapping::default())
            },
        ),
        ("unboundProp", string(), LivePropArgs::default()),
        ("objectProp", nullable(ADDRESS), url(UrlMapping::default())),
        (
            "objectPropWithSerializerForHydration",
            nullable(ADDRESS),
            LivePropArgs {
                use_serializer_for_hydration: true,
                ..url(UrlMapping::default())
            },
        ),
        (
            "propWithField1",
            string(),
            LivePropArgs {
                field_name: Some("field1".to_owned()),
                ..url(UrlMapping::default())
            },
        ),
        (
            "propWithField2",
            string(),
            LivePropArgs {
                field_name: Some("getField2()".to_owned()),
                ..url(UrlMapping::default())
            },
        ),
        (
            "maybeBoundProp",
            string(),
            LivePropArgs {
                modifier: Some("modifyMaybeBoundProp".to_owned()),
                ..LivePropArgs::default()
            },
        ),
        (
            "maybeBoundPropInUrl",
            nullable("bool"),
            LivePropArgs::default(),
        ),
        (
            "propertyWithModifierAndAlias",
            string(),
            LivePropArgs {
                modifier: Some("modifyPropertyWithModifierAndAlias".to_owned()),
                ..url(alias("p"))
            },
        ),
        ("boundPropWithAlias", string(), url(alias("q"))),
        (
            "boundPropWithCustomAlias",
            string(),
            LivePropArgs {
                modifier: Some("modifyBoundPropWithCustomAlias".to_owned()),
                ..url(UrlMapping::default())
            },
        ),
        ("customAlias", string(), LivePropArgs::default()),
        (
            "pathProp",
            string(),
            LivePropArgs {
                writable: Writable::Bool(true),
                ..url(path(None))
            },
        ),
        (
            "pathPropWithAlias",
            string(),
            LivePropArgs {
                writable: Writable::Bool(true),
                ..url(path(Some("pathAlias")))
            },
        ),
        (
            "pathPropForAnotherController",
            string(),
            LivePropArgs {
                writable: Writable::Bool(true),
                ..url(path(None))
            },
        ),
    ]
}

/// tests/Fixtures/Component/ComponentWithUrlBoundProps.php.
pub fn component_with_url_bound_props() -> LiveComponentClass {
    let mut info = ClassInfo::new(COMPONENT_WITH_URL_BOUND_PROPS);
    for name in [
        "modifyPropertyWithModifierAndAlias",
        "getField2",
        "modifyMaybeBoundProp",
        "modifyBoundPropWithCustomAlias",
        "updateLiveProp",
        "plainResponse",
        "getArrayFieldName",
        "__invoke",
    ] {
        info.methods.push(MethodInfo::new(name));
    }
    let mut class = LiveComponentClass::new(info);
    for (name, ty, args) in url_bound_props() {
        class
            .info
            .properties
            .push(property(name, ty).default_value(default_of(name)));
        class = class.live_prop(name, live_prop(args));
    }
    class
}

/// The default value of a property of the fixture.
fn default_of(name: &str) -> Value {
    match name {
        "arrayProp" | "arrayPropAlias" | "arrayPropFieldName" => Value::Array(PhpArray::new()),
        "maybeBoundPropInUrl" => Value::Bool(false),
        "pathPropForAnotherController" => Value::from("foo"),
        _ => Value::Null,
    }
}

/// tests/Fixtures/Dto/Address.php: `public string $address;` and
/// `public string $city;`.
pub fn address_class() -> ClassInfo {
    let mut info = ClassInfo::new(ADDRESS);
    for name in ["address", "city"] {
        let mut property = PropertyInfo::new(name).typed("string");
        ADDRESS.clone_into(&mut property.class);
        info.properties.push(property);
    }
    info
}

/// Declares the fixture classes (for the property info extractor and the
/// metadata factory).
pub fn declare() {
    let class = component_with_url_bound_props();
    class_table::declare_class(address_class());
    class_table::declare_class(class.info.clone());
    register_live_component_class(class.with_as_live_component());
}

/// Declares `Address` to the class table, the hydrators and the
/// serializer: `new Address()` and
/// `#[SerializedName(serializedName: 'c')]` on `$city`.
pub fn declare_to_serializer() {
    if class_table::get(ADDRESS).is_none() {
        class_table::declare_class(address_class());
    }
    register_instantiator(ADDRESS, new_address);
    serializer_php::register_class(ADDRESS, Arc::new(new_address));
    serializer_attribute::declare(
        ADDRESS,
        serializer_attribute::ClassAttributes {
            class: Vec::new(),
            properties: vec![
                ("address".to_owned(), Vec::new()),
                (
                    "city".to_owned(),
                    vec![serializer_attribute::Attribute::new(
                        "Symfony\\Component\\Serializer\\Attribute\\SerializedName",
                        php_array! { "serializedName" => "c" },
                    )],
                ),
            ],
            methods: Vec::new(),
        },
    );
}

/// An object of a class with a property store and no method.
pub struct Plain {
    info: ClassInfo,
    store: PropertyStore,
}

impl fmt::Debug for Plain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Plain")
            .field("class", &self.info.name)
            .finish_non_exhaustive()
    }
}

impl PhpObject for Plain {
    fn class(&self) -> &str {
        &self.info.name
    }

    fn properties(&self) -> PhpArray {
        self.store.to_array()
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&self.info)
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.store)
    }
}

/// `new Address()`.
pub fn new_address() -> Object {
    new_plain(address_class())
}

/// `new $class()` for a class with properties only.
pub fn new_plain(info: ClassInfo) -> Object {
    new_object(Plain {
        store: PropertyStore::new(&info),
        info,
    })
}

/// `new ComponentWithUrlBoundProps()`.
pub struct UrlBoundProps {
    info: ClassInfo,
    store: PropertyStore,
}

impl fmt::Debug for UrlBoundProps {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ComponentWithUrlBoundProps")
            .finish_non_exhaustive()
    }
}

impl UrlBoundProps {
    /// `new ComponentWithUrlBoundProps()`.
    pub fn create() -> Object {
        let info = component_with_url_bound_props().info;
        new_object(Self {
            store: PropertyStore::new(&info),
            info,
        })
    }

    fn get(&self, name: &str) -> Value {
        self.store.get(name).unwrap_or_default()
    }
}

/// The `LiveProp` argument of a modifier.
fn live_prop_argument(arguments: &[Value]) -> Result<LiveProp, Thrown> {
    arguments
        .first()
        .and_then(Value::as_object)
        .and_then(|object| object.downcast_ref::<LiveProp>().cloned())
        .ok_or_else(|| Thrown::new("TypeError", "A LiveProp was expected", 0))
}

impl PhpObject for UrlBoundProps {
    fn class(&self) -> &str {
        COMPONENT_WITH_URL_BOUND_PROPS
    }

    fn properties(&self) -> PhpArray {
        self.store.to_array()
    }

    fn methods(&self) -> Vec<String> {
        self.info.methods.iter().map(|m| m.name.clone()).collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let modified = |prop: Result<LiveProp, Thrown>| prop.map(|p| Value::Object(new_object(p)));
        Some(match name.to_ascii_lowercase().as_str() {
            "modifypropertywithmodifierandalias" => {
                modified(live_prop_argument(arguments).map(|prop| match prop.url() {
                    Some(mapping) => {
                        let as_ = format!("alias_{}", mapping.as_.as_deref().unwrap_or_default());
                        prop.with_url(Some(alias(&as_)))
                    }
                    None => prop,
                }))
            }
            "getfield2" => Ok(Value::from("field2")),
            "modifymaybeboundprop" => modified(live_prop_argument(arguments).map(|prop| {
                // withUrl($this->maybeBoundPropInUrl)
                let url = self.get("maybeBoundPropInUrl").is_truthy();
                prop.with_url(url.then(UrlMapping::default))
            })),
            "modifyboundpropwithcustomalias" => {
                modified(live_prop_argument(arguments).map(|prop| {
                    let custom = self.get("customAlias");
                    match custom.to_php_string() {
                        Some(custom_alias) if custom.is_truthy() => {
                            prop.with_url(Some(alias(&custom_alias.to_string_lossy())))
                        }
                        _ => prop,
                    }
                }))
            }
            "getarrayfieldname" => Ok(Value::from("arr_field_name")),
            // `#[LiveAction] updateLiveProp(#[LiveArg] string $propName,
            // #[LiveArg] mixed $propValue)`
            "updateliveprop" => {
                let prop_name = arguments
                    .first()
                    .and_then(Value::to_php_string)
                    .map_or_default(|name| name.to_string_lossy().into_owned());
                if self.info.properties.iter().any(|p| p.name == prop_name) {
                    self.store
                        .set(&prop_name, arguments.get(1).cloned().unwrap_or_default());
                    Ok(Value::Null)
                } else {
                    Err(Thrown::new(
                        "InvalidArgumentException",
                        format!(
                            "Property \"{prop_name}\" does not exist on component \"{COMPONENT_WITH_URL_BOUND_PROPS}\"."
                        ),
                        0,
                    ))
                }
            }
            "plainresponse" => {
                self.store
                    .set("stringProp", Value::from("server-side value"));
                response("Not a render of the component.", 200)
            }
            "__invoke" => Ok(Value::Null),
            _ => return None,
        })
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&self.info)
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.store)
    }
}

/// `$object`'s properties, for `assertEquals()`.
pub fn properties_of(value: &Value) -> Value {
    match value {
        Value::Object(object) => Value::Array(php_array![
            "class" => object.class(),
            "properties" => Value::Array(object.properties()),
        ]),
        other => other.clone(),
    }
}
