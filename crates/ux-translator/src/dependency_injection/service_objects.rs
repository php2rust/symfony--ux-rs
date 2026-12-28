//! The constructors of the bundle's run-time services (those of
//! `config/services.php`).
//!
//! Each service is a PHP object value that holds its Rust port, with the
//! methods the container and the kernel call on it (`isOptional()` and
//! `warmUp()` of the cache warmer).
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "services are shared (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::value::new_object;
use php_value::{Key, Object, PhpArray, PhpObject, Thrown, Value};
use symfony_console::application::SharedCommand;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind, Result as DiResult};
use symfony_filesystem::Filesystem;
use symfony_http_kernel::cache_warmer::{CACHE_WARMER_INTERFACE, WARMABLE_INTERFACE};
use symfony_translation::dependency_injection::services::translator_bag_of;

use crate::cache_warmer::dump_directory_cache_warmer::{
    CLASS as DUMP_DIRECTORY_CACHE_WARMER, DumpDirectoryCacheWarmer,
};
use crate::cache_warmer::translations_cache_warmer::{
    CLASS as TRANSLATIONS_CACHE_WARMER, TranslationsCacheWarmer, WarmUp,
};
use crate::command::warm_cache_command::{CLASS as WARM_CACHE_COMMAND, WarmCacheCommand};
use crate::error::Error;
use crate::message_parameters::extractor::intl_message_parameters_extractor::{
    CLASS as INTL_MESSAGE_PARAMETERS_EXTRACTOR, IntlMessageParametersExtractor,
};
use crate::message_parameters::extractor::message_parameters_extractor::{
    CLASS as MESSAGE_PARAMETERS_EXTRACTOR, MessageParametersExtractor,
};
use crate::message_parameters::printer::type_script_message_parameters_printer::{
    CLASS as TYPE_SCRIPT_MESSAGE_PARAMETERS_PRINTER, TypeScriptMessageParametersPrinter,
};
use crate::translations_dumper::{CLASS as TRANSLATIONS_DUMPER, DumpOptions, TranslationsDumper};

/// `ExtractorInterface::class`.
const EXTRACTOR_INTERFACE: &str =
    "Symfony\\UX\\Translator\\MessageParameters\\Extractor\\ExtractorInterface";
/// `TranslatorBagInterface::class`.
const TRANSLATOR_BAG_INTERFACE: &str = "Symfony\\Component\\Translation\\TranslatorBagInterface";
/// `Filesystem::class`.
const FILESYSTEM: &str = "Symfony\\Component\\Filesystem\\Filesystem";

/// A service without methods of its own: its class and interfaces.
#[derive(Debug)]
pub struct ServiceObject {
    class: &'static str,
    types: &'static [&'static str],
}

impl PhpObject for ServiceObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        self.types.iter().any(|c| c.eq_ignore_ascii_case(class))
    }
}

/// The `ux.translator.translations_dumper` service.
#[derive(Debug)]
pub struct TranslationsDumperObject(Arc<TranslationsDumper>);

impl PhpObject for TranslationsDumperObject {
    fn class(&self) -> &str {
        TRANSLATIONS_DUMPER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        TRANSLATIONS_DUMPER.eq_ignore_ascii_case(class.trim_start_matches('\\'))
    }
}

/// The `ux.translator.cache_warmer.translations_cache_warmer` service.
#[derive(Debug)]
pub struct TranslationsCacheWarmerObject(Arc<TranslationsCacheWarmer>);

/// The warmer as the command holds it.
struct SharedWarmer(Arc<TranslationsCacheWarmer>);

impl WarmUp for SharedWarmer {
    fn warm_up(&self, cache_dir: &str, build_dir: Option<&str>) -> Result<Vec<String>, Error> {
        self.0.warm_up(cache_dir, build_dir)
    }
}

/// The package's error as a thrown PHP exception.
fn thrown(error: &Error) -> Thrown {
    Thrown::new(error.class.clone(), error.message.clone(), 0)
}

/// `(string) $value`.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

impl PhpObject for TranslationsCacheWarmerObject {
    fn class(&self) -> &str {
        TRANSLATIONS_CACHE_WARMER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [
            TRANSLATIONS_CACHE_WARMER,
            CACHE_WARMER_INTERFACE,
            WARMABLE_INTERFACE,
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        ["isOptional", "warmUp"].map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(match name.to_ascii_lowercase().as_str() {
            "isoptional" => Ok(Value::Bool(TranslationsCacheWarmer::IS_OPTIONAL)),
            "warmup" => {
                let cache_dir = arguments.first().map_or_default(text);
                let build_dir = arguments.get(1).filter(|v| !v.is_null()).map(text);
                self.0
                    .warm_up(&cache_dir, build_dir.as_deref())
                    .map(|files| Value::Array(PhpArray::list(files.into_iter().map(Value::from))))
                    .map_err(|e| thrown(&e))
            }
            _ => return None,
        })
    }
}

/// The argument at `position` or named `name`.
fn argument(arguments: &PhpArray, position: i64, name: &str) -> Option<Value> {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
}

/// A `TypeError` for an argument of the wrong type.
fn type_error(class: &str, position: i64, name: &str, expected: &str, given: &Value) -> DiError {
    DiError::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{class}::__construct(): Argument #{} (${name}) must be of type {expected}, {} given",
            position + 1,
            given.debug_type()
        ),
    )
}

