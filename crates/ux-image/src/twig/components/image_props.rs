//! `ImageProps` (internal): the props of `<twig:ux:image>` and `<twig:ux:picture>`.
//!
//! The component object twig-component mounts: its public properties live in a [`PropertyStore`], its methods are
//! `html()` and the `#[PostMount]` `normalizeStyleAttribute()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-image src/Twig/Components/ImageProps.php

use std::result::Result as StdResult;

use php_value::reflection::{ClassInfo, MethodInfo, ParameterInfo, PropertyInfo, PropertyStore};
use php_value::value::new_object;
use php_value::{PhpArray, PhpObject, Thrown, Value};
use symfony_ux_twig_component::attribute::ComponentClass;
use symfony_ux_twig_component::attribute::post_mount::PostMount;
use symfony_ux_twig_component::component_attributes::{self, ComponentAttributes};
use symfony_ux_twig_component::dependency_injection::service_objects::register_component_class;
use twig::Error;
use twig::markup::Markup;
use twig_html_extra::html_attr::to_thrown;

use super::image::Image;
use super::picture::Picture;
use crate::renderer::image_renderer_interface::SharedImageRenderer;
use crate::renderer::render_options::RenderOptions;
use crate::twig::image_runtime::twig_error;
use crate::twig::{image_markup, render_options_factory};

/// The `#[PostMount]` method.
pub const POST_MOUNT: &str = "normalizeStyleAttribute";

/// The component class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `Image`.
    Image,
    /// `Picture`.
    Picture,
}

impl Kind {
    /// The PHP class name.
    #[must_use]
    pub const fn class(self) -> &'static str {
        match self {
            Self::Image => Image::CLASS,
            Self::Picture => Picture::CLASS,
        }
    }
}

/// The trait's public properties: name, type and default (`None`: no
/// default, the property starts uninitialized).
fn properties() -> [(&'static str, &'static str, Option<Value>); 13] {
    [
        ("src", "string", None),
        ("alt", "string", None),
        ("layout", "string", Some(Value::from("constrained"))),
        ("width", "?int", Some(Value::Null)),
        ("height", "?int", Some(Value::Null)),
        ("fit", "?string", Some(Value::Null)),
        ("format", "?string", Some(Value::Null)),
        ("quality", "?int", Some(Value::Null)),
        ("priority", "bool", Some(Value::Bool(false))),
        ("objectFit", "?string", Some(Value::Null)),
        ("breakpoints", "?array", Some(Value::Null)),
        ("operations", "array", Some(Value::Array(PhpArray::new()))),
        ("preset", "?string", Some(Value::Null)),
    ]
}

/// The class `kind`, as reflection sees it.
#[must_use]
pub fn class_info(kind: Kind) -> ClassInfo {
    let class = kind.class();
    let mut info = ClassInfo::new(class)
        .method(
            MethodInfo::new("__construct").parameter(
                ParameterInfo::new("renderer")
                    .typed("Symfony\\UX\\Image\\Renderer\\ImageRendererInterface"),
            ),
        )
        .method(
            MethodInfo::new("html")
                .parameter(ParameterInfo::new("attributes").typed(component_attributes::CLASS))
                .returns("Twig\\Markup"),
        )
        .method(
            MethodInfo::new(POST_MOUNT)
                .parameter(ParameterInfo::new("attributes").typed("array"))
                .returns("array"),
        );
    for (name, ty, default) in properties() {
        let mut property = PropertyInfo::new(name).typed(ty);
        if let Some(default) = default {
            property = property.default_value(default);
        }
        class.clone_into(&mut property.class);
        info = info.property(property);
    }
    info
}

/// Declares the two components to twig-component, with their
/// `#[PostMount]` method.
pub fn register() {
    for kind in [Kind::Image, Kind::Picture] {
        register_component_class(
            ComponentClass::new(class_info(kind)).post_mount(POST_MOUNT, PostMount { priority: 0 }),
        );
    }
}

