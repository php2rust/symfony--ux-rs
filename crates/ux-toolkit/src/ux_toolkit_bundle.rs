//! Port of `Symfony\UX\Toolkit\UXToolkitBundle`.
//!
//! The bundle's configuration (`ux_toolkit.preview`), its services
//! (`config/services.php`, and `config/preview.php` when the preview is
//! enabled), the `AssetMapper` paths of the previewed kits and
//! `PreviewPass`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-toolkit src/UXToolkitBundle.php

#![expect(
    clippy::disallowed_types,
    reason = "the configuration shares its extension (Arc), as PHP shares objects"
)]

use std::fs;
use std::sync::Arc;

use php_value::path::basename;
use php_value::{Key, PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::{
    ConfigurableInterface, Configuration, DefinitionConfigurator, Processor,
};
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::container_builder::{ContainerBuilder, EnvFormat};
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind};
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::AbstractBundleSubclass;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{
    IgnoreErrors, PhpFile, SharedContainer, from_config_error, lock,
};
use symfony_filesystem::Path;
use symfony_finder::{Finder, embedded};
use symfony_http_kernel::bundle::AbstractBundle;

use crate::config;
use crate::dependency_injection::preview_pass::PreviewPass;
use crate::registry::LocalRegistry;

/// `UXToolkitBundle::class`.
pub const CLASS: &str = "Symfony\\UX\\Toolkit\\UXToolkitBundle";

/// The package's directory under `vendor://`.
pub const DIR: &str = "symfony/ux-toolkit";

/// `$extensionAlias`.
const EXTENSION_ALIAS: &str = "ux_toolkit";

/// `PREVIEW_DIR`.
const PREVIEW_DIR: &str = "var/ux_toolkit/preview";

/// The error of a toolkit call, as the container's.
fn toolkit_error(e: &crate::Error) -> DiError {
    DiError::new(
        ErrorKind::Other(e.class().name().to_owned()),
        e.message().to_owned(),
    )
}

/// The error of a filesystem call, as the container's.
fn filesystem_error(e: &symfony_filesystem::Error) -> DiError {
    toolkit_error(&crate::Error::filesystem(e))
}

/// A string value, as PHP's `(string)`.
fn string_of(value: &Value) -> String {
    value.to_php_string().map_or_else(String::new, |s| {
        String::from_utf8_lossy(s.as_bytes()).into_owned()
    })
}

/// A `\InvalidArgumentException`.
fn invalid_argument(message: String) -> DiError {
    DiError::new(
        ErrorKind::Other("InvalidArgumentException".to_owned()),
        message,
    )
}

/// `class UXToolkitBundle extends AbstractBundle`.
#[derive(Debug, Default, Clone, Copy)]
pub struct UxToolkitBundle;

impl UxToolkitBundle {
    /// `new UXToolkitBundle()`: its `getPath()` is the package's
    /// directory, this crate's (where `templates/` and `kits/` are).
    #[must_use]
    pub fn bundle() -> AbstractBundle<Self> {
        Self::at(env!("CARGO_MANIFEST_DIR"))
    }

    /// `new UXToolkitBundle()` of a package installed at `path` (its
    /// `getPath()`, where `TwigBundle` finds `templates/`).
    #[must_use]
    pub fn at(path: impl Into<String>) -> AbstractBundle<Self> {
        embedded::embed(&format!("{DIR}/src/UXToolkitBundle.php"), b"");
        AbstractBundle::new(CLASS, Self)
            .with_path(path)
            .with_extension_alias(EXTENSION_ALIAS)
    }
}

impl ConfigurableInterface for UxToolkitBundle {
    fn configure(&self, definition: &DefinitionConfigurator) -> Result<(), ConfigError> {
        definition
            .root_node()
            .children()
            .array_node("preview", None)?
            .info("Wires the preview assets of kits into AssetMapper, Tailwind and the importmap.")
            .can_be_enabled(None)?
            .children()
            .array_node("kits", None)?
            .info("The kits to preview: names of kits shipped with the Toolkit, or directories of external kits, absolute or relative to the project directory. Defaults to every kit shipped with the Toolkit.")
            .perform_no_deep_merging()
            .scalar_prototype()?
            .end()
            .end()
            .end()
            .end()
            .end();
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        format!("vendor://{DIR}/src/UXToolkitBundle.php").into_bytes()
    }
}

