//! tests/Kernel: `EmptyAppKernel` (`UxTranslatorBundle`),
//! `FrameworkAppKernel` (and `FrameworkBundle`) and
//! `StableCacheDirAppKernel`, with `AppKernelTrait`'s cache and log
//! directories, on the classes PHP declared when `data/kernel.json` was
//! recorded (`scripts/record.sh translator-kernel`), with the Rust
//! constructors of the classes the kernels' services use.
//!
//! Upstream: symfony/ux-translator tests/Kernel/FrameworkAppKernel.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel API shares bundles and the class registry (Arc), as PHP shares objects"
)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, Once};
use std::{env, fs, process};

use php_value::{Value, php_array};
use serde_json::Value as Json;
use symfony_cache::dependency_injection::register_classes as cache_classes;
use symfony_config::composer;
use symfony_config::loader::LoaderInterface;
use symfony_console_dependency_injection::register_classes as console_classes;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::config::run_time as config_run_time;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{
    BundleClasses, BundleInterface, SERVICES_BUNDLE, ServicesBundle, file_locator,
};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::parameter_bag::container_bag_object;
use symfony_dependency_injection::reference::Reference;
use symfony_dependency_injection::{
    env_var_classes, logger_object, recorded_classes, service_locator, services_resetter,
};
use symfony_event_dispatcher::dependency_injection::register_classes as event_dispatcher_classes;
use symfony_finder::embedded;
use symfony_finder::fs::realpath;
use symfony_framework_bundle::dependency_injection::configuration::Platform;
use symfony_framework_bundle::{
    FrameworkBundle, command, http_services, request_services, secrets, test,
};
use symfony_http_client::dependency_injection::register_classes as http_client_classes;
use symfony_http_kernel::kernel::{AppKernel, Kernel, KernelSubclass};
use symfony_http_kernel::{
    cache_clearer, cache_warmer as kernel_cache_warmer, debug_handlers_listener, log,
};
use symfony_translation::dependency_injection::register_classes as translation_classes;
use symfony_ux_translator::dependency_injection::service_objects::register_classes as translator_classes;
use symfony_ux_translator::ux_translator_bundle::{DIR, UxTranslatorBundle};

use crate::entity_translations::{
    self, ENTITY_METADATA_CACHE_WARMER, ENTITY_METADATA_REGISTRY, ENTITY_TRANSLATIONS_LOADER,
    UNREACHABLE_DATABASE_LOADER,
};

pub static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/kernel.json")).expect("data/kernel.json")
});

/// Where `ROOT` is here: a directory under the system's temporary one.
pub static ROOT: LazyLock<String> = LazyLock::new(|| {
    let dir = env::temp_dir().join(format!("symfony-ux-translator-kernel-{}", process::id()));
    fs::create_dir_all(&dir).expect("root");
    let real = realpath(dir.to_string_lossy().as_bytes()).expect("realpath");
    String::from_utf8_lossy(&real).replace('\\', "/")
});

/// The kernel's project directory when PHP ran it (the package's
/// checkout, the directory of its `composer.json`), which the recording
/// writes as `ROOT/project`. The kernel compiled for [`Use::Compile`]
/// has the same one: the cache pools' namespaces hash it
/// (`cache.prefix.seed`).
pub const PHP_PROJECT_DIR: &str = "/work/upstream/symfony/ux-translator";

/// The test fixtures' translations (`tests/Fixtures/translations`).
const TRANSLATIONS: &[(&str, &[u8])] = &[
    (
        "messages.en.yaml",
        include_bytes!("Fixtures/translations/messages.en.yaml"),
    ),
    (
        "messages.es.yaml",
        include_bytes!("Fixtures/translations/messages.es.yaml"),
    ),
    (
        "messages.fr.yaml",
        include_bytes!("Fixtures/translations/messages.fr.yaml"),
    ),
];

/// The project directory of a booted kernel: `ROOT/project`, a copy of
/// the package's checkout with its `tests/Fixtures/translations`, where
/// the kernel can write (`var/translations`).
pub fn project_dir() -> String {
    static ONCE: Once = Once::new();
    let dir = format!("{}/project", *ROOT);
    ONCE.call_once(|| {
        let translations = format!("{dir}/tests/Fixtures/translations");
        fs::create_dir_all(&translations).expect("translations");
        for (file, contents) in TRANSLATIONS {
            fs::write(format!("{translations}/{file}"), contents).expect("translation");
        }
        let database = format!("{dir}/tests/Fixtures/database_translations");
        fs::create_dir_all(&database).expect("database_translations");
        fs::write(format!("{database}/messages.en.db"), "").expect("translation");
    });
    dir
}

/// The `translator.default_path` of the compiled kernel: the fixtures'
/// translations embedded under the package's `vendor://` directory, as
/// PHP's checkout has them (the recording's `ROOT/project` is not here).
fn embedded_translations() -> String {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        for (file, contents) in TRANSLATIONS {
            embedded::embed(
                &format!("{DIR}/tests/Fixtures/translations/{file}"),
                contents,
            );
        }
    });
    format!("vendor://{DIR}/tests/Fixtures/translations")
}

