//! The component classes of `tests/Fixtures` as Rust objects: each one's
//! reflection model and attributes (as data, see `attribute`), and the
//! bodies of its methods. `OtherDirectory` (it needs `OptionsResolver`) is not here.
//!
//! The classes of upstream's `tests/Fixtures/Component`, `tests/Fixtures/AcmeComponent`
//! and `tests/Fixtures/Service/ServiceA.php`.
//!
//! Upstream: none

use std::fmt;
use std::sync::LazyLock;

use php_value::object::{GenericObject, StdClass};
use php_value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, PropertyInfo, PropertyStore, Visibility,
};
use php_value::value::new_object;
use php_value::{Key, Object, PhpArray, PhpObject, Thrown, Value};
use symfony_ux_twig_component::attribute::ComponentClass;
use symfony_ux_twig_component::attribute::as_twig_component::AsTwigComponent;
use symfony_ux_twig_component::attribute::expose_in_template::ExposeInTemplate;
use symfony_ux_twig_component::attribute::post_mount::PostMount;
use symfony_ux_twig_component::attribute::pre_mount::PreMount;

/// The namespace of the fixture components.
pub const NS: &str = "Symfony\\UX\\TwigComponent\\Tests\\Fixtures\\Component\\";

/// The namespace of the `Acme` fixture components.
pub const ACME_NS: &str = "Symfony\\UX\\TwigComponent\\Tests\\Fixtures\\AcmeComponent\\";

/// A method body: the object and the arguments.
pub type Body = fn(&Fixture, &[Value]) -> Result<Value, Thrown>;

/// A fixture class: its model, its method bodies and what its
/// constructor sets.
pub struct Spec {
    /// The class and its attributes.
    pub class: LazyLock<ComponentClass>,
    /// The bodies of its methods; `$name::set` is the `set` hook of a property.
    pub bodies: &'static [(&'static str, Body)],
    pub init: fn(&Fixture),
}

impl Spec {
    /// `new Class(...)`, with the services the container gives it.
    pub fn create(&'static self) -> Object {
        let fixture = Fixture {
            spec: self,
            store: PropertyStore::new(&self.class.info),
        };
        (self.init)(&fixture);
        new_object(fixture)
    }
}

/// An object of a fixture class.
pub struct Fixture {
    spec: &'static Spec,
    store: PropertyStore,
}

impl fmt::Debug for Fixture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Fixture")
            .field("class", &self.spec.class.info.name)
            .finish_non_exhaustive()
    }
}

impl Fixture {
    /// `$this->name`.
    pub fn get(&self, name: &str) -> Value {
        self.store.get(name).unwrap_or_default()
    }

    /// `$this->name = $value`.
    pub fn set(&self, name: &str, value: Value) {
        self.store.set(name, value);
    }

    /// `unset($this->name)`.
    pub fn unset(&self, name: &str) {
        self.store.unset(name);
    }
}

impl PhpObject for Fixture {
    fn class(&self) -> &str {
        &self.spec.class.info.name
    }

    /// `(array) $object`: private and protected names are mangled.
    fn properties(&self) -> PhpArray {
        let info = &self.spec.class.info;
        let mut array = PhpArray::new();
        for (key, value) in self.store.to_array().iter() {
            let name = String::from_utf8_lossy(&key.bytes()).into_owned();
            let property = info.get_property(&name).or_else(|| {
                info.parent_private_properties
                    .iter()
                    .find(|p| p.name == name)
            });
            let mangled = match property.map(|p| (p.visibility, p.class.as_str())) {
                Some((Visibility::Private, class)) => format!("\0{class}\0{name}"),
                Some((Visibility::Protected, _)) => format!("\0*\0{name}"),
                _ => name,
            };
            array.insert(mangled.as_str(), value.clone());
        }
        array
    }

