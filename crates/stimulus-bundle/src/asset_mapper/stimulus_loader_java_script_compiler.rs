//! Port of `Symfony\UX\StimulusBundle\AssetMapper\StimulusLoaderJavaScriptCompiler`
//! (internal): compiles the bundle's `controllers.js` to import the
//! controllers.
//!
//! The bundle's assets are this crate's `assets/dist` (upstream's built
//! JavaScript, kept as is). The `AssetDependency` branches are for
//! symfony/asset-mapper 6.3, which this port does not target.
//!
//! Upstream: symfony/stimulus-bundle src/AssetMapper/StimulusLoaderJavaScriptCompiler.php

#[expect(
    clippy::disallowed_types,
    reason = "symfony-asset-mapper shares assets and services as Arc, as PHP shares objects"
)]
use std::sync::Arc;

use php_value::json::{JsonFlags, encode_string};
use php_value::path::dirname;
use symfony_asset_mapper::compiler::AssetCompilerInterface;
use symfony_asset_mapper::{AssetMapperInterface, Class, MappedAsset};
use symfony_filesystem::Path;
use symfony_finder::fs;

use super::controllers_map_generator::ControllersMapInterface;

/// `realpath(__DIR__.'/../../assets/dist/controllers.js')`.
const CONTROLLERS_JS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/dist/controllers.js");

/// `StimulusLoaderJavaScriptCompiler`.
#[expect(
    clippy::disallowed_types,
    reason = "symfony-asset-mapper shares assets and services as Arc, as PHP shares objects"
)]
pub struct StimulusLoaderJavaScriptCompiler {
    controllers_map_generator: Arc<dyn ControllersMapInterface>,
    is_debug: bool,
}

impl StimulusLoaderJavaScriptCompiler {
    /// `new StimulusLoaderJavaScriptCompiler($controllersMapGenerator,
    /// $isDebug)`.
    #[expect(
        clippy::disallowed_types,
        reason = "symfony-asset-mapper shares assets and services as Arc, as PHP shares objects"
    )]
    pub fn new(
        controllers_map_generator: Arc<dyn ControllersMapInterface>,
        is_debug: bool,
    ) -> Self {
        Self {
            controllers_map_generator,
            is_debug,
        }
    }
}

/// `json_encode($path, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES)`.
fn json_path(path: &[u8]) -> symfony_asset_mapper::Result<String> {
    let flags = JsonFlags {
        unescaped_slashes: true,
        ..JsonFlags::default()
    };
    encode_string(path, flags).ok_or_else(|| {
        symfony_asset_mapper::Error::new(
            Class::Json,
            "Malformed UTF-8 characters, possibly incorrectly encoded",
        )
    })
}

impl AssetCompilerInterface for StimulusLoaderJavaScriptCompiler {
    fn supports(&self, asset: &MappedAsset) -> bool {
        let controllers_js = fs::realpath(CONTROLLERS_JS.as_bytes());
        asset
            .source_path()
            .is_ok_and(|source| controllers_js.as_deref() == Some(source))
    }

    #[expect(
        clippy::disallowed_types,
        reason = "symfony-asset-mapper shares assets and services as Arc, as PHP shares objects"
    )]
    fn compile(
        &self,
        _content: &[u8],
        asset: &MappedAsset,
        _asset_mapper: &dyn AssetMapperInterface,
    ) -> symfony_asset_mapper::Result<Vec<u8>> {
        let mut import_lines: Vec<String> = Vec::new();
        let mut eager_controller_parts: Vec<String> = Vec::new();
        let mut lazy_controllers: Vec<String> = Vec::new();

        // add file dependencies so the cache rebuilds
        asset.add_file_dependency(self.controllers_map_generator.get_controllers_json_path());
        for controller_dir in self.controllers_map_generator.get_controller_paths() {
            asset.add_file_dependency(controller_dir);
        }

        let loader_dir = dirname(asset.source_path()?);
        for (name, mapped_controller_asset) in
            self.controllers_map_generator.get_controllers_map()?
        {
            let relative_import_path =
                Path::make_relative(mapped_controller_asset.asset.source_path()?, &loader_dir)?;
            let relative_import_path = json_path(&relative_import_path)?;

            // the controllers' contents ("stimulusFetch: 'lazy'") change
            // this file's contents
            asset.add_dependency(Arc::clone(&mapped_controller_asset.asset));

            let mut auto_import_paths = Vec::new();
            for auto_import in &mapped_controller_asset.auto_imports {
                if auto_import.is_bare_import {
                    auto_import_paths.push(json_path(&auto_import.path)?);
                } else {
                    auto_import_paths.push(json_path(&Path::make_relative(
                        &auto_import.path,
                        &loader_dir,
                    )?)?);
                }
            }

            let name_text = String::from_utf8_lossy(&name);
            if mapped_controller_asset.is_lazy {
                // json_encode($name): false (printed as "") for invalid UTF-8
                let json_name = encode_string(&name, JsonFlags::default()).unwrap_or_default();
                if mapped_controller_asset.auto_imports.is_empty() {
                    lazy_controllers
                        .push(format!("{json_name}: () => import({relative_import_path})"));
                } else {
                    // import $relativeImportPath and also the auto-imports
                    // and use a Promise.all() to wait for all of them
                    let imports: Vec<String> = auto_import_paths
                        .iter()
                        .map(|path| format!("import({path})"))
                        .collect();
                    lazy_controllers.push(format!(
                        "{json_name}: () => Promise.all([import({relative_import_path}), {}]).then((ret) => ret[0])",
                        imports.join(", ")
                    ));
                }

                continue;
            }

            let controller_name_for_variable =
                format!("controller_{}", eager_controller_parts.len());

            import_lines.push(format!(
                "import {controller_name_for_variable} from {relative_import_path};"
            ));
            for auto_import_relative_path in &auto_import_paths {
                import_lines.push(format!("import {auto_import_relative_path};"));
            }
            eager_controller_parts.push(format!("\"{name_text}\": {controller_name_for_variable}"));
        }

        let import_code = import_lines.join("\n");
        let eager_controllers_json = format!("{{{}}}", eager_controller_parts.join(", "));
        let lazy_controllers_expression = format!("{{{}}}", lazy_controllers.join(", "));

        let is_debug_string = if self.is_debug { "true" } else { "false" };

        Ok(format!(
            "{import_code}\nexport const eagerControllers = {eager_controllers_json};\nexport const lazyControllers = {lazy_controllers_expression};\nexport const isApplicationDebug = {is_debug_string};"
        )
        .into_bytes())
    }
}
