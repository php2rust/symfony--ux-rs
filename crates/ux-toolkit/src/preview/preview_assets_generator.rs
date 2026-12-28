//! `PreviewAssetsGenerator`: writes the Tailwind entry and the JavaScript
//! entrypoint that preview a kit in an `AssetMapper` application.
//!
//! Upstream: symfony/ux-toolkit src/Preview/PreviewAssetsGenerator.php

use std::{fmt, fs};

use php_value::Value;
use php_value::json::{JSON_UNESCAPED_SLASHES, encode};
use php_value::path::dirname;
use symfony_asset_mapper::import_map::{ImportMapConfig, ImportMapType, RemotePackageStore};
use symfony_filesystem::{Filesystem, Path};

use crate::component::StimulusController;
use crate::dependency::Dependency;
use crate::exception::{Error, Result};
use crate::kit::Kit;
use crate::preview::ImportMapAliases;
use crate::recipe::recipe::join;

/// The files `generate()` writes for a kit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputFiles {
    /// `'script'`.
    pub script: String,
    /// `'stylesheet'`: only generated for kits shipping a kit.css.
    pub stylesheet: Option<String>,
}

/// `final class PreviewAssetsGenerator`.
pub struct PreviewAssetsGenerator {
    remote_package_storage: Box<dyn RemotePackageStore>,
    filesystem: Filesystem,
    import_map_config_reader: Box<dyn ImportMapConfig>,
    import_map_aliases: ImportMapAliases,
}

impl fmt::Debug for PreviewAssetsGenerator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PreviewAssetsGenerator")
            .field(
                "remote_package_storage",
                &String::from_utf8_lossy(&self.remote_package_storage.get_storage_dir()),
            )
            .field("import_map_aliases", &self.import_map_aliases)
            .finish_non_exhaustive()
    }
}

impl PreviewAssetsGenerator {
    /// `new PreviewAssetsGenerator($remotePackageStorage, $filesystem,
    /// $importMapConfigReader, $importMapAliases)`.
    pub fn new(
        remote_package_storage: Box<dyn RemotePackageStore>,
        filesystem: Filesystem,
        import_map_config_reader: Box<dyn ImportMapConfig>,
        import_map_aliases: ImportMapAliases,
    ) -> Self {
        Self {
            remote_package_storage,
            filesystem,
            import_map_config_reader,
            import_map_aliases,
        }
    }

    /// `entrypointName($kitName)`.
    pub fn entrypoint_name(kit_name: &str) -> String {
        format!("ux-toolkit-{kit_name}")
    }

    /// `getOutputFiles($kitName, $kitDir, $outputDir)`.
    ///
    /// # Errors
    ///
    /// When a path cannot be joined.
    pub fn get_output_files(
        kit_name: &str,
        kit_dir: &str,
        output_dir: &str,
    ) -> Result<OutputFiles> {
        let entrypoint = join(&[output_dir, &Self::entrypoint_name(kit_name)])?;
        let stylesheet =
            is_file(&join(&[kit_dir, "kit.css"])?).then(|| format!("{entrypoint}.css"));

        Ok(OutputFiles {
            script: format!("{entrypoint}.js"),
            stylesheet,
        })
    }

    /// `generate($kitName, $kit, $outputDir)`: the paths of the generated
    /// files.
    ///
    /// # Errors
    ///
    /// When a file cannot be read or written, or a `\LogicException` for an
    /// alias that the importmap does not have.
    pub fn generate(&self, kit_name: &str, kit: &Kit, output_dir: &str) -> Result<Vec<String>> {
        let OutputFiles { script, stylesheet } =
            Self::get_output_files(kit_name, &kit.absolute_path, output_dir)?;

        self.dump_file(
            &script,
            &self.generate_script(kit_name, kit, output_dir, stylesheet.as_deref())?,
        )?;
        let Some(stylesheet) = stylesheet else {
            return Ok(vec![script]);
        };

        self.dump_file(&stylesheet, &self.generate_stylesheet(kit_name, kit)?)?;

        Ok(vec![script, stylesheet])
    }