/// The classes PHP declared, with the Rust constructors of the compiler
/// passes and of the bundles' services; for [`Use::Boot`], also those of
/// the classes the kernel's boot creates.
pub fn classes(r#use: Use) -> ClassRegistry {
    let mut registry = recorded_classes::registry(&DATA["classes"], &ROOT);
    env_var_classes::register_classes(&mut registry);
    service_locator::register_classes(&mut registry);
    event_dispatcher_classes(&mut registry);
    console_classes(&mut registry);
    http_client_classes(&mut registry);
    cache_classes(&mut registry);
    translator_classes(&mut registry);
    if r#use == Use::Compile {
        return registry;
    }
    // The classes the kernel's boot creates (PHP declared them after the
    // recording).
    kernel_cache_warmer::register_classes(&mut registry);
    cache_clearer::register_classes(&mut registry);
    debug_handlers_listener::register_classes(&mut registry);
    log::register_classes(&mut registry);
    logger_object::register_classes(&mut registry);
    services_resetter::register_classes(&mut registry);
    test::register_classes(&mut registry);
    secrets::register_classes(&mut registry);
    http_services::register_classes(&mut registry);
    request_services::register_classes(&mut registry);
    command::register_classes(&mut registry);
    file_locator::register_classes(&mut registry);
    config_run_time::register_classes(&mut registry);
    container_bag_object::register_classes(&mut registry);
    // The translator and its loaders.
    translation_classes(&mut registry);
    registry.adopt_implementations(&symfony_framework_bundle::run_time_classes());
    entity_translations::register_classes(&mut registry);
    registry
}

/// `vendor/composer/installed.php` of the recorded install: the
/// versions, the packages only the root's require-dev reaches, and the
/// vendor directory.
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

/// One of the test kernels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    /// `EmptyAppKernel`.
    Empty,
    /// `FrameworkAppKernel`.
    Framework,
}

impl Which {
    /// The kernel's short class name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Empty => "EmptyAppKernel",
            Self::Framework => "FrameworkAppKernel",
        }
    }

    /// The kernel's class.
    const fn class(self) -> &'static str {
        match self {
            Self::Empty => "Symfony\\UX\\Translator\\Tests\\Kernel\\EmptyAppKernel",
            Self::Framework => "Symfony\\UX\\Translator\\Tests\\Kernel\\FrameworkAppKernel",
        }
    }
}

/// What the kernel is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    /// To boot, as upstream's tests do: `createTmpDir()` gives a new
    /// directory per call
    /// (`sys_get_temp_dir().'/translator_bundle/'.uniqid($type.'_', true)`).
    Boot,
    /// To compare its compiled container with PHP's: on the recorded
    /// classes only, in `ROOT/cache` and `ROOT/logs`.
    Compile,
}

/// `StableCacheDirAppKernel` and the kernels that extend it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StableCacheDir {
    /// `StableCacheDirAppKernel`.
    Plain,
    /// `EntityTranslationsAppKernel`.
    EntityTranslations,
    /// `UnreachableDatabaseAppKernel`.
    UnreachableDatabase,
}

impl StableCacheDir {
    /// The kernel's class.
    const fn class(self) -> &'static str {
        match self {
            Self::Plain => "Symfony\\UX\\Translator\\Tests\\Kernel\\StableCacheDirAppKernel",
            Self::EntityTranslations => {
                "Symfony\\UX\\Translator\\Tests\\Kernel\\EntityTranslationsAppKernel"
            }
            Self::UnreachableDatabase => {
                "Symfony\\UX\\Translator\\Tests\\Kernel\\UnreachableDatabaseAppKernel"
            }
        }
    }
}

