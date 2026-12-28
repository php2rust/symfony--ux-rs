//! Port of config/services.php: the registries, the renderer, the Twig
//! extension and runtime, the finders, the cache warmers, the Iconify
//! client and the commands.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-icons config/services.php

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, inline_service, service, tagged_iterator,
};

/// The classes the services use.
const IMPORT_ICON_COMMAND: &str = "Symfony\\UX\\Icons\\Command\\ImportIconCommand";
const LOCK_ICONS_COMMAND: &str = "Symfony\\UX\\Icons\\Command\\LockIconsCommand";
const SEARCH_ICON_COMMAND: &str = "Symfony\\UX\\Icons\\Command\\SearchIconCommand";
const WARM_CACHE_COMMAND: &str = "Symfony\\UX\\Icons\\Command\\WarmCacheCommand";
const CHAIN_ICON_FINDER: &str = "Symfony\\UX\\Icons\\Finder\\ChainIconFinder";
const TEMPLATE_ICON_FINDER: &str = "Symfony\\UX\\Icons\\Finder\\TemplateIconFinder";
const ICON_CACHE_WARMER: &str = "Symfony\\UX\\Icons\\IconCacheWarmer";
const ICON_FACTORY: &str = "Symfony\\UX\\Icons\\IconFactory";
const ICONIFY: &str = "Symfony\\UX\\Icons\\Iconify";
const ICON_RENDERER: &str = "Symfony\\UX\\Icons\\IconRenderer";
const ICON_RENDERER_INTERFACE: &str = "Symfony\\UX\\Icons\\IconRendererInterface";
const AUTO_LOCK_ICON_REGISTRY: &str = "Symfony\\UX\\Icons\\Registry\\AutoLockIconRegistry";
const CACHE_ICON_REGISTRY: &str = "Symfony\\UX\\Icons\\Registry\\CacheIconRegistry";
const CHAIN_ICON_REGISTRY: &str = "Symfony\\UX\\Icons\\Registry\\ChainIconRegistry";
const ICONIFY_ON_DEMAND_REGISTRY: &str = "Symfony\\UX\\Icons\\Registry\\IconifyOnDemandRegistry";
const LOCAL_SVG_ICON_REGISTRY: &str = "Symfony\\UX\\Icons\\Registry\\LocalSvgIconRegistry";
const UX_ICON_EXTENSION: &str = "Symfony\\UX\\Icons\\Twig\\UXIconExtension";
const UX_ICON_RUNTIME: &str = "Symfony\\UX\\Icons\\Twig\\UXIconRuntime";

/// `['method' => 'reset']`.
fn reset() -> PhpArray {
    php_array!["method" => "reset"]
}

