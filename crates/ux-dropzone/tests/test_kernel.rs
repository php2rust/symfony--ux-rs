//! tests/Kernel: `EmptyAppKernel` (`DropzoneBundle`),
//! `FrameworkAppKernel` (and `FrameworkBundle`) and `TwigAppKernel` (and
//! `TwigBundle`), with `AppKernelTrait`'s cache and log directories, on
//! the classes PHP declared when `data/kernel.json` was recorded
//! (`scripts/record.sh dropzone-kernel`), with the Rust constructors of
//! the classes the kernels' services use.
//!
//! Upstream: symfony/ux-dropzone tests/Kernel/TwigAppKernel.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel API shares bundles and the class registry (Arc), as PHP shares objects"
)]

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Once};
use std::{env, fs, process};

use php_value::{Key, Value, php_array};
use serde_json::Value as Json;
use symfony_cache::dependency_injection::register_classes as cache_classes;
use symfony_config::composer;
use symfony_config::loader::LoaderInterface;
use symfony_console_dependency_injection::register_classes as console_classes;
use symfony_dependency_injection::alias::Alias;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::config::run_time as config_run_time;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};
use symfony_dependency_injection::kernel::{
    BundleClasses, BundleInterface, SERVICES_BUNDLE, ServicesBundle, file_locator,
};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::parameter_bag::container_bag_object;
use symfony_dependency_injection::{
    env_var_classes, logger_object, recorded_classes, service_locator, services_resetter,
};
use symfony_event_dispatcher::dependency_injection::register_classes as event_dispatcher_classes;
use symfony_finder::embedded;
use symfony_finder::fs::realpath;
use symfony_form::dependency_injection::register_classes as form_classes;
use symfony_form::dependency_injection::services::form_type_extension_value;
use symfony_form::extension::validator::types::upload_validator_extension::UploadValidatorExtension;
use symfony_framework_bundle::dependency_injection::configuration::Platform;
use symfony_framework_bundle::{FrameworkBundle, command, http_services, secrets, test};
use symfony_http_client::dependency_injection::register_classes as http_client_classes;
use symfony_http_kernel::kernel::{AppKernel, Kernel, KernelSubclass};
use symfony_http_kernel::{
    cache_clearer, cache_warmer as kernel_cache_warmer, debug_handlers_listener, log,
};
use symfony_property_access::dependency_injection::register_classes as property_access_classes;
use symfony_property_info::dependency_injection::register_classes as property_info_classes;
use symfony_translation::dependency_injection::register_classes as translation_classes;
use symfony_translation_contracts::translator_object::TranslatorObject;
use symfony_twig_bridge::service::register_templates;
use symfony_twig_bundle::{TwigBundle, register_classes as twig_bundle_classes};
use symfony_ux_dropzone::dropzone_bundle::{DIR, DropzoneBundle};
use symfony_ux_dropzone::register_classes as dropzone_classes;
use symfony_validator::dependency_injection::register_classes as validator_classes;

use crate::generated::fixtures;

pub static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/kernel.json")).expect("data/kernel.json")
});

/// Where `ROOT` is here: a directory under the system's temporary one.
pub static ROOT: LazyLock<String> = LazyLock::new(|| {
    let dir = env::temp_dir().join(format!("symfony-ux-dropzone-kernel-{}", process::id()));
    fs::create_dir_all(&dir).expect("root");
    let real = realpath(dir.to_string_lossy().as_bytes()).expect("realpath");
    String::from_utf8_lossy(&real).replace('\\', "/")
});

/// The kernel's project directory when PHP ran it (the package's
/// checkout, the directory of its `composer.json`), which the recording
/// writes as `ROOT/project`. The kernel here has the same one: the cache
/// pools' namespaces hash it (`cache.prefix.seed`).
pub const PHP_PROJECT_DIR: &str = "/work/upstream/symfony/ux-dropzone";

