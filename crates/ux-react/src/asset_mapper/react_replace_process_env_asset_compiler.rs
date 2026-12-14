//! Port of `Symfony\UX\React\AssetMapper\ReactReplaceProcessEnvAssetCompiler`:
//! replaces `process.env.NODE_ENV` in the package's
//! `render_controller.js` with `'development'` (debug) or `'production'`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-react src/AssetMapper/ReactReplaceProcessEnvAssetCompiler.php

use symfony_asset_mapper::compiler::AssetCompilerInterface;
use symfony_asset_mapper::{AssetMapperInterface, MappedAsset, Result};
use symfony_finder::fs;

/// `__DIR__.'/../../assets/dist/render_controller.js'`.
const RENDER_CONTROLLER_JS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/dist/render_controller.js"
);

/// `ReactReplaceProcessEnvAssetCompiler::class`.
pub const CLASS: &str = "Symfony\\UX\\React\\AssetMapper\\ReactReplaceProcessEnvAssetCompiler";

/// What the compiler replaces.
const NODE_ENV: &[u8] = b"process.env.NODE_ENV";

/// `class ReactReplaceProcessEnvAssetCompiler implements
/// AssetCompilerInterface`.
#[derive(Debug, Clone, Copy)]
pub struct ReactReplaceProcessEnvAssetCompiler {
    is_debug: bool,
}

impl ReactReplaceProcessEnvAssetCompiler {
    /// `new ReactReplaceProcessEnvAssetCompiler($isDebug)`.
    #[must_use]
    pub const fn new(is_debug: bool) -> Self {
        Self { is_debug }
    }
}

impl AssetCompilerInterface for ReactReplaceProcessEnvAssetCompiler {
    fn supports(&self, asset: &MappedAsset) -> bool {
        let render_controller_js = fs::realpath(RENDER_CONTROLLER_JS.as_bytes());
        asset
            .source_path()
            .is_ok_and(|source| render_controller_js.as_deref() == Some(source))
    }

    fn compile(
        &self,
        content: &[u8],
        _asset: &MappedAsset,
        _asset_mapper: &dyn AssetMapperInterface,
    ) -> Result<Vec<u8>> {
        if !content.windows(NODE_ENV.len()).any(|w| w == NODE_ENV) {
            return Ok(content.to_vec());
        }

        let env: &[u8] = if self.is_debug {
            b"'development'"
        } else {
            b"'production'"
        };
        // str_replace()
        let mut out = Vec::with_capacity(content.len());
        let mut rest = content;
        while let Some(at) = rest.windows(NODE_ENV.len()).position(|w| w == NODE_ENV) {
            out.extend_from_slice(&rest[..at]);
            out.extend_from_slice(env);
            rest = &rest[at + NODE_ENV.len()..];
        }
        out.extend_from_slice(rest);
        Ok(out)
    }
}