    fn generate_stylesheet(&self, kit_name: &str, kit: &Kit) -> Result<String> {
        let mut lines = vec![
            "@layer theme, base, components, utilities;".to_owned(),
            "@import \"tailwindcss/theme.css\" layer(theme);".to_owned(),
            "@import \"tailwindcss/preflight.css\" layer(base);".to_owned(),
        ];
        for package in get_stylesheet_packages(kit) {
            let stylesheet = self.get_package_path(kit_name, &package, ImportMapType::Css)?;
            lines.push(format!("@import {};", css_string(&stylesheet)?));
        }
        // Imported last, so that the utilities of a prebuilt stylesheet do not override the ones of the kit.
        lines.push("@import \"tailwindcss/utilities.css\" layer(utilities);".to_owned());
        lines.push(format!(
            "@import {};",
            css_string(join(&[&kit.absolute_path, "kit.css"])?.as_bytes())?
        ));

        for package in get_importmap_packages(&kit.manifest.dependencies) {
            if !is_css(&package) {
                let package_dir =
                    dirname(&self.get_package_path(kit_name, &package, ImportMapType::Js)?);
                lines.push(format!("@source {};", css_string(&package_dir)?));
            }
        }
        lines.push(format!(
            "@source {};",
            css_string(kit.absolute_path.as_bytes())?
        ));

        Ok(lines.join("\n") + "\n")
    }

    fn generate_script(
        &self,
        kit_name: &str,
        kit: &Kit,
        output_dir: &str,
        stylesheet: Option<&str>,
    ) -> Result<String> {
        let mut lines = Vec::new();
        if let Some(stylesheet) = stylesheet {
            let basename = stylesheet.rsplit(['/', '\\']).next().unwrap_or(stylesheet);
            lines.push(format!("import {};", js_string(&format!("./{basename}"))?));
        } else {
            for package in get_stylesheet_packages(kit) {
                let import = self.alias(kit_name, &package).unwrap_or(&package);
                lines.push(format!("import {};", js_string(import)?));
            }
        }

        let kit_script = join(&[&kit.absolute_path, "kit.js"])?;
        if is_file(&kit_script) {
            lines.push(format!(
                "import {};",
                js_string(&relative_import(&kit_script, output_dir)?)?
            ));
        }

        lines.push("import { Application } from \"@hotwired/stimulus\";".to_owned());

        let mut registrations = Vec::new();
        for (i, controller) in find_controllers(kit)?.iter().enumerate() {
            lines.push(format!(
                "import controller{i} from {};",
                js_string(&relative_import(controller, output_dir)?)?
            ));
            registrations.push(format!(
                "app.register({}, controller{i});",
                js_string(&StimulusController::identifier(controller))?
            ));
        }

        lines.push(String::new());
        lines.push("const app = Application.start();".to_owned());
        lines.extend(registrations);

        Ok(lines.join("\n") + "\n")
    }

    /// `$this->importMapAliases[$kitName][$package] ?? null`.
    fn alias(&self, kit_name: &str, package: &str) -> Option<&str> {
        self.import_map_aliases
            .get(kit_name)?
            .get(package)
            .map(String::as_str)
    }