/// An object constructor argument that is an instance of `expected`.
fn object_argument(
    arguments: &PhpArray,
    class: &str,
    position: i64,
    name: &str,
    expected: &str,
) -> DiResult<Object> {
    match argument(arguments, position, name) {
        Some(Value::Object(object))
            if object.instance_of(expected) || object.class().eq_ignore_ascii_case(expected) =>
        {
            Ok(object)
        }
        other => Err(type_error(
            class,
            position,
            name,
            expected,
            &other.unwrap_or_default(),
        )),
    }
}

/// A `list<string>` constructor argument.
fn strings_argument(arguments: &PhpArray, position: i64, name: &str) -> Vec<String> {
    match argument(arguments, position, name) {
        Some(Value::Array(array)) => array.values().map(text).collect(),
        _ => Vec::new(),
    }
}

/// `new TranslationsDumper($messageParametersExtractor,
/// $intlMessageParametersExtractor, $typeScriptMessageParametersPrinter,
/// $filesystem)`: the extractors, the printer and the filesystem have no
/// state, so the dumper makes its own.
fn new_translations_dumper(arguments: &PhpArray) -> DiResult<Value> {
    let checks = [
        (
            0,
            "messageParametersExtractor",
            MESSAGE_PARAMETERS_EXTRACTOR,
        ),
        (
            1,
            "intlMessageParametersExtractor",
            INTL_MESSAGE_PARAMETERS_EXTRACTOR,
        ),
        (
            2,
            "typeScriptMessageParametersPrinter",
            TYPE_SCRIPT_MESSAGE_PARAMETERS_PRINTER,
        ),
        (3, "filesystem", FILESYSTEM),
    ];
    for (position, name, expected) in checks {
        object_argument(arguments, TRANSLATIONS_DUMPER, position, name, expected)?;
    }
    Ok(Value::Object(new_object(TranslationsDumperObject(
        Arc::new(TranslationsDumper::new(
            MessageParametersExtractor,
            IntlMessageParametersExtractor,
            TypeScriptMessageParametersPrinter,
            Filesystem::new(),
        )),
    ))))
}

/// `new TranslationsCacheWarmer($translatorBag, $translationsDumper,
/// $dumpDir, $dumpTypeScript, $includedDomains, $excludedDomains,
/// $keysPatterns, $defaultLocale)`.
fn new_translations_cache_warmer(arguments: &PhpArray) -> DiResult<Value> {
    let translator = object_argument(
        arguments,
        TRANSLATIONS_CACHE_WARMER,
        0,
        "translatorBag",
        TRANSLATOR_BAG_INTERFACE,
    )?;
    let translator_value = Value::Object(translator);
    let translator_bag = translator_bag_of(&translator_value).ok_or_else(|| {
        type_error(
            TRANSLATIONS_CACHE_WARMER,
            0,
            "translatorBag",
            TRANSLATOR_BAG_INTERFACE,
            &translator_value,
        )
    })?;
    let dumper = object_argument(
        arguments,
        TRANSLATIONS_CACHE_WARMER,
        1,
        "translationsDumper",
        TRANSLATIONS_DUMPER,
    )?;
    let dumper = dumper
        .downcast_ref::<TranslationsDumperObject>()
        .map(|d| Arc::clone(&d.0))
        .ok_or_else(|| {
            type_error(
                TRANSLATIONS_CACHE_WARMER,
                1,
                "translationsDumper",
                TRANSLATIONS_DUMPER,
                &Value::Object(dumper.clone()),
            )
        })?;
    let dump_dir = argument(arguments, 2, "dumpDir").map_or_default(|v| text(&v));
    let options = DumpOptions {
        dump_type_script: argument(arguments, 3, "dumpTypeScript").is_some_and(|v| v.is_truthy()),
        included_domains: strings_argument(arguments, 4, "includedDomains"),
        excluded_domains: strings_argument(arguments, 5, "excludedDomains"),
        keys_patterns: strings_argument(arguments, 6, "keysPatterns"),
        default_locale: argument(arguments, 7, "defaultLocale").map_or_default(|v| text(&v)),
    };
    Ok(Value::Object(new_object(TranslationsCacheWarmerObject(
        Arc::new(TranslationsCacheWarmer::new(
            translator_bag,
            dumper,
            dump_dir,
            options,
        )),
    ))))
}