/// The classes PHP declared, with the Rust constructors of the compiler
/// passes and of the bundles' services; for [`Use::Boot`], also those of
/// the classes the kernel's boot creates.
pub fn classes(r#use: Use) -> ClassRegistry {
    let mut registry = recorded_classes::registry(&DATA["classes"], &ROOT);
    // For `Use::Compile`, the constructors of the classes PHP declared
    // only: some of these functions also declare classes PHP's install
    // lacks (`Redis` for symfony-cache's `redis` feature, console's
    // `SuggestMissingPackageSubscriber`), which change what the extensions
    // register. The booted kernel needs the classes PHP declared after the
    // recording; it takes only the constructors of the cache's and the
    // console's classes.
    let mut implementations = ClassRegistry::new();
    cache_classes(&mut implementations);
    console_classes(&mut implementations);
    let target = if r#use == Use::Compile {
        &mut implementations
    } else {
        &mut registry
    };
    env_var_classes::register_classes(target);
    service_locator::register_classes(target);
    event_dispatcher_classes(target);
    http_client_classes(target);
    twig_bundle_classes(target);
    dropzone_classes(target);
    registry.adopt_implementations(&implementations);
    if r#use == Use::Compile {
        return registry;
    }
    // The classes the kernel's boot creates (PHP declared them after the
    // recording).
    kernel_cache_warmer::register_classes(&mut registry);
    cache_clearer::register_classes(&mut registry);
    debug_handlers_listener::register_classes(&mut registry);
    log::register_classes(&mut registry);
    test::register_classes(&mut registry);
    secrets::register_classes(&mut registry);
    logger_object::register_classes(&mut registry);
    services_resetter::register_classes(&mut registry);
    // The services of the `twig` service.
    http_services::register_classes(&mut registry);
    command::register_classes(&mut registry);
    file_locator::register_classes(&mut registry);
    config_run_time::register_classes(&mut registry);
    container_bag_object::register_classes(&mut registry);
    // The form services (PHP declares the ones a form needs when it
    // builds and renders the form).
    form_classes(&mut registry);
    // The services of the translator and of the form's validator
    // extension.
    translator_classes(&mut registry);
    validator_classes(&mut registry);
    property_info_classes(&mut registry);
    property_access_classes(&mut registry);
    registry.adopt_implementations(&symfony_framework_bundle::run_time_classes());
    upload_validator_extension(&mut registry);
    form_without_translator(&mut registry);
    form_extension_file(&mut registry);
    registry
}

/// `new UploadValidatorExtension($translator, $translationDomain)`:
/// symfony-rs ports the extension, but registers no constructor for it
/// (its form services refuse a translator).
fn upload_validator_extension(registry: &mut ClassRegistry) {
    let Some(class) = registry.class(UploadValidatorExtension::CLASS) else {
        return;
    };
    let class = ClassMetadata::clone(&class).with_constructor(|arguments| {
        let translator = arguments.get(&Key::Int(0)).cloned().unwrap_or_default();
        let translator = TranslatorObject::of(&translator).ok_or_else(|| {
            Error::new(
                ErrorKind::Other("TypeError".to_owned()),
                format!(
                    "{}::__construct(): Argument #1 ($translator) must be of type Symfony\\Contracts\\Translation\\TranslatorInterface, {} given",
                    UploadValidatorExtension::CLASS,
                    translator.debug_type()
                ),
            )
        })?;
        let domain = arguments
            .get(&Key::Int(1))
            .and_then(Value::to_php_string)
            .map(|domain| domain.to_string_lossy().into_owned());
        Ok(form_type_extension_value(Arc::new(UploadValidatorExtension::new(
            translator, domain,
        ))))
    });
    registry.add_class(class);
}

/// The form classes that take a translator, and its argument's position.
const FORM_TRANSLATOR_ARGUMENTS: [(&str, i64); 7] = [
    (
        "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType",
        1,
    ),
    (
        "Symfony\\Component\\Form\\Extension\\Core\\Type\\FileType",
        0,
    ),
    (
        "Symfony\\Component\\Form\\Extension\\Core\\Type\\ColorType",
        0,
    ),
    (
        "Symfony\\Component\\Form\\Extension\\Core\\Type\\TransformationFailureExtension",
        0,
    ),
    (
        "Symfony\\Component\\Form\\Extension\\Csrf\\Type\\FormTypeCsrfExtension",
        3,
    ),
    (
        "Symfony\\Component\\Form\\Extension\\Validator\\ViolationMapper\\ViolationMapper",
        1,
    ),
    (
        "Symfony\\Component\\Form\\Extension\\Validator\\Type\\FormTypeValidatorExtension",
        3,
    ),
];