    /// `getPackagePath($kitName, $package, $type)`: the file of the package,
    /// or of the importmap entry the kit uses in its place.
    fn get_package_path(
        &self,
        kit_name: &str,
        package: &str,
        r#type: ImportMapType,
    ) -> Result<Vec<u8>> {
        let Some(alias) = self.alias(kit_name, package) else {
            return Ok(self
                .remote_package_storage
                .get_download_path(package.as_bytes(), r#type));
        };

        let entry = self
            .import_map_config_reader
            .find_root_import_map_entry(alias.as_bytes())
            .map_err(|e| Error::runtime(e.to_string()))?
            .ok_or_else(|| {
                Error::logic(format!(
                    "Cannot preview the kit \"{kit_name}\" with the importmap entry \"{alias}\" in place of \"{package}\": the importmap has no such entry."
                ))
            })?;

        if entry.is_remote_package() {
            let specifier = entry
                .package_module_specifier
                .as_deref()
                .unwrap_or_default();
            return Ok(self
                .remote_package_storage
                .get_download_path(specifier, entry.r#type));
        }

        self.import_map_config_reader
            .convert_path_to_filesystem_path(&entry.path)
            .map_err(|e| Error::runtime(e.to_string()))
    }

    fn dump_file(&self, path: &str, content: &str) -> Result<()> {
        if !is_file(path) || fs::read(path).ok().as_deref() != Some(content.as_bytes()) {
            self.filesystem
                .dump_file(path.as_bytes(), content.as_bytes())
                .map_err(|e| Error::filesystem(&e))?;
        }
        Ok(())
    }
}

/// `str_ends_with($package, '.css')`.
#[expect(
    clippy::case_sensitive_file_extension_comparisons,
    reason = "upstream's str_ends_with() is case-sensitive"
)]
fn is_css(package: &str) -> bool {
    package.ends_with(".css")
}

/// `is_file($path)`.
fn is_file(path: &str) -> bool {
    fs::metadata(path).is_ok_and(|m| m.is_file())
}

/// The absolute paths of the controllers the recipes of the kit install.
fn find_controllers(kit: &Kit) -> Result<Vec<String>> {
    let mut controllers = Vec::new();
    for recipe in kit.get_recipes(None) {
        for file in recipe.get_files()? {
            let source = &file.source_relative_path_name;
            if StimulusController::is_filename(source) && source.starts_with("assets/controllers/")
            {
                controllers.push(join(&[&recipe.absolute_path, source])?);
            }
        }
    }
    controllers.sort();

    Ok(controllers)
}

/// The stylesheets the kit and its recipes declare as importmap packages.
fn get_stylesheet_packages(kit: &Kit) -> Vec<String> {
    let mut packages = get_importmap_packages(&kit.manifest.dependencies);
    for recipe in kit.get_recipes(None) {
        packages.extend(get_importmap_packages(&recipe.manifest.dependencies));
    }

    let mut stylesheets: Vec<String> = Vec::new();
    for package in packages {
        if is_css(&package) && !stylesheets.contains(&package) {
            stylesheets.push(package);
        }
    }
    stylesheets
}

fn get_importmap_packages(dependencies: &[Dependency]) -> Vec<String> {
    dependencies
        .iter()
        .filter_map(|dependency| match dependency {
            Dependency::ImportmapPackage(dependency) => Some(dependency.package.clone()),
            _ => None,
        })
        .collect()
}

fn relative_import(path: &str, from_dir: &str) -> Result<String> {
    let relative_path = Path::make_relative(path.as_bytes(), from_dir.as_bytes())
        .map_err(|e| Error::filesystem(&e))?;
    let relative_path = String::from_utf8_lossy(&relative_path).into_owned();

    Ok(if relative_path.starts_with("../") {
        relative_path
    } else {
        format!("./{relative_path}")
    })
}

/// `'"'.addcslashes(Path::canonicalize($path), '"\\').'"'`.
fn css_string(path: &[u8]) -> Result<String> {
    let path = Path::canonicalize(path).map_err(|e| Error::filesystem(&e))?;
    let mut out = String::from("\"");
    for c in String::from_utf8_lossy(&path).chars() {
        if c == '"' || c == '\\' {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    Ok(out)
}

/// `json_encode($value, JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR)`.
fn js_string(value: &str) -> Result<String> {
    encode(&Value::from(value), JSON_UNESCAPED_SLASHES, 512)
        .ok()
        .and_then(|encoded| encoded.json)
        .ok_or_else(|| Error::runtime(format!("Cannot encode \"{value}\" as JSON.")))
}