    fn methods(&self) -> Vec<String> {
        self.spec
            .class
            .info
            .methods
            .iter()
            .map(|m| m.name.clone())
            .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.spec
            .bodies
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, body)| body(self, arguments))
    }

    fn hook(&self, name: &str, value: Option<Value>) -> Option<Result<Value, Thrown>> {
        self.call_method(&format!("${name}::set"), &[value?])
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&self.spec.class.info)
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.store)
    }
}

pub const fn no_init(_: &Fixture) {}

pub fn arg(arguments: &[Value], i: usize) -> Value {
    arguments.get(i).cloned().unwrap_or_default()
}

/// The class `name` of `NS`.
fn component(name: &str) -> ClassInfo {
    ClassInfo::new(&format!("{NS}{name}"))
}

/// `#[AsTwigComponent]` on a class of `NS` without members.
fn empty(name: &str, attribute: AsTwigComponent) -> ComponentClass {
    ComponentClass::new(component(name)).with_as_twig_component(attribute)
}

fn public(name: &str) -> PropertyInfo {
    PropertyInfo::new(name)
}

fn private(name: &str) -> PropertyInfo {
    PropertyInfo::new(name).visibility(Visibility::Private)
}

fn string(value: &str) -> Value {
    Value::from(value)
}

macro_rules! empty_spec {
    ($static:ident, $class:literal, $attribute:expr) => {
        pub static $static: Spec = Spec {
            class: LazyLock::new(|| empty($class, $attribute)),
            bodies: &[],
            init: no_init,
        };
    };
}

empty_spec!(
    BASIC_COMPONENT,
    "BasicComponent",
    AsTwigComponent::default()
);
empty_spec!(
    CUSTOM_ATTRIBUTES,
    "CustomAttributes",
    AsTwigComponent::named("custom_attributes").attributes_var("_attributes")
);
empty_spec!(
    DEFAULT_TEMPLATE_COMPONENT,
    "DefaultTemplateComponent",
    AsTwigComponent::named("default_template_component")
);
empty_spec!(DIV_COMPONENT, "DivComponent", AsTwigComponent::default());
empty_spec!(DIV_COMPONENT1, "DivComponent1", AsTwigComponent::default());
empty_spec!(DIV_COMPONENT2, "DivComponent2", AsTwigComponent::default());
empty_spec!(DIV_COMPONENT3, "DivComponent3", AsTwigComponent::default());
empty_spec!(DIV_COMPONENT4, "DivComponent4", AsTwigComponent::default());
empty_spec!(DIV_COMPONENT6, "DivComponent6", AsTwigComponent::default());
empty_spec!(
    DIV_COMPONENT_NO_PASS,
    "DivComponentNoPass",
    AsTwigComponent::default()
);
empty_spec!(
    DIV_COMPONENT_WRAPPER,
    "DivComponentWrapper",
    AsTwigComponent::default()
);
empty_spec!(
    DIV_COMPONENT_WRAPPER2,
    "DivComponentWrapper2",
    AsTwigComponent::default()
);
empty_spec!(
    DYNAMIC_NAME_COMPONENT1,
    "DynamicNameComponent1",
    AsTwigComponent::named("DynamicNameComponent1")
        .template("components/dynamic_name_component_1.html.twig")
);
empty_spec!(
    DYNAMIC_NAME_COMPONENT2,
    "DynamicNameComponent2",
    AsTwigComponent::named("DynamicNameComponent2")
        .template("components/dynamic_name_component_2.html.twig")
);
empty_spec!(
    NAMESPACED_COMPONENT,
    "NamespacedComponent",
    AsTwigComponent::named("foo:bar:baz")
);
empty_spec!(
    STRING_TEMPLATE_COMPONENT,
    "StringTemplateComponent",
    AsTwigComponent::named("string_template_component")
        .template("components/custom_string_template.html.twig")
);
empty_spec!(
    MISSING_METHOD_COMPONENT,
    "MissingMethodComponent",
    AsTwigComponent::named("missing_method_component")
        .template_from_method("thisMethodDoesNotExist")
);
empty_spec!(WITH_SLOTS, "WithSlots", AsTwigComponent::default());
empty_spec!(
    FOO_BAR_BAZ,
    "FooBar\\Baz",
    AsTwigComponent::named("FooBar:Baz")
);
empty_spec!(
    COMPONENT_IN_SUB_DIRECTORY,
    "SubDirectory\\ComponentInSubDirectory",
    AsTwigComponent::default()
);