/// The form classes of [`FORM_TRANSLATOR_ARGUMENTS`], made with a `null`
/// translator: symfony-rs's form classes refuse one (translation is not
/// ported for them), and this kernel has a translator for the translated
/// messages of the Dropzone fields. They translate only their error messages, whose English
/// texts are the same untranslated (`validators` domain).
fn form_without_translator(registry: &mut ClassRegistry) {
    for (name, position) in FORM_TRANSLATOR_ARGUMENTS {
        let Some(class) = registry.class(name) else {
            continue;
        };
        let Some(constructor) = class.constructor.clone() else {
            continue;
        };
        let class = ClassMetadata::clone(&class).with_constructor(move |arguments| {
            let mut arguments = arguments.clone();
            if arguments.get(&Key::Int(position)).is_some() {
                arguments.insert(position, Value::Null);
            }
            if arguments.get(&Key::from("translator")).is_some() {
                arguments.insert("translator", Value::Null);
            }
            constructor.call(&arguments)
        });
        registry.add_class(class);
    }
}

/// The classes of the translator's services, those of the recorded
/// container: symfony-translation declares the console's `Application`
/// with them, which this install lacks (the extensions would register
/// their commands).
fn translator_classes(registry: &mut ClassRegistry) {
    let mut translation = ClassRegistry::new();
    translation_classes(&mut translation);
    let container = DATA["containers"]["TwigAppKernel"]
        .as_str()
        .expect("container");
    for (index, _) in container.match_indices("Symfony\\Component\\Translation\\") {
        let name = container[index..].split('"').next().unwrap_or_default();
        if let Some(class) = translation.class(name) {
            registry.add_class(ClassMetadata::clone(&class));
        }
    }
}

/// The files of symfony/validator's constraint validators, empty:
/// `validator.php` loads `{validators_dir}/*Validator.php` as services,
/// which globs the directory.
fn validator_files() {
    static ONCE: Once = Once::new();
    ONCE.call_once(write_validator_files);
}

fn write_validator_files() {
    const DIR: &str = "ROOT/vendor/symfony/validator/Constraints/";
    fs::create_dir_all(DIR.replace("ROOT", &ROOT)).expect("validator dir");
    for file in DATA["classes"]
        .as_array()
        .expect("classes")
        .iter()
        .filter_map(|class| class["file"].as_str())
    {
        if let Some(name) = file.strip_prefix(DIR)
            && !name.contains('/')
        {
            fs::write(file.replace("ROOT", &ROOT), b"").expect("validator file");
        }
    }
}

/// `FormExtension` at its `vendor://` path: `TwigBundle` adds the
/// directory of its form themes (`Resources/views/Form`) to the Twig
/// loader, and twig-bridge embeds those themes under `vendor://`.
fn form_extension_file(registry: &mut ClassRegistry) {
    const FORM_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\FormExtension";
    if let Some(class) = registry.class(FORM_EXTENSION) {
        let class = (*class)
            .clone()
            .with_file("vendor://symfony/twig-bridge/Extension/FormExtension.php");
        registry.add_class(class);
    }
}

/// The test kernel's templates (`tests/Kernel/templates`), where its
/// `default_path` (`__DIR__.'/templates'`) is: under the package's
/// embedded directory, with the compiled templates (`build.rs`) for the
/// Twig loader.
const TEMPLATES: &[(&str, &[u8])] = &[
    (
        "dropzone_form.html.twig",
        include_bytes!("Kernel/templates/dropzone_form.html.twig"),
    ),
    (
        "dropzone_container_attr.html.twig",
        include_bytes!("Kernel/templates/dropzone_container_attr.html.twig"),
    ),
    (
        "dropzone_form_preview_item_template.html.twig",
        include_bytes!("Kernel/templates/dropzone_form_preview_item_template.html.twig"),
    ),
    (
        "dropzone_widget.html.twig",
        include_bytes!("Kernel/templates/dropzone_widget.html.twig"),
    ),
    (
        "preview_item_template_theme.html.twig",
        include_bytes!("Kernel/templates/preview_item_template_theme.html.twig"),
    ),
    (
        "form_theme.html.twig",
        include_bytes!("Kernel/templates/form_theme.html.twig"),
    ),
];

/// `__DIR__.'/templates'` of the test kernel.
pub fn default_path() -> String {
    format!("vendor://{DIR}/tests/Kernel/templates")
}

fn templates() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        for (file, contents) in TEMPLATES {
            embedded::embed(&format!("{DIR}/tests/Kernel/templates/{file}"), contents);
        }
        register_templates("ux-dropzone kernel", || fixtures::TEMPLATES);
    });
}