impl UxToolkitBundle {
    /// `getPreviewConfig($builder)`: `(enabled, kits)`.
    fn get_preview_config(self, builder: &mut ContainerBuilder) -> DiResult<(bool, Vec<String>)> {
        let configuration = Configuration::new(Arc::new(self), None, EXTENSION_ALIAS);

        let configs = Value::Array(PhpArray::list(
            builder
                .get_extension_config(EXTENSION_ALIAS)
                .into_iter()
                .map(Value::Array),
        ));
        let configs = builder.get_parameter_bag().resolve_value(&configs, &[])?;
        let configs = builder.resolve_env_placeholders(configs, &EnvFormat::Resolve, None)?;
        let configs = configs.as_array().cloned().unwrap_or_default();

        let config = Processor::new()
            .process_configuration(&configuration, &configs)
            .map_err(|e| from_config_error(&e))?;
        let preview = config
            .get(&Key::from("preview"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let enabled = preview
            .get(&Key::from("enabled"))
            .is_some_and(Value::is_truthy);
        let kits = preview
            .get(&Key::from("kits"))
            .and_then(Value::as_array)
            .map_or_else(Vec::new, |kits| {
                kits.iter().map(|(_, kit)| string_of(kit)).collect()
            });
        Ok((enabled, kits))
    }

    /// `getNonScriptFilePatterns($kitDir)`: previews only need the
    /// scripts of a kit, so every other file type found in it is kept out
    /// of `AssetMapper`. Glob patterns matching the file names to exclude.
    fn get_non_script_file_patterns(kit_dir: &str) -> DiResult<Vec<String>> {
        let finder_error = |e: &symfony_finder::Error| toolkit_error(&crate::Error::finder(e));
        let mut finder = Finder::new();
        finder.r#in(kit_dir).map_err(|e| finder_error(&e))?.files();
        let mut patterns: Vec<String> = Vec::new();
        for file in finder.get_iterator().map_err(|e| finder_error(&e))? {
            let file = file.map_err(|e| finder_error(&e))?;
            let extension = file.get_extension();
            if extension != b"js" {
                let pattern = if extension.is_empty() {
                    String::from_utf8_lossy(file.get_filename()).into_owned()
                } else {
                    format!("*.{}", String::from_utf8_lossy(extension))
                };
                if !patterns.contains(&pattern) {
                    patterns.push(pattern);
                }
            }
        }
        Ok(patterns)
    }

    /// `resolvePreviewKitDirs($kits, $projectDir)`: kit name => absolute
    /// path of the kit directory, for names of kits shipped with the
    /// Toolkit or directories of external kits.
    fn resolve_preview_kit_dirs(
        kits: &[String],
        project_dir: &str,
    ) -> DiResult<Vec<(String, String)>> {
        let local_kit_names =
            LocalRegistry::get_available_kits_name().map_err(|e| toolkit_error(&e))?;

        let mut kit_dirs: Vec<(String, String)> = Vec::new();
        let kits = if kits.is_empty() {
            &local_kit_names
        } else {
            kits
        };
        for kit in kits {
            let kit_dir = if local_kit_names.contains(kit) {
                let kits_dir = LocalRegistry::get_kits_dir().map_err(|e| toolkit_error(&e))?;
                Path::join(&[kits_dir.as_bytes(), kit.as_bytes()])
                    .map_err(|e| filesystem_error(&e))?
            } else {
                let kit_dir = Path::make_absolute(kit.as_bytes(), project_dir.as_bytes())
                    .map_err(|e| filesystem_error(&e))?;
                let manifest = Path::join(&[kit_dir.as_slice(), b"manifest.json"])
                    .map_err(|e| filesystem_error(&e))?;
                if !fs::metadata(String::from_utf8_lossy(&manifest).as_ref())
                    .is_ok_and(|m| m.is_file())
                {
                    return Err(invalid_argument(format!(
                        "Cannot preview the kit \"{kit}\": it is neither a kit of the Toolkit nor a directory with a \"manifest.json\" file."
                    )));
                }
                let real = fs::canonicalize(String::from_utf8_lossy(&kit_dir).as_ref())
                    .map_or_else(|_| String::new(), |p| p.to_string_lossy().into_owned());
                Path::canonicalize(real.as_bytes()).map_err(|e| filesystem_error(&e))?
            };
            let kit_dir = String::from_utf8_lossy(&kit_dir).into_owned();

            let kit_name = String::from_utf8_lossy(basename(kit_dir.as_bytes())).into_owned();
            if let Some((_, previous)) = kit_dirs.iter().find(|(name, _)| *name == kit_name) {
                return Err(invalid_argument(format!(
                    "Cannot preview the kit \"{kit_name}\" from \"{kit_dir}\": a kit with the same name is already previewed from \"{previous}\"."
                )));
            }

            kit_dirs.push((kit_name, kit_dir));
        }

        Ok(kit_dirs)
    }
}

impl ConfigurableExtensionInterface for UxToolkitBundle {
    /// `prependExtension($container, $builder)`.
    fn prepend_extension(
        &self,
        _configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> DiResult<()> {
        let mut builder = lock(container);
        let (enabled, kits) = self.get_preview_config(&mut builder)?;
        if !enabled {
            return Ok(());
        }

        let project_dir = string_of(&builder.get_parameter("kernel.project_dir")?);
        let kit_dirs = Self::resolve_preview_kit_dirs(&kits, &project_dir)?;
        let mut kit_dirs_parameter = PhpArray::new();
        for (kit_name, kit_dir) in &kit_dirs {
            kit_dirs_parameter.insert(Key::from(kit_name.as_str()), Value::from(kit_dir.as_str()));
        }
        builder.set_parameter(
            ".ux_toolkit.preview.kit_dirs",
            Value::Array(kit_dirs_parameter),
        )?;
        builder.set_parameter(
            ".ux_toolkit.preview.output_dir",
            Value::from(format!("%kernel.project_dir%/{PREVIEW_DIR}")),
        )?;

        let mut paths = php_array![PREVIEW_DIR => "@symfony/ux-toolkit/preview"];
        let mut excluded_patterns = PhpArray::new();
        for (kit_name, kit_dir) in &kit_dirs {
            paths.insert(
                Key::from(kit_dir.as_str()),
                Value::from(format!("@symfony/ux-toolkit/kits/{kit_name}")),
            );
            for non_script_files in Self::get_non_script_file_patterns(kit_dir)? {
                let _ = excluded_patterns
                    .push(Value::from(format!("{kit_dir}{{,/**}}/{non_script_files}")));
            }
        }

        builder.prepend_extension_config(
            "framework",
            php_array![
                "asset_mapper" => php_array![
                    "paths" => paths,
                    "excluded_patterns" => excluded_patterns,
                ],
            ],
        );
        drop(builder);
        Ok(())
    }

    /// `loadExtension($config, $container, $builder)`.
    fn load_extension(
        &self,
        _config: &PhpArray,
        configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> DiResult<()> {
        configurator.import(
            "../config/services.php",
            None,
            IgnoreErrors::Bool(false),
            &Value::Null,
        )?;

        let has_preview = lock(container).has_parameter(".ux_toolkit.preview.kit_dirs");
        if has_preview {
            configurator.import(
                "../config/preview.php",
                None,
                IgnoreErrors::Bool(false),
                &Value::Null,
            )?;
        }
        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        config::php_files()
    }
}

impl AbstractBundleSubclass for UxToolkitBundle {
    /// `build($container)`: `parent::build()` does nothing; adds
    /// [`PreviewPass`].
    fn build(&self, container: &mut ContainerBuilder) -> DiResult<()> {
        container.add_compiler_pass(Pass::new(PreviewPass), PassType::BeforeOptimization, 0)?;
        Ok(())
    }
}