/// `AcmeComponent\AcmeRootComponent`.
pub static ACME_ROOT_COMPONENT: Spec = Spec {
    class: LazyLock::new(|| {
        ComponentClass::new(ClassInfo::new(&format!("{ACME_NS}AcmeRootComponent")))
            .with_as_twig_component(AsTwigComponent::default())
    }),
    bodies: &[],
    init: no_init,
};

/// `AcmeComponent\AcmeSubDir\AcmeOtherComponent`.
pub static ACME_OTHER_COMPONENT: Spec = Spec {
    class: LazyLock::new(|| {
        ComponentClass::new(ClassInfo::new(&format!(
            "{ACME_NS}AcmeSubDir\\AcmeOtherComponent"
        )))
        .with_as_twig_component(AsTwigComponent::default())
    }),
    bodies: &[],
    init: no_init,
};

/// `Service\ServiceA`: a shared service, one object for all components.
fn service_a() -> Object {
    static SERVICE_A: LazyLock<Object> = LazyLock::new(|| {
        let mut properties = PhpArray::new();
        properties.insert("value", string("service a value"));
        new_object(GenericObject::new(
            "Symfony\\UX\\TwigComponent\\Tests\\Fixtures\\Service\\ServiceA",
            properties,
        ))
    });
    SERVICE_A.clone()
}

/// `ComponentA`.
pub static COMPONENT_A: Spec =
    Spec {
        class: LazyLock::new(|| {
            let attribute = AsTwigComponent::named("component_a");
            ComponentClass::new(
                component("ComponentA")
                    .property(public("propA"))
                    .property(private("propB"))
                    .property(private("service"))
                    .method(MethodInfo::new("__construct").parameter(
                        ParameterInfo::new("service").typed(
                            "Symfony\\UX\\TwigComponent\\Tests\\Fixtures\\Service\\ServiceA",
                        ),
                    ))
                    .method(MethodInfo::new("getService"))
                    .method(MethodInfo::new("mount").parameter(ParameterInfo::new("propB")))
                    .method(MethodInfo::new("getPropB")),
            )
            .with_as_twig_component(attribute)
        }),
        bodies: &[
            ("getService", |o, _| Ok(o.get("service"))),
            ("mount", |o, a| {
                o.set("propB", arg(a, 0));
                Ok(Value::Null)
            }),
            ("getPropB", |o, _| Ok(o.get("propB"))),
        ],
        init: |o| o.set("service", Value::Object(service_a())),
    };

/// `ComponentB`.
pub static COMPONENT_B: Spec = Spec {
    class: LazyLock::new(|| {
        let attribute =
            AsTwigComponent::named("component_b").template("components/custom1.html.twig");
        ComponentClass::new(
            component("ComponentB")
                .property(public("value").typed("string"))
                .property(public("postValue").typed("string"))
                .method(
                    MethodInfo::new("preMount")
                        .parameter(ParameterInfo::new("data").typed("array"))
                        .returns("array"),
                )
                .method(
                    MethodInfo::new("postMount")
                        .parameter(ParameterInfo::new("data").typed("array"))
                        .returns("array"),
                ),
        )
        .with_as_twig_component(attribute)
        .pre_mount("preMount", PreMount::default())
        .post_mount("postMount", PostMount::default())
    }),
    bodies: &[
        ("preMount", |_, a| {
            let Value::Array(mut data) = arg(a, 0) else {
                return Ok(Value::Array(PhpArray::new()));
            };
            if let Some(value) = data.get(&Key::from("value")).filter(|v| !v.is_null()) {
                let mut prefixed = b"pre-mount ".to_vec();
                prefixed.extend_from_slice(value.to_php_string().unwrap_or_default().as_bytes());
                data.insert("value", Value::String(prefixed.into()));
            }
            Ok(Value::Array(data))
        }),
        ("postMount", |o, a| {
            let extra = match arg(a, 0) {
                Value::Array(data) => data
                    .get(&Key::from("extra"))
                    .filter(|v| !v.is_null())
                    .cloned()
                    .unwrap_or_else(|| string("default")),
                _ => string("default"),
            };
            o.set("postValue", extra);
            Ok(Value::Array(PhpArray::new()))
        }),
    ],
    init: no_init,
};