/// `vendor/composer/installed.php` of the recorded install: the
/// versions, and the packages only the root's require-dev reaches.
pub fn install() {
    let versions = recorded_classes::installed_versions(&DATA["versions"]);
    composer::set_installed_versions(versions.iter().map(|(n, v)| (n.as_str(), v.as_deref())));
    let dev = DATA["dev"].as_array().expect("dev");
    composer::set_dev_requirements(dev.iter().filter_map(Json::as_str));
    // The vendor directory of the translator's XLIFF loader.
    let vendor = format!("{}/vendor", *ROOT);
    fs::create_dir_all(format!("{vendor}/composer")).expect("vendor/composer");
    fs::write(format!("{vendor}/composer/installed.json"), "{}").expect("installed.json");
    composer::set_autoloader_vendors([vendor.into_bytes()]);
}

/// `__DIR__.'/translations'` of the test kernel: the crate's, copied to
/// [`PHP_PROJECT_DIR`] (the translator reads files).
fn translations_path() -> String {
    fs::create_dir_all(PHP_PROJECT_DIR).expect("project directory");
    // The kernel's project directory is the real path, too.
    let project = realpath(PHP_PROJECT_DIR.as_bytes()).expect("project directory");
    format!(
        "{}/tests/Kernel/translations",
        String::from_utf8_lossy(&project)
    )
}

/// A translation file without messages.
const EMPTY_XLIFF: &str = r#"<?xml version="1.0"?>
<xliff version="1.2" xmlns="urn:oasis:names:tc:xliff:document:1.2">
    <file source-language="en" target-language="en" datatype="plaintext" original="file.ext">
        <body/>
    </file>
</xliff>
"#;

/// Makes the translation files the translator lists: the test kernel's,
/// and those of symfony/form and symfony/validator in the vendor directory
/// (`Resources/translations`, next to the classes' files). The English
/// ones have their recorded contents, the others no messages (the tests
/// read only the locale `en`).
fn translation_files() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let write = |path: &str, contents: &str| {
            let path = Path::new(path);
            fs::create_dir_all(path.parent().expect("translations")).expect("translations");
            fs::write(path, contents).expect("translation file");
        };
        write(
            &format!("{}/dropzone_test.en.php", translations_path()),
            include_str!("Kernel/translations/dropzone_test.en.php"),
        );
        for (file, contents) in DATA["vendor_translations"]
            .as_object()
            .expect("vendor_translations")
        {
            let contents = contents.as_str().expect("contents");
            write(
                &file.replace("ROOT", &ROOT),
                if contents.is_empty() {
                    EMPTY_XLIFF
                } else {
                    contents
                },
            );
        }
    });
}

/// One of the test kernels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    /// `EmptyAppKernel`.
    Empty,
    /// `FrameworkAppKernel`.
    Framework,
    /// `TwigAppKernel`.
    Twig,
}

impl Which {
    /// The kernel's short class name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Empty => "EmptyAppKernel",
            Self::Framework => "FrameworkAppKernel",
            Self::Twig => "TwigAppKernel",
        }
    }

    /// The kernel's class.
    const fn class(self) -> &'static str {
        match self {
            Self::Empty => "Symfony\\UX\\Dropzone\\Tests\\Kernel\\EmptyAppKernel",
            Self::Framework => "Symfony\\UX\\Dropzone\\Tests\\Kernel\\FrameworkAppKernel",
            Self::Twig => "Symfony\\UX\\Dropzone\\Tests\\Kernel\\TwigAppKernel",
        }
    }
}

/// What the kernel is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    /// To boot, as upstream's tests do: `createTmpDir()` gives a new
    /// directory per call
    /// (`sys_get_temp_dir().'/dropzone_bundle/'.uniqid($type.'_', true)`).
    Boot,
    /// To compare its compiled container with PHP's: on the recorded
    /// classes only, in `ROOT/cache` and `ROOT/logs`.
    Compile,
}

/// `class TwigAppKernel extends Kernel` and the other test kernels.
pub struct AppKernelSubclass {
    which: Which,
    classes: Arc<ClassRegistry>,
    bundle_classes: BundleClasses,
    r#use: Use,
}