/// The `ux.translator.cache_warmer.dump_directory_cache_warmer` service.
#[derive(Debug)]
struct DumpDirectoryCacheWarmerObject(DumpDirectoryCacheWarmer);

impl PhpObject for DumpDirectoryCacheWarmerObject {
    fn class(&self) -> &str {
        DUMP_DIRECTORY_CACHE_WARMER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [
            DUMP_DIRECTORY_CACHE_WARMER,
            CACHE_WARMER_INTERFACE,
            WARMABLE_INTERFACE,
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        ["isOptional", "warmUp"].map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(match name.to_ascii_lowercase().as_str() {
            "isoptional" => Ok(Value::Bool(DumpDirectoryCacheWarmer::IS_OPTIONAL)),
            "warmup" => self
                .0
                .warm_up()
                .map(|()| Value::Array(PhpArray::new()))
                .map_err(|e| thrown(&e)),
            _ => return None,
        })
    }
}

/// `new DumpDirectoryCacheWarmer($filesystem, $dumpDir)`: the filesystem
/// has no state, so the warmer makes its own.
fn new_dump_directory_cache_warmer(arguments: &PhpArray) -> DiResult<Value> {
    object_argument(
        arguments,
        DUMP_DIRECTORY_CACHE_WARMER,
        0,
        "filesystem",
        FILESYSTEM,
    )?;
    let dump_dir = argument(arguments, 1, "dumpDir").map_or_default(|v| text(&v));
    Ok(Value::Object(new_object(DumpDirectoryCacheWarmerObject(
        DumpDirectoryCacheWarmer::new(Filesystem::new(), dump_dir),
    ))))
}

/// `new WarmCacheCommand($cacheWarmer, $cacheDir)`.
fn new_warm_cache_command(arguments: &PhpArray) -> DiResult<Value> {
    let warmer = object_argument(
        arguments,
        WARM_CACHE_COMMAND,
        0,
        "cacheWarmer",
        TRANSLATIONS_CACHE_WARMER,
    )?;
    let Some(warmer) = warmer
        .downcast_ref::<TranslationsCacheWarmerObject>()
        .map(|w| Arc::clone(&w.0))
    else {
        return Err(type_error(
            WARM_CACHE_COMMAND,
            0,
            "cacheWarmer",
            TRANSLATIONS_CACHE_WARMER,
            &Value::Object(warmer),
        ));
    };
    let cache_dir = argument(arguments, 1, "cacheDir").map_or_default(|v| text(&v));
    let command = WarmCacheCommand::command(Box::new(SharedWarmer(warmer)), cache_dir)
        .map_err(|e| DiError::new(ErrorKind::Other(e.class().to_owned()), e.message()))?;
    Ok(SharedCommand::new(command).to_value())
}

/// A class's Rust constructor.
type Constructor = fn(&PhpArray) -> DiResult<Value>;

/// Gives the package's service classes their Rust constructors (the
/// metadata the registry already has, recorded from PHP, is kept).
pub fn register_classes(registry: &mut ClassRegistry) {
    let constructors: [(&str, Constructor); 7] = [
        (MESSAGE_PARAMETERS_EXTRACTOR, |_| {
            Ok(Value::Object(new_object(ServiceObject {
                class: MESSAGE_PARAMETERS_EXTRACTOR,
                types: &[MESSAGE_PARAMETERS_EXTRACTOR, EXTRACTOR_INTERFACE],
            })))
        }),
        (INTL_MESSAGE_PARAMETERS_EXTRACTOR, |_| {
            Ok(Value::Object(new_object(ServiceObject {
                class: INTL_MESSAGE_PARAMETERS_EXTRACTOR,
                types: &[INTL_MESSAGE_PARAMETERS_EXTRACTOR, EXTRACTOR_INTERFACE],
            })))
        }),
        (TYPE_SCRIPT_MESSAGE_PARAMETERS_PRINTER, |_| {
            Ok(Value::Object(new_object(ServiceObject {
                class: TYPE_SCRIPT_MESSAGE_PARAMETERS_PRINTER,
                types: &[TYPE_SCRIPT_MESSAGE_PARAMETERS_PRINTER],
            })))
        }),
        (TRANSLATIONS_DUMPER, new_translations_dumper),
        (TRANSLATIONS_CACHE_WARMER, new_translations_cache_warmer),
        (DUMP_DIRECTORY_CACHE_WARMER, new_dump_directory_cache_warmer),
        (WARM_CACHE_COMMAND, new_warm_cache_command),
    ];
    for (class, constructor) in constructors {
        let metadata = registry
            .class(class)
            .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
            .with_constructor(constructor);
        registry.add_class(metadata);
    }
}