/// `ComponentC`.
pub static COMPONENT_C: Spec = Spec {
    class: LazyLock::new(|| {
        let attribute = AsTwigComponent::named("component_c");
        ComponentClass::new(
            component("ComponentC")
                .property(public("propA"))
                .property(public("propB"))
                .property(public("propC"))
                .method(
                    MethodInfo::new("mount")
                        .parameter(ParameterInfo::new("propA"))
                        .parameter(ParameterInfo::new("propB").optional(Value::Null))
                        .parameter(ParameterInfo::new("propC").optional(string("default"))),
                ),
        )
        .with_as_twig_component(attribute)
    }),
    bodies: &[("mount", |o, a| {
        o.set("propA", arg(a, 0));
        o.set("propB", arg(a, 1));
        o.set("propC", arg(a, 2));
        Ok(Value::Null)
    })],
    init: no_init,
};

/// `ComputedComponent`.
pub static COMPUTED_COMPONENT: Spec = Spec {
    class: LazyLock::new(|| {
        let attribute = AsTwigComponent::named("computed_component");
        ComponentClass::new(
            component("ComputedComponent")
                .property(public("prop").default_value(string("value")))
                .property(private("count").default_value(Value::Int(0)))
                .method(MethodInfo::new("getCount")),
        )
        .with_as_twig_component(attribute)
    }),
    bodies: &[("getCount", |o, _| {
        let count = match o.get("count") {
            Value::Int(count) => count + 1,
            _ => 1,
        };
        o.set("count", Value::Int(count));
        Ok(Value::Int(count))
    })],
    init: no_init,
};

/// A class of `NS` with one public property.
fn with_property(name: &str, attribute: AsTwigComponent, property: PropertyInfo) -> ComponentClass {
    ComponentClass::new(component(name).property(property)).with_as_twig_component(attribute)
}

/// `Conflict`.
pub static CONFLICT: Spec = Spec {
    class: LazyLock::new(|| {
        with_property(
            "Conflict",
            AsTwigComponent::default(),
            public("name").typed("string"),
        )
    }),
    bodies: &[],
    init: no_init,
};

/// `NullableConflict`.
pub static NULLABLE_CONFLICT: Spec = Spec {
    class: LazyLock::new(|| {
        with_property(
            "NullableConflict",
            AsTwigComponent::default(),
            public("name").typed("?string").default_value(Value::Null),
        )
    }),
    bodies: &[],
    init: no_init,
};

/// `WithAttributes`.
pub static WITH_ATTRIBUTES: Spec = Spec {
    class: LazyLock::new(|| {
        with_property(
            "WithAttributes",
            AsTwigComponent::named("with_attributes"),
            public("prop").typed("string"),
        )
    }),
    bodies: &[],
    init: no_init,
};

/// `NoPublicProps`.
pub static NO_PUBLIC_PROPS: Spec = Spec {
    class: LazyLock::new(|| {
        with_property(
            "NoPublicProps",
            AsTwigComponent::named("no_public_props").expose_public_props(false),
            public("prop1").default_value(string("value")),
        )
    }),
    bodies: &[],
    init: no_init,
};