impl AppKernelSubclass {
    /// The kernel's subclass, on [`classes()`].
    pub fn new(which: Which, r#use: Use) -> Self {
        let classes = Arc::new(classes(r#use));
        let bundle_classes = FrameworkBundle::installed_component_bundles(
            BundleClasses::new()
                .with(SERVICES_BUNDLE, Vec::new(), || {
                    Arc::new(ServicesBundle::bundle())
                })
                .with(
                    FrameworkBundle::CLASS,
                    FrameworkBundle::required_bundles(),
                    || Arc::new(FrameworkBundle::new(Platform::default())),
                ),
            &classes,
        );
        Self {
            which,
            classes,
            bundle_classes,
            r#use,
        }
    }

    /// `createTmpDir($type)`.
    fn create_tmp_dir(&self, r#type: &str) -> String {
        static UNIQUE: AtomicUsize = AtomicUsize::new(0);
        let dir = match self.r#use {
            Use::Compile => format!("{}/{type}", *ROOT),
            Use::Boot => format!(
                "{}/dropzone_bundle/{type}_{}",
                *ROOT,
                UNIQUE.fetch_add(1, Ordering::SeqCst)
            ),
        };
        fs::create_dir_all(&dir).expect("tmp dir");
        dir
    }
}

impl KernelSubclass for AppKernelSubclass {
    fn class(&self) -> &'static str {
        self.which.class()
    }

    fn register_bundles(&self, _kernel: &AppKernel<Self>) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(match self.which {
            Which::Empty => vec![Arc::new(DropzoneBundle::new())],
            Which::Framework => vec![
                Arc::new(FrameworkBundle::new(Platform::default())),
                Arc::new(DropzoneBundle::new()),
            ],
            Which::Twig => vec![
                Arc::new(FrameworkBundle::new(Platform::default())),
                Arc::new(TwigBundle::new()),
                Arc::new(DropzoneBundle::new()),
            ],
        })
    }

    /// PHP finds the package's root (its `composer.json`) from the
    /// kernel's file.
    fn get_project_dir(&self, _kernel: &AppKernel<Self>) -> Result<String> {
        Ok(PHP_PROJECT_DIR.to_owned())
    }

    fn get_cache_dir(&self, _kernel: &AppKernel<Self>) -> Result<String> {
        Ok(self.create_tmp_dir("cache"))
    }

    fn get_log_dir(&self, _kernel: &AppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(self.create_tmp_dir("logs")))
    }

    /// `$loader->load(static function (ContainerBuilder $container) {
    /// ... })`: the closure, run on the container.
    fn register_container_configuration(
        &self,
        _kernel: &AppKernel<Self>,
        container: &SharedContainer,
        _loader: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        let mut container = container.lock().expect("the container is not poisoned");
        match self.which {
            // registerContainerConfiguration() does nothing.
            Which::Empty => Ok(()),
            Which::Framework => configure_framework(&mut container),
            Which::Twig => configure_twig(&mut container, &translations_path()),
        }
    }

    fn bundle_classes(&self) -> &BundleClasses {
        &self.bundle_classes
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

/// The closure of `FrameworkAppKernel::registerContainerConfiguration()`.
fn configure_framework(container: &mut ContainerBuilder) -> Result<()> {
    container.load_from_extension(
        "framework",
        Some(php_array![
            "secret" => "$ecret",
            "test" => true,
            // self::VERSION_ID >= 70300
            "property_info" => php_array!["with_constructor_extractor" => false],
        ]),
    )?;
    Ok(())
}

/// The closure of `TwigAppKernel::registerContainerConfiguration()`.
fn configure_twig(container: &mut ContainerBuilder, translations: &str) -> Result<()> {
    container.load_from_extension(
        "framework",
        Some(php_array![
            "secret" => "$ecret",
            "test" => true,
            "http_method_override" => false,
            "php_errors" => php_array!["log" => true],
            "translator" => php_array!["default_path" => translations],
            // self::VERSION_ID >= 60200
            "handle_all_throwables" => true,
        ]),
    )?;
    container.load_from_extension(
        "twig",
        Some(php_array![
            "default_path" => default_path(),
            "strict_variables" => true,
            "form_themes" => php_array!["form_theme.html.twig"],
            "debug" => "%kernel.debug%",
        ]),
    )?;

    // create a public alias - FormFactoryInterface is removed otherwise
    container.set_alias(
        "public_form_factory",
        Alias::new(FORM_FACTORY_INTERFACE, true),
    )?;
    Ok(())
}

/// `FormFactoryInterface::class`.
const FORM_FACTORY_INTERFACE: &str = "Symfony\\Component\\Form\\FormFactoryInterface";

/// `new <Which>AppKernel('test', true)`, after [`install()`].
pub fn kernel(which: Which, r#use: Use) -> Arc<AppKernel<AppKernelSubclass>> {
    install();
    templates();
    translation_files();
    validator_files();
    Kernel::create("test", true, AppKernelSubclass::new(which, r#use)).unwrap()
}