/// A mounted `Image` or `Picture`.
#[derive(Debug)]
pub struct ImageProps {
    kind: Kind,
    info: ClassInfo,
    store: PropertyStore,
    renderer: SharedImageRenderer,
}

impl ImageProps {
    /// `new Image($renderer)` or `new Picture($renderer)`.
    #[must_use]
    pub fn new(kind: Kind, renderer: SharedImageRenderer) -> Self {
        let info = class_info(kind);
        Self {
            kind,
            store: PropertyStore::new(&info),
            info,
            renderer,
        }
    }

    /// [`ImageProps::new`] as a PHP object.
    #[must_use]
    pub fn value(kind: Kind, renderer: SharedImageRenderer) -> Value {
        Value::Object(new_object(Self::new(kind, renderer)))
    }

    /// The renderer.
    #[must_use]
    pub fn renderer(&self) -> &SharedImageRenderer {
        &self.renderer
    }

    /// `$this->src` and `$this->alt`.
    ///
    /// # Errors
    ///
    /// PHP's `Error` for a property that was never set.
    pub fn src_alt(&self) -> Result<(String, String), Error> {
        let string = |name: &str| {
            self.store
                .get(name)
                .map(|value| {
                    value
                        .to_php_string()
                        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
                })
                .ok_or_else(|| {
                    Error::exception(
                        "Error",
                        format!(
                            "Typed property {}::${name} must not be accessed before initialization",
                            self.kind.class()
                        ),
                    )
                })
        };
        Ok((string("src")?, string("alt")?))
    }

    /// `renderOptions()`: `RenderOptionsFactory::create(...)` of the props.
    ///
    /// # Errors
    ///
    /// The factory's errors.
    pub fn render_options(&self) -> Result<RenderOptions, Error> {
        let mut options = PhpArray::new();
        for name in render_options_factory::PARAMETERS {
            options.insert(name, self.store.get(name).unwrap_or_default());
        }
        render_options_factory::create_from_array(&options).map_err(|e| twig_error(&e))
    }

    /// `html($attributes)`.
    fn html(&self, attributes: &Value) -> Result<Value, Error> {
        let attributes = attributes
            .as_object()
            .and_then(|object| object.downcast_ref::<ComponentAttributes>())
            .ok_or_else(|| {
                Error::exception(
                    "TypeError",
                    format!(
                        "{}::html(): Argument #1 ($attributes) must be of type {}, {} given",
                        self.kind.class(),
                        component_attributes::CLASS,
                        attributes.debug_type()
                    ),
                )
            })?;
        let html = match self.kind {
            Kind::Image => Image::html(self, attributes)?,
            Kind::Picture => Picture::html(self, attributes)?,
        };
        Ok(Markup::value(html, "UTF-8"))
    }

    /// `normalizeStyleAttribute($attributes)`.
    fn normalize_style_attribute(&self, attributes: &Value) -> Result<Value, Error> {
        match attributes {
            Value::Array(attributes) => Ok(Value::Array(image_markup::normalize_attributes(
                attributes.clone(),
            )?)),
            other => Err(Error::exception(
                "TypeError",
                format!(
                    "{}::{POST_MOUNT}(): Argument #1 ($attributes) must be of type array, {} given",
                    self.kind.class(),
                    other.debug_type()
                ),
            )),
        }
    }
}

impl PhpObject for ImageProps {
    fn class(&self) -> &str {
        self.kind.class()
    }

    fn properties(&self) -> PhpArray {
        self.store.to_array()
    }

    fn methods(&self) -> Vec<String> {
        self.info.methods.iter().map(|m| m.name.clone()).collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<StdResult<Value, Thrown>> {
        let argument = arguments.first().cloned().unwrap_or_default();
        let result = if name.eq_ignore_ascii_case("html") {
            self.html(&argument)
        } else if name.eq_ignore_ascii_case(POST_MOUNT) {
            self.normalize_style_attribute(&argument)
        } else {
            return None;
        };
        Some(result.map_err(|e| to_thrown(&e)))
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&self.info)
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.store)
    }
}