/// `UnionTypeProps`.
pub static UNION_TYPE_PROPS: Spec = Spec {
    class: LazyLock::new(|| {
        with_property(
            "UnionTypeProps",
            AsTwigComponent::named("union_type_props").expose_public_props(true),
            public("prop1").typed("string|bool"),
        )
    }),
    bodies: &[],
    init: no_init,
};

/// `FlashMessage`.
pub static FLASH_MESSAGE: Spec = Spec {
    class: LazyLock::new(|| {
        with_property(
            "FlashMessage",
            AsTwigComponent::default(),
            public("message").typed("string").default_value(string("")),
        )
    }),
    bodies: &[],
    init: no_init,
};

/// `NullableClassProps`.
pub static NULLABLE_CLASS_PROPS: Spec = Spec {
    class: LazyLock::new(|| {
        let attribute = AsTwigComponent::default();
        ComponentClass::new(
            component("NullableClassProps")
                .property(
                    public("property")
                        .typed("?string")
                        .default_value(string("default")),
                )
                .property(
                    public("mounted")
                        .typed("?string")
                        .default_value(Value::Null),
                )
                .method(
                    MethodInfo::new("mount").parameter(
                        ParameterInfo::new("mounted")
                            .typed("?string")
                            .optional(string("default")),
                    ),
                ),
        )
        .with_as_twig_component(attribute)
    }),
    bodies: &[("mount", |o, a| {
        o.set("mounted", arg(a, 0));
        Ok(Value::Null)
    })],
    init: no_init,
};

/// `Table`.
pub static TABLE: Spec = Spec {
    class: LazyLock::new(|| {
        let attribute = AsTwigComponent::named("table");
        ComponentClass::new(
            component("Table")
                .property(
                    public("caption")
                        .typed("?string")
                        .default_value(Value::Null),
                )
                .property(public("headers").typed("array"))
                .property(public("data").typed("array")),
        )
        .with_as_twig_component(attribute)
    }),
    bodies: &[],
    init: no_init,
};

/// A class of `NS` with a public property and `someFunction()`.
fn with_some_function(name: &str, property: PropertyInfo) -> ComponentClass {
    let attribute = AsTwigComponent::default();
    ComponentClass::new(
        component(name)
            .property(property)
            .method(MethodInfo::new("someFunction").returns("string")),
    )
    .with_as_twig_component(attribute)
}

/// `GenericElement`.
pub static GENERIC_ELEMENT: Spec = Spec {
    class: LazyLock::new(|| {
        let mut class = with_some_function("GenericElement", public("element").typed("string"));
        class.info = class.info.property(
            public("id")
                .typed("string")
                .default_value(string("symfonyIsAwesome")),
        );
        class
    }),
    bodies: &[("someFunction", |_, _| Ok(string("calling GenericElement")))],
    init: no_init,
};

/// `DivComponent5`.
pub static DIV_COMPONENT5: Spec = Spec {
    class: LazyLock::new(|| {
        with_some_function(
            "DivComponent5",
            public("divComponentName")
                .typed("string")
                .default_value(string("foo")),
        )
    }),
    bodies: &[("someFunction", |_, _| Ok(string("calling DivComponent")))],
    init: no_init,
};

/// `DivComponentWrapper3`.
pub static DIV_COMPONENT_WRAPPER3: Spec = Spec {
    class: LazyLock::new(|| {
        with_some_function(
            "DivComponentWrapper3",
            public("divComponentWrapperName")
                .typed("string")
                .default_value(string("bar")),
        )
    }),
    bodies: &[("someFunction", |_, _| {
        Ok(string("calling DivComponentWrapper"))
    })],
    init: no_init,
};