/// `return static function (ContainerConfigurator $container): void { ... }`.
#[expect(
    clippy::too_many_lines,
    reason = "one upstream service file, kept in its order"
)]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;

    services
        .set(Some(".ux_icons.cache"), None)?
        .parent("cache.system")?
        .private()?
        .tag("cache.pool", PhpArray::new())?;

    services
        .set(
            Some(".ux_icons.cache_icon_registry"),
            Some(CACHE_ICON_REGISTRY),
        )?
        .args(php_array![
            service(".ux_icons.chain_registry"),
            service(".ux_icons.cache"),
        ])?
        .tag("kernel.reset", reset())?;

    services.set(Some(".ux_icons.icon_factory"), Some(ICON_FACTORY))?;

    services
        .set(
            Some(".ux_icons.local_svg_icon_registry"),
            Some(LOCAL_SVG_ICON_REGISTRY),
        )?
        .args(php_array![
            service(".ux_icons.icon_factory"),
            abstract_arg("icon_dir"),
        ])?
        .tag("ux_icons.registry", php_array!["priority" => 10])?;

    services
        .set(Some(".ux_icons.chain_registry"), Some(CHAIN_ICON_REGISTRY))?
        .args(php_array![tagged_iterator(
            "ux_icons.registry",
            None,
            PhpArray::new(),
            true
        )])?;

    services.alias(".ux_icons.icon_registry", ".ux_icons.cache_icon_registry")?;

    services
        .set(
            Some(".ux_icons.twig_icon_extension"),
            Some(UX_ICON_EXTENSION),
        )?
        .tag("twig.extension", PhpArray::new())?;

    services
        .set(Some(".ux_icons.twig_icon_runtime"), Some(UX_ICON_RUNTIME))?
        .args(php_array![
            service(".ux_icons.icon_renderer"),
            abstract_arg("ignore_not_found"),
            service("logger").ignore_on_invalid(),
        ])?
        .tag("twig.runtime", PhpArray::new())?
        .tag(
            "ux.twig_component.twig_renderer",
            php_array!["key" => "ux:icon"],
        )?;

    services
        .set(Some(".ux_icons.icon_renderer"), Some(ICON_RENDERER))?
        .args(php_array![
            service(".ux_icons.icon_registry"),
            abstract_arg("default_icon_attributes"),
            abstract_arg("icon_aliases"),
            abstract_arg("icon_set_attributes"),
            abstract_arg("icon_suffix_attributes"),
        ])?
        .tag("kernel.reset", reset())?;

    services.alias(ICON_RENDERER_INTERFACE, ".ux_icons.icon_renderer")?;

    services
        .set(
            Some(".ux_icons.template_icon_finder"),
            Some(TEMPLATE_ICON_FINDER),
        )?
        .args(php_array![service("twig"), abstract_arg("icon_dir")])?
        .tag("ux_icons.finder", PhpArray::new())?;

    services
        .set(Some(".ux_icons.icon_finder"), Some(CHAIN_ICON_FINDER))?
        .args(php_array![tagged_iterator(
            "ux_icons.finder",
            None,
            PhpArray::new(),
            true
        )])?;

    services
        .set(Some(".ux_icons.cache_warmer"), Some(ICON_CACHE_WARMER))?
        .args(php_array![
            service(".ux_icons.cache_icon_registry"),
            service(".ux_icons.icon_finder"),
            service(".ux_icons.iconify_on_demand_registry").null_on_invalid(),
            service(".ux_icons.local_svg_icon_registry"),
        ])?;

    services
        .set(
            Some(".ux_icons.local_icon_cache_warmer"),
            Some(ICON_CACHE_WARMER),
        )?
        .args(php_array![
            inline_service(Some(CACHE_ICON_REGISTRY)).args(php_array![
                service(".ux_icons.local_svg_icon_registry"),
                service(".ux_icons.cache"),
            ])?,
            service(".ux_icons.icon_finder"),
        ])?
        .tag("kernel.cache_warmer", PhpArray::new())?;

    services
        .set(
            Some(".ux_icons.command.warm_cache"),
            Some(WARM_CACHE_COMMAND),
        )?
        .args(php_array![service(".ux_icons.cache_warmer")])?
        .tag("console.command", PhpArray::new())?;

    services
        .set(Some(".ux_icons.iconify"), Some(ICONIFY))?
        .args(php_array![
            service(".ux_icons.cache"),
            service(".ux_icons.icon_factory"),
            abstract_arg("endpoint"),
            service("http_client").null_on_invalid(),
        ])?;

    services
        .set(
            Some(".ux_icons.iconify_on_demand_registry"),
            Some(ICONIFY_ON_DEMAND_REGISTRY),
        )?
        .args(php_array![service(".ux_icons.iconify")])?
        .tag("ux_icons.registry", php_array!["priority" => -10])?;

    services
        .set(
            Some(".ux_icons.auto_lock_icon_registry"),
            Some(AUTO_LOCK_ICON_REGISTRY),
        )?
        .args(php_array![
            service(".ux_icons.iconify_on_demand_registry"),
            service(".ux_icons.local_svg_icon_registry"),
            service("logger").ignore_on_invalid(),
        ])?;

    services
        .set(Some(".ux_icons.command.import"), Some(IMPORT_ICON_COMMAND))?
        .args(php_array![
            service(".ux_icons.iconify"),
            service(".ux_icons.local_svg_icon_registry"),
        ])?
        .tag("console.command", PhpArray::new())?;

    services
        .set(Some(".ux_icons.command.lock"), Some(LOCK_ICONS_COMMAND))?
        .args(php_array![
            service(".ux_icons.iconify"),
            service(".ux_icons.local_svg_icon_registry"),
            service(".ux_icons.icon_finder"),
        ])?
        .tag("console.command", PhpArray::new())?;

    services
        .set(Some(".ux_icons.command.search"), Some(SEARCH_ICON_COMMAND))?
        .args(php_array![service(".ux_icons.iconify")])?
        .tag("console.command", PhpArray::new())?;

    Ok(())
}
