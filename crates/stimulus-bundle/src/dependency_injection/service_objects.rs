//! The constructors of the bundle's run-time services.
//!
//! A booted container calls them: `stimulus.helper` (a
//! [`StimulusHelperObject`], whose helper escapes with the charset of the
//! `twig` service it is given, read when the helper is used) and `stimulus.twig_extension` (a
//! twig-bridge `ExtensionObject`, so that each thread's environment makes
//! its own extension).
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "twig shares its extensions (Rc); services are shared (Arc)"
)]

use std::rc::Rc;
use std::sync::Arc;

use php_value::{Key, PhpArray, PhpObject, Value};
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind};
use symfony_twig_bridge::service::ExtensionObject;
use twig::extension::Extension;

use crate::helper::stimulus_helper::StimulusHelper;
use crate::twig::stimulus_twig_extension::{EXTENSION, StimulusTwigExtension};

/// `Symfony\UX\StimulusBundle\Helper\StimulusHelper`.
pub const STIMULUS_HELPER: &str = "Symfony\\UX\\StimulusBundle\\Helper\\StimulusHelper";

/// The charset of `new Environment(new ArrayLoader())`.
const DEFAULT_CHARSET: &[u8] = b"UTF-8";

/// The `stimulus.helper` service: the `twig` service it was given. The
/// helper reads the environment's charset when it is used, as the
/// service is made while the `twig` service adds its extensions.
#[derive(Debug)]
pub struct StimulusHelperObject {
    twig: Value,
}

impl PhpObject for StimulusHelperObject {
    fn class(&self) -> &str {
        STIMULUS_HELPER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// The helper of a `stimulus.helper` service value: one that escapes
/// with the charset of its `twig` service (`getCharset()`), or with the
/// default one without an environment.
#[must_use]
pub fn stimulus_helper_of(value: &Value) -> Option<StimulusHelper> {
    let object = value
        .as_object()
        .and_then(|object| object.downcast_ref::<StimulusHelperObject>())?;
    let charset = match &object.twig {
        Value::Object(twig) => twig
            .call_method("getCharset", &[])
            .and_then(Result::ok)
            .and_then(|charset| charset.to_php_string())
            .map_or_else(|| DEFAULT_CHARSET.to_vec(), |c| c.as_bytes().to_vec()),
        _ => DEFAULT_CHARSET.to_vec(),
    };
    Some(StimulusHelper::with_charset(&charset))
}

/// `new StimulusHelper($twig)`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "a class constructor of the container, which can fail"
)]
fn new_stimulus_helper(arguments: &PhpArray) -> DiResult<Value> {
    let twig = arguments.get(&Key::Int(0)).cloned().unwrap_or_default();
    Ok(Value::Object(Arc::new(StimulusHelperObject { twig })))
}

/// `new StimulusTwigExtension($stimulusHelper)`.
fn new_stimulus_twig_extension(arguments: &PhpArray) -> DiResult<Value> {
    let value = arguments.get(&Key::Int(0)).cloned().unwrap_or_default();
    let is_helper = value
        .as_object()
        .is_some_and(|object| object.downcast_ref::<StimulusHelperObject>().is_some());
    if !is_helper {
        return Err(DiError::new(
            ErrorKind::Other("TypeError".to_owned()),
            format!(
                "{EXTENSION}::__construct(): Argument #1 ($stimulusHelper) must be of type {STIMULUS_HELPER}, {} given",
                value.debug_type()
            ),
        ));
    }
    // The helper's environment is the `twig` service that adds the
    // extension: the extension without a helper uses a helper of the
    // environment that renders (the environment is not asked for its
    // charset while it adds its extensions).
    Ok(ExtensionObject::value(EXTENSION, || {
        let extension: Rc<dyn Extension> = Rc::new(StimulusTwigExtension::default());
        Ok(extension)
    }))
}

/// A class constructor.
type Constructor = fn(&PhpArray) -> DiResult<Value>;

/// Declares to `registry` the constructors of the bundle's run-time
/// services.
pub fn register_classes(registry: &mut ClassRegistry) {
    let constructors: [(&str, Constructor); 2] = [
        (STIMULUS_HELPER, new_stimulus_helper),
        (EXTENSION, new_stimulus_twig_extension),
    ];
    for (class, constructor) in constructors {
        let metadata = registry
            .class(class)
            .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
            .with_constructor(constructor);
        registry.add_class(metadata);
    }
}