/// `MethodTemplateComponent`.
pub static METHOD_TEMPLATE_COMPONENT: Spec = Spec {
    class: LazyLock::new(|| {
        let attribute = AsTwigComponent::named("method_template_component")
            .template_from_method("getDynamicTemplate");
        ComponentClass::new(
            component("MethodTemplateComponent")
                .property(
                    public("type")
                        .typed("string")
                        .default_value(string("default")),
                )
                .method(MethodInfo::new("getDynamicTemplate").returns("string")),
        )
        .with_as_twig_component(attribute)
    }),
    bodies: &[("getDynamicTemplate", |o, _| {
        let mut template = b"components/dynamic_".to_vec();
        template.extend_from_slice(o.get("type").to_php_string().unwrap_or_default().as_bytes());
        template.extend_from_slice(b".html.twig");
        Ok(Value::String(template.into()))
    })],
    init: no_init,
};

/// `WithExposedVariables`.
pub static WITH_EXPOSED_VARIABLES: Spec = Spec {
    class: LazyLock::new(|| {
        let attribute = AsTwigComponent::named("with_exposed_variables");
        ComponentClass::new(
            component("WithExposedVariables")
                .property(
                    private("prop1")
                        .typed("string")
                        .default_value(string("prop1 value")),
                )
                .property(
                    private("prop2")
                        .typed("string")
                        .default_value(string("prop2 value")),
                )
                .property(
                    private("prop3")
                        .typed("string")
                        .default_value(string("prop3 value")),
                )
                .method(MethodInfo::new("getProp1").returns("string"))
                .method(MethodInfo::new("getProp2").returns("string"))
                .method(MethodInfo::new("customGetter").returns("string"))
                .method(MethodInfo::new("getMethod1").returns("string"))
                .method(MethodInfo::new("method2").returns("string"))
                .method(MethodInfo::new("customMethod").returns("string")),
        )
        .with_as_twig_component(attribute)
        .expose_property("prop1", ExposeInTemplate::new())
        .expose_property("prop2", ExposeInTemplate::named("customProp2"))
        .expose_property(
            "prop3",
            ExposeInTemplate::named("customProp3").with_getter("customGetter()"),
        )
        .expose_method("getMethod1", ExposeInTemplate::new())
        .expose_method("method2", ExposeInTemplate::new())
        .expose_method("customMethod", ExposeInTemplate::named("customPropMethod"))
    }),
    bodies: &[
        ("getProp1", |o, _| Ok(o.get("prop1"))),
        ("getProp2", |o, _| Ok(o.get("prop2"))),
        ("customGetter", |o, _| Ok(o.get("prop3"))),
        ("getMethod1", |_, _| Ok(string("method1 value"))),
        ("method2", |_, _| Ok(string("method2 value"))),
        ("customMethod", |_, _| Ok(string("customMethod value"))),
    ],
    init: no_init,
};

/// `WithExposedTraitParent` (`use HasExposedVariablesTrait`).
fn with_exposed_trait_parent() -> ComponentClass {
    let attribute = AsTwigComponent::default();
    ComponentClass::new(
        component("WithExposedTraitParent")
            .property(
                private("traitExposedProp")
                    .typed("string")
                    .default_value(string("trait-value")),
            )
            .method(MethodInfo::new("getExposedValue").returns("string")),
    )
    .with_as_twig_component(attribute)
    .expose_property(
        "traitExposedProp",
        ExposeInTemplate::named("exposed_from_trait").with_getter("getExposedValue()"),
    )
}

/// `WithExposedTraitParent`.
pub static WITH_EXPOSED_TRAIT_PARENT: Spec = Spec {
    class: LazyLock::new(with_exposed_trait_parent),
    bodies: &[("getExposedValue", |o, _| Ok(o.get("traitExposedProp")))],
    init: no_init,
};

/// `WithExposedTraitChild`.
pub static WITH_EXPOSED_TRAIT_CHILD: Spec = Spec {
    class: LazyLock::new(|| {
        let parent = with_exposed_trait_parent();
        let attribute = AsTwigComponent::default();
        let mut class =
            ComponentClass::new(component("WithExposedTraitChild").extends(&parent.info))
                .with_as_twig_component(attribute);
        class.exposed_properties = parent.exposed_properties;
        class
    }),
    bodies: &[("getExposedValue", |o, _| Ok(o.get("traitExposedProp")))],
    init: no_init,
};

