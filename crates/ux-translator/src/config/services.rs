//! Port of config/services.php: the cache warmers, the dumper, the
//! parameter extractors and printer, and the warm-cache command.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-translator config/services.php

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service,
};

use crate::cache_warmer::dump_directory_cache_warmer::CLASS as DUMP_DIRECTORY_CACHE_WARMER;
use crate::cache_warmer::translations_cache_warmer::CLASS as TRANSLATIONS_CACHE_WARMER;
use crate::command::warm_cache_command::CLASS as WARM_CACHE_COMMAND;
use crate::message_parameters::extractor::intl_message_parameters_extractor::CLASS as INTL_MESSAGE_PARAMETERS_EXTRACTOR;
use crate::message_parameters::extractor::message_parameters_extractor::CLASS as MESSAGE_PARAMETERS_EXTRACTOR;
use crate::message_parameters::printer::type_script_message_parameters_printer::CLASS as TYPE_SCRIPT_MESSAGE_PARAMETERS_PRINTER;
use crate::translations_dumper::CLASS as TRANSLATIONS_DUMPER;

/// `return static function (ContainerConfigurator $container): void { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;

    services
        .set(
            Some("ux.translator.cache_warmer.translations_cache_warmer"),
            Some(TRANSLATIONS_CACHE_WARMER),
        )?
        .args(php_array![
            service("translator"),
            service("ux.translator.translations_dumper"),
            abstract_arg("dump_directory"),
            abstract_arg("dump_typescript"),
            abstract_arg("included_domains"),
            abstract_arg("excluded_domains"),
            abstract_arg("keys_patterns"),
            param("kernel.default_locale"),
        ])?
        .tag("kernel.cache_warmer", PhpArray::new())?;

    services
        .set(
            Some("ux.translator.cache_warmer.dump_directory_cache_warmer"),
            Some(DUMP_DIRECTORY_CACHE_WARMER),
        )?
        .args(php_array![
            service("filesystem"),
            abstract_arg("dump_directory"),
        ])?
        .tag("kernel.cache_warmer", PhpArray::new())?;

    services
        .set(
            Some("ux.translator.translations_dumper"),
            Some(TRANSLATIONS_DUMPER),
        )?
        .args(php_array![
            service("ux.translator.message_parameters.extractor.message_parameters_extractor"),
            service("ux.translator.message_parameters.extractor.intl_message_parameters_extractor"),
            service(
                "ux.translator.message_parameters.printer.typescript_message_parameters_printer"
            ),
            service("filesystem"),
        ])?;

    services.set(
        Some("ux.translator.message_parameters.extractor.message_parameters_extractor"),
        Some(MESSAGE_PARAMETERS_EXTRACTOR),
    )?;

    services.set(
        Some("ux.translator.message_parameters.extractor.intl_message_parameters_extractor"),
        Some(INTL_MESSAGE_PARAMETERS_EXTRACTOR),
    )?;

    services.set(
        Some("ux.translator.message_parameters.printer.typescript_message_parameters_printer"),
        Some(TYPE_SCRIPT_MESSAGE_PARAMETERS_PRINTER),
    )?;

    services
        .set(
            Some(".ux_translator.command.warm_cache"),
            Some(WARM_CACHE_COMMAND),
        )?
        .args(php_array![
            service("ux.translator.cache_warmer.translations_cache_warmer"),
            param("kernel.cache_dir"),
        ])?
        .tag("console.command", PhpArray::new())?;

    Ok(())
}
