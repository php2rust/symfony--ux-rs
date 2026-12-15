//! `PreviewPass`: registers the generated preview files of every
//! previewed kit as Tailwind inputs and importmap entrypoints.
//!
//! Upstream: symfony/ux-toolkit src/DependencyInjection/PreviewPass.php

#![expect(
    clippy::disallowed_types,
    reason = "the container shares its resources (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::{Key, PhpArray, Value};
use symfony_config::resource::{FileExistenceResource, FileResource, GlobResource};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::container_builder::{ContainerBuilder, Resource};
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};
use symfony_finder::fs::glob;

use crate::preview::preview_assets_generator::{OutputFiles, PreviewAssetsGenerator};
use crate::preview::preview_files_resource::PreviewFilesResource;

/// `PreviewPass::class`.
pub const CLASS: &str = "Symfony\\UX\\Toolkit\\DependencyInjection\\PreviewPass";

/// `final class PreviewPass implements CompilerPassInterface`.
#[derive(Debug, Default, Clone, Copy)]
pub struct PreviewPass;

/// A `\LogicException`.
fn logic_exception(message: String) -> Error {
    Error::new(ErrorKind::Other("LogicException".to_owned()), message)
}

/// A symfony/config error, as the container's.
fn config_error(e: &symfony_config::Error) -> Error {
    Error::new(
        ErrorKind::Other(e.class().name().to_string()),
        String::from_utf8_lossy(e.get_message()).into_owned(),
    )
}

/// A toolkit error, as the container's.
fn toolkit_error(e: &crate::Error) -> Error {
    Error::new(
        ErrorKind::Other(e.class().name().to_owned()),
        e.message().to_owned(),
    )
}

impl PreviewPass {
    /// `trackKit($container, $kitDir)`.
    fn track_kit(container: &mut ContainerBuilder, kit_dir: &str) -> Result<()> {
        let manifest = format!("{kit_dir}/manifest.json");
        let file = FileResource::new(manifest.as_bytes()).map_err(|e| config_error(&e))?;
        container.add_resource(Arc::new(file));
        let recipes = GlobResource::new(
            kit_dir.as_bytes(),
            b"/*/manifest.json",
            false,
            false,
            PhpArray::new(),
        )
        .map_err(|e| config_error(&e))?;
        container.add_resource(Arc::new(recipes));
        for recipe_manifest in glob(format!("{kit_dir}/*/manifest.json").as_bytes(), false) {
            let file = FileResource::new(&recipe_manifest).map_err(|e| config_error(&e))?;
            container.add_resource(Arc::new(file));
        }
        for name in ["kit.css", "kit.js"] {
            let resource: Resource = Arc::new(FileExistenceResource::new(
                format!("{kit_dir}/{name}").as_bytes(),
            ));
            container.add_resource(resource);
        }
        let controllers = GlobResource::new(
            kit_dir.as_bytes(),
            b"/*/assets/controllers/**/*_controller.js",
            false,
            false,
            PhpArray::new(),
        )
        .map_err(|e| config_error(&e))?;
        container.add_resource(Arc::new(controllers));
        Ok(())
    }

    /// `addTailwindInputs($container, $tailwindInputs)`.
    fn add_tailwind_inputs(
        container: &ContainerBuilder,
        tailwind_inputs: Vec<String>,
    ) -> Result<()> {
        if !container.has_definition("tailwind.builder") {
            return Err(Self::missing_package("symfonycasts/tailwind-bundle"));
        }

        let tailwind_builder = container.get_definition("tailwind.builder")?;
        let Value::Array(inputs) = tailwind_builder.argument(1)? else {
            return Err(logic_exception(
                "Previewing a kit that ships a \"kit.css\" requires \"symfonycasts/tailwind-bundle\" 0.6 or later.".to_owned(),
            ));
        };

        let mut inputs = PhpArray::list(inputs.iter().map(|(_, value)| value.clone()));
        for input in tailwind_inputs {
            let _ = inputs.push(Value::from(input));
        }
        tailwind_builder.replace_argument(1, Value::Array(inputs))?;
        Ok(())
    }

    /// `missingPackage($package)`.
    fn missing_package(package: &str) -> Error {
        logic_exception(format!(
            "The \"ux_toolkit.preview\" option requires \"{package}\". Install it with \"composer require {package}\" and enable its bundle."
        ))
    }
}

impl CompilerPassInterface for PreviewPass {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition(".ux_toolkit.preview.importmap_config_reader") {
            return Ok(());
        }

        if !container.has_definition("asset_mapper.importmap.config_reader") {
            return Err(Self::missing_package("symfony/asset-mapper"));
        }

        let output_dir = container
            .get_parameter_bag()
            .resolve_value(&Value::from("%.ux_toolkit.preview.output_dir%"), &[])?;
        let output_dir = output_dir.to_php_string().map_or_else(String::new, |s| {
            String::from_utf8_lossy(s.as_bytes()).into_owned()
        });

        let kit_dirs = container.get_parameter(".ux_toolkit.preview.kit_dirs")?;
        container
            .get_definition(".ux_toolkit.preview.kit_registry")?
            .replace_argument(1, kit_dirs.clone())?;
        container
            .get_definition(".ux_toolkit.preview.cache_warmer")?
            .replace_argument(3, Value::from(output_dir.as_str()))?;

        let mut entrypoints = PhpArray::new();
        let mut tailwind_inputs = Vec::new();
        let mut generated_files = Vec::new();
        let kit_dirs = kit_dirs.as_array().cloned().unwrap_or_default();
        for (kit_name, kit_dir) in &kit_dirs {
            let kit_name = String::from_utf8_lossy(kit_name.bytes().as_ref()).into_owned();
            let kit_dir = kit_dir.to_php_string().map_or_else(String::new, |s| {
                String::from_utf8_lossy(s.as_bytes()).into_owned()
            });
            Self::track_kit(container, &kit_dir)?;

            let OutputFiles { script, stylesheet } =
                PreviewAssetsGenerator::get_output_files(&kit_name, &kit_dir, &output_dir)
                    .map_err(|e| toolkit_error(&e))?;
            entrypoints.insert(
                Key::from(PreviewAssetsGenerator::entrypoint_name(&kit_name)),
                Value::from(script.as_str()),
            );
            generated_files.push(script);
            if let Some(stylesheet) = stylesheet {
                tailwind_inputs.push(stylesheet.clone());
                generated_files.push(stylesheet);
            }
        }
        container.add_resource(Arc::new(PreviewFilesResource::new(generated_files)));

        if !tailwind_inputs.is_empty() {
            Self::add_tailwind_inputs(container, tailwind_inputs)?;
        }

        let import_map_path = container
            .get_definition("asset_mapper.importmap.config_reader")?
            .argument(0)?;
        let reader = container.get_definition(".ux_toolkit.preview.importmap_config_reader")?;
        reader.replace_argument(1, Value::Array(entrypoints))?;
        reader.replace_argument(2, import_map_path)?;
        Ok(())
    }
}