/// `FailingExposedVariable`.
pub static FAILING_EXPOSED_VARIABLE: Spec = Spec {
    class: LazyLock::new(|| {
        ComponentClass::new(
            component("FailingExposedVariable")
                .method(MethodInfo::new("getValue").returns("string")),
        )
        .with_as_twig_component(AsTwigComponent::named("failing_exposed_variable"))
        .expose_method("getValue", ExposeInTemplate::new())
    }),
    bodies: &[("getValue", |_, _| {
        Err(Thrown::new(
            "RuntimeException",
            "Cannot expose the value.",
            0,
        ))
    })],
    init: no_init,
};

/// `ObjectDefaultMount`: `mount(object $fresh = new \stdClass())`.
pub static OBJECT_DEFAULT_MOUNT: Spec = Spec {
    class: LazyLock::new(|| {
        ComponentClass::new(
            component("ObjectDefaultMount")
                .property(public("fresh").typed("?object").default_value(Value::Null))
                .method(
                    MethodInfo::new("mount").parameter(
                        ParameterInfo::new("fresh")
                            .typed("object")
                            .optional(StdClass::object(PhpArray::new())),
                    ),
                ),
        )
        .with_as_twig_component(AsTwigComponent::named("object_default_mount"))
    }),
    bodies: &[("mount", |o, a| {
        let fresh = a
            .first()
            .cloned()
            .unwrap_or_else(|| StdClass::object(PhpArray::new()));
        o.set("fresh", fresh);
        Ok(Value::Null)
    })],
    init: no_init,
};

/// Every fixture class the kernel loads, in the order of the files
/// (`->load(__NAMESPACE__.'\\', __DIR__)`).
pub static ALL: &[&Spec] = &[
    &ACME_OTHER_COMPONENT,
    &ACME_ROOT_COMPONENT,
    &BASIC_COMPONENT,
    &COMPONENT_A,
    &COMPONENT_B,
    &COMPONENT_C,
    &COMPUTED_COMPONENT,
    &CONFLICT,
    &CUSTOM_ATTRIBUTES,
    &DEFAULT_TEMPLATE_COMPONENT,
    &DIV_COMPONENT,
    &DIV_COMPONENT1,
    &DIV_COMPONENT2,
    &DIV_COMPONENT3,
    &DIV_COMPONENT4,
    &DIV_COMPONENT5,
    &DIV_COMPONENT6,
    &DIV_COMPONENT_NO_PASS,
    &DIV_COMPONENT_WRAPPER,
    &DIV_COMPONENT_WRAPPER2,
    &DIV_COMPONENT_WRAPPER3,
    &DYNAMIC_NAME_COMPONENT1,
    &DYNAMIC_NAME_COMPONENT2,
    &FAILING_EXPOSED_VARIABLE,
    &FLASH_MESSAGE,
    &FOO_BAR_BAZ,
    &GENERIC_ELEMENT,
    &METHOD_TEMPLATE_COMPONENT,
    &MISSING_METHOD_COMPONENT,
    &NAMESPACED_COMPONENT,
    &NO_PUBLIC_PROPS,
    &NULLABLE_CLASS_PROPS,
    &NULLABLE_CONFLICT,
    &OBJECT_DEFAULT_MOUNT,
    &STRING_TEMPLATE_COMPONENT,
    &COMPONENT_IN_SUB_DIRECTORY,
    &TABLE,
    &UNION_TYPE_PROPS,
    &WITH_ATTRIBUTES,
    &WITH_EXPOSED_TRAIT_CHILD,
    &WITH_EXPOSED_TRAIT_PARENT,
    &WITH_EXPOSED_VARIABLES,
    &WITH_SLOTS,
];

/// The fixture class of this name.
pub fn by_class(class: &str) -> Option<&'static Spec> {
    ALL.iter().copied().find(|s| s.class.info.name == class)
}
