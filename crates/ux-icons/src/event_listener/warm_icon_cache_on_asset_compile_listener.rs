//! Port of `Symfony\UX\Icons\EventListener\WarmIconCacheOnAssetCompileListener`.
//!
//! Warms the icon cache when asset-mapper compiles the assets
//! (`PreAssetsCompileEvent`), and says so on the event's output. The
//! listener needs symfony/asset-mapper, as upstream's `class_exists()`
//! check does: it is built with the feature `asset-mapper`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-icons src/EventListener/WarmIconCacheOnAssetCompileListener.php

use symfony_asset_mapper::event::PreAssetsCompileEvent;
use symfony_console::output::output::OutputInterface;

use crate::exception::Error;
use crate::icon_cache_warmer::WarmIcons;

/// `WarmIconCacheOnAssetCompileListener::class`.
pub const CLASS: &str = "Symfony\\UX\\Icons\\EventListener\\WarmIconCacheOnAssetCompileListener";

/// `WarmIconCacheOnAssetCompileListener`.
pub struct WarmIconCacheOnAssetCompileListener<W> {
    warmer: W,
}

impl<W: WarmIcons> WarmIconCacheOnAssetCompileListener<W> {
    /// `new WarmIconCacheOnAssetCompileListener($warmer)`.
    pub const fn new(warmer: W) -> Self {
        Self { warmer }
    }

    /// `__invoke($event)`.
    ///
    /// # Errors
    ///
    /// What the warmer throws, or an output that cannot be written.
    pub fn invoke(&self, event: &mut PreAssetsCompileEvent) -> Result<(), Error> {
        self.invoke_on(event.get_output())
    }

    /// [`Self::invoke`] with the output that `$event->getOutput()` gives.
    ///
    /// # Errors
    ///
    /// What the warmer throws, or an output that cannot be written.
    pub fn invoke_on(&self, output: &mut dyn OutputInterface) -> Result<(), Error> {
        writeln(output, "Warming the icon cache...")?;
        self.warmer.warm(&mut |_, _| {}, &mut |_, _| {})?;
        writeln(output, "Icon cache warmed.")
    }
}

/// `$output->writeln($message)`.
fn writeln(output: &mut dyn OutputInterface, message: &str) -> Result<(), Error> {
    output
        .writeln(message)
        .map_err(|e| Error::Runtime(e.to_string()))
}
