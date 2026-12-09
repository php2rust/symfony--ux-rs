//! Port of `config/asset_mapper.php`: the listener that warms the icon cache
//! when the assets are compiled.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-icons config/asset_mapper.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names the PHP file as scripts/sources.sh reads it"
)]

use php_value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

/// `WarmIconCacheOnAssetCompileListener::class`.
const WARM_ICON_CACHE_ON_ASSET_COMPILE_LISTENER: &str =
    "Symfony\\UX\\Icons\\EventListener\\WarmIconCacheOnAssetCompileListener";

/// `PreAssetsCompileEvent::class`.
const PRE_ASSETS_COMPILE_EVENT: &str =
    "Symfony\\Component\\AssetMapper\\Event\\PreAssetsCompileEvent";

/// `return static function (ContainerConfigurator $container): void { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    container
        .services()?
        .set(
            Some(".ux_icons.event_listener.warm_icon_cache_on_asset_compile"),
            Some(WARM_ICON_CACHE_ON_ASSET_COMPILE_LISTENER),
        )?
        .args(php_array![service(".ux_icons.cache_warmer")])?
        .tag(
            "kernel.event_listener",
            php_array![
                "event" => PRE_ASSETS_COMPILE_EVENT,
                "method" => "__invoke",
            ],
        )?;

    Ok(())
}