/// `class FrameworkAppKernel extends Kernel` and the other test kernels.
pub struct AppKernelSubclass {
    which: Which,
    classes: Arc<ClassRegistry>,
    bundle_classes: BundleClasses,
    r#use: Use,
    /// `StableCacheDirAppKernel`'s `$tmpDir`.
    tmp_dir: Option<(StableCacheDir, String)>,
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
            tmp_dir: None,
        }
    }

    /// `new StableCacheDirAppKernel($tmpDir)`'s subclass.
    pub fn stable_cache_dir(which: StableCacheDir, tmp_dir: &str) -> Self {
        Self {
            tmp_dir: Some((which, tmp_dir.to_owned())),
            ..Self::new(Which::Framework, Use::Boot)
        }
    }

    /// `createTmpDir($type)`, or `StableCacheDirAppKernel`'s
    /// `$this->tmpDir.'/'.$type`.
    fn create_tmp_dir(&self, r#type: &str) -> String {
        static UNIQUE: AtomicUsize = AtomicUsize::new(0);
        if let Some((_, tmp_dir)) = &self.tmp_dir {
            return format!("{tmp_dir}/{type}");
        }
        let dir = match self.r#use {
            Use::Compile => format!("{}/{type}", *ROOT),
            Use::Boot => format!(
                "{}/translator_bundle/{type}_{}",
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
        if let Some((which, _)) = &self.tmp_dir {
            return which.class();
        }
        self.which.class()
    }

    fn register_bundles(&self, _kernel: &AppKernel<Self>) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(match self.which {
            Which::Empty => vec![Arc::new(UxTranslatorBundle::new())],
            Which::Framework => vec![
                Arc::new(FrameworkBundle::new(Platform::default())),
                Arc::new(UxTranslatorBundle::new()),
            ],
        })
    }

    /// PHP finds the package's root (its `composer.json`) from the
    /// kernel's file.
    fn get_project_dir(&self, _kernel: &AppKernel<Self>) -> Result<String> {
        Ok(match self.r#use {
            Use::Compile => PHP_PROJECT_DIR.to_owned(),
            Use::Boot => project_dir(),
        })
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
            Which::Framework => {
                configure_framework(&mut container, self.r#use)?;
                let Some((which, tmp_dir)) = &self.tmp_dir else {
                    return Ok(());
                };
                configure_dump_directory(&mut container, tmp_dir)?;
                configure_database_translations(&mut container, *which)
            }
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
fn configure_framework(container: &mut ContainerBuilder, r#use: Use) -> Result<()> {
    let default_path = match r#use {
        Use::Boot => "%kernel.project_dir%/tests/Fixtures/translations".to_owned(),
        Use::Compile => embedded_translations(),
    };
    container.load_from_extension(
        "framework",
        Some(php_array![
            "secret" => "$ecret",
            "test" => true,
            "default_locale" => "fr",
            "translator" => php_array![
                "fallbacks" => php_array!["en"],
                "default_path" => default_path,
            ],
            "enabled_locales" => php_array!["en", "fr"],
            "http_method_override" => false,
        ]),
    )?;
    Ok(())
}

/// The closure `StableCacheDirAppKernel::registerContainerConfiguration()`
/// adds.
fn configure_dump_directory(container: &mut ContainerBuilder, tmp_dir: &str) -> Result<()> {
    container.load_from_extension(
        "ux_translator",
        Some(php_array!["dump_directory" => dump_dir(tmp_dir)]),
    )?;
    Ok(())
}

/// The closures `EntityTranslationsAppKernel` and
/// `UnreachableDatabaseAppKernel` add.
fn configure_database_translations(
    container: &mut ContainerBuilder,
    which: StableCacheDir,
) -> Result<()> {
    if which == StableCacheDir::Plain {
        return Ok(());
    }

    container.load_from_extension(
        "framework",
        Some(php_array![
            "translator" => php_array![
                "paths" => php_array!["%kernel.project_dir%/tests/Fixtures/database_translations"],
            ],
        ]),
    )?;

    if which == StableCacheDir::UnreachableDatabase {
        container
            .register(
                "unreachable_database_loader",
                Some(UNREACHABLE_DATABASE_LOADER),
            )?
            .add_tag("translation.loader", php_array!["alias" => "db"]);
        return Ok(());
    }

    let registry = || Value::from(Reference::new("entity_metadata_registry"));
    container.register("entity_metadata_registry", Some(ENTITY_METADATA_REGISTRY))?;
    container
        .register(
            "entity_translations_loader",
            Some(ENTITY_TRANSLATIONS_LOADER),
        )?
        .add_argument(registry())
        .add_tag("translation.loader", php_array!["alias" => "db"]);
    container
        .register(
            "entity_metadata_cache_warmer",
            Some(ENTITY_METADATA_CACHE_WARMER),
        )?
        .add_argument(registry())
        .add_tag("kernel.cache_warmer", php_array!["priority" => 1000]);
    Ok(())
}

/// `StableCacheDirAppKernel::getDumpDir()`.
pub fn dump_dir(tmp_dir: &str) -> String {
    format!("{tmp_dir}/translations")
}

/// Held by a test that boots `FrameworkAppKernel`: each boot dumps the
/// translations to the same `%kernel.project_dir%/var/translations`.
pub fn one_at_a_time() -> MutexGuard<'static, ()> {
    static DUMP: Mutex<()> = Mutex::new(());
    // a test that failed holding the lock leaves nothing to undo
    DUMP.clear_poison();
    DUMP.lock().expect("one kernel at a time")
}

/// `new <Which>AppKernel('test', true)`, after [`install()`].
pub fn kernel(which: Which, r#use: Use) -> Arc<AppKernel<AppKernelSubclass>> {
    install();
    Kernel::create("test", true, AppKernelSubclass::new(which, r#use)).unwrap()
}

/// `new StableCacheDirAppKernel($tmpDir, $environment)` (or a kernel that
/// extends it), after [`install()`].
pub fn stable_cache_dir_kernel(
    which: StableCacheDir,
    tmp_dir: &str,
    environment: &str,
) -> Arc<AppKernel<AppKernelSubclass>> {
    install();
    Kernel::create(
        environment,
        true,
        AppKernelSubclass::stable_cache_dir(which, tmp_dir),
    )
    .unwrap()
}
