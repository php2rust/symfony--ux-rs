//! `PreviewImportAliasCompiler`: makes the scripts of a previewed kit
//! import the importmap entries that replace the packages it aliases.
//!
//! Upstream: symfony/ux-toolkit src/Preview/PreviewImportAliasCompiler.php

use std::collections::BTreeMap;

use symfony_asset_mapper::compiler::AssetCompilerInterface;
use symfony_asset_mapper::{AssetMapperInterface, MappedAsset, Result};

use crate::regex;

/// Kit name => importmap package declared by the kit => importmap entry to
/// use instead.
pub type ImportMapAliases = BTreeMap<String, BTreeMap<String, String>>;

/// `KIT_PATH_PATTERN`.
const KIT_PATH_PATTERN: &str = "{^@symfony/ux-toolkit/kits/([^/]+)/.+\\.js$}";
/// `IMPORT_PATTERN`.
const IMPORT_PATTERN: &str = "/(\\bfrom\\s*|\\bimport\\s*\\(?\\s*)(['\"])([^'\"\\n]+)\\2/";

/// `final class PreviewImportAliasCompiler implements
/// AssetCompilerInterface`.
#[derive(Debug, Clone, Default)]
pub struct PreviewImportAliasCompiler {
    import_map_aliases: ImportMapAliases,
}

impl PreviewImportAliasCompiler {
    /// `new PreviewImportAliasCompiler($importMapAliases)`.
    pub const fn new(import_map_aliases: ImportMapAliases) -> Self {
        Self { import_map_aliases }
    }

    fn get_aliases(&self, asset: &MappedAsset) -> Option<&BTreeMap<String, String>> {
        let logical_path = String::from_utf8_lossy(&asset.logical_path);
        let found = regex::first(KIT_PATH_PATTERN, &logical_path)?;
        self.import_map_aliases.get(found.get(1))
    }
}

impl AssetCompilerInterface for PreviewImportAliasCompiler {
    fn supports(&self, asset: &MappedAsset) -> bool {
        self.get_aliases(asset).is_some()
    }

    fn compile(
        &self,
        content: &[u8],
        asset: &MappedAsset,
        _asset_mapper: &dyn AssetMapperInterface,
    ) -> Result<Vec<u8>> {
        let Some(aliases) = self.get_aliases(asset) else {
            return Ok(content.to_vec());
        };

        let content = String::from_utf8_lossy(content);
        Ok(regex::replace_callback(IMPORT_PATTERN, &content, |found| {
            aliases.get(found.get(3)).map_or_else(
                || found.get(0).to_owned(),
                |alias| format!("{}{}{alias}{}", found.get(1), found.get(2), found.get(2)),
            )
        })
        .into_bytes())
    }
}
