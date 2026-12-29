//! Port of `Symfony\UX\Css\DependencyInjection\Compiler\ReferenceDumpPass`
//! (internal): writes `config/reference_css.php`, the types editors read to
//! complete `css()` hashes, when its content changes.
//!
//! PHP writes the file again when a file of the package changes. Here, the
//! package is a part of the program, so the file of the program tells it.
//!
//! Upstream: symfony/ux-css src/DependencyInjection/Compiler/ReferenceDumpPass.php

#![expect(
    clippy::disallowed_types,
    reason = "the validator shares its engine, and the container its resources"
)]

use std::path::Path;
use std::sync::Arc;
use std::{env, fs};

use php_value::serialize::serialize;
use php_value::{PhpArray, Value};
use symfony_config::resource::FileResource;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::loader::from_config_error;
use symfony_dependency_injection::{ContainerBuilder, Result};
use symfony_filesystem::Filesystem;
use symfony_filesystem::php::{filemtime, filesize, is_writable};

use crate::dependency_injection::service_objects::{di_error, text};
use crate::engine::Engine;
use crate::exception::Error;
use crate::php;
use crate::reference::ReferenceDumper;
use crate::validation::StyleValidator;

/// The PHP class.
pub const CLASS: &str = "Symfony\\UX\\Css\\DependencyInjection\\Compiler\\ReferenceDumpPass";

/// `ReferenceDumpPass`.
#[derive(Debug, Default, Clone, Copy)]
pub struct ReferenceDumpPass;

impl CompilerPassInterface for ReferenceDumpPass {
    fn class(&self) -> &str {
        CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("ux_css.engine")
            || !container.has_definition("ux_css.validator")
        {
            return Ok(());
        }

        let config_dir = if container.has_parameter(".kernel.config_dir") {
            text(&container.get_parameter(".kernel.config_dir")?)
        } else {
            let project_dir = text(&container.get_parameter("kernel.project_dir")?);
            format!("{project_dir}/config")
        };
        if !Path::new(&config_dir).is_dir() || !is_writable(config_dir.as_bytes()) {
            return Ok(());
        }

        let project = container.get_definition("ux_css.engine")?.argument(0)?;
        let validator = container.get_definition("ux_css.validator")?;
        let strictness = [validator.argument(1)?, validator.argument(2)?];
        let file = format!("{config_dir}/reference_css.php");
        let build_dir = text(&container.get_parameter("kernel.build_dir")?);
        let stamp_file = format!("{build_dir}/ux_css/reference.hash");
        let inputs = serialize(&Value::Array(PhpArray::list([
            project.clone(),
            Value::Array(PhpArray::list(strictness.clone())),
            Value::from(package_fingerprint()),
        ])));

        let is_current = Path::new(&file).is_file()
            && fs::read(&stamp_file)
                .is_ok_and(|content| content == stamp(inputs.as_bytes(), &file).as_bytes());
        if !is_current {
            let empty = PhpArray::new();
            let engine = Engine::from_project_config(project.as_array().unwrap_or(&empty));
            let [tokens, property_values] = strictness.map(|strict| strict.is_truthy());
            let validator = StyleValidator::new(Arc::new(engine))
                .strict_tokens(tokens)
                .strict_property_values(property_values);
            let reference = ReferenceDumper::new(&validator)
                .dump()
                .map_err(|e| di_error(&e))?;
            if !fs::read(&file).is_ok_and(|content| content == reference.as_bytes()) {
                fs::write(&file, reference)
                    .map_err(|e| di_error(&Error::runtime(e.to_string())))?;
            }
            Filesystem
                .dump_file(
                    stamp_file.as_bytes(),
                    stamp(inputs.as_bytes(), &file).as_bytes(),
                )
                .map_err(|e| di_error(&Error::runtime(e.to_string())))?;
        }
        let resource = FileResource::new(file.as_bytes()).map_err(|e| from_config_error(&e))?;
        container.add_resource(Arc::new(resource));
        Ok(())
    }
}

/// `stamp()`.
fn stamp(inputs: &[u8], file: &str) -> String {
    let file = file.as_bytes();
    let (time, size) = (filemtime(file).unwrap_or(0), filesize(file).unwrap_or(0));
    php::xxh128(&[inputs, format!("|{time}|{size}").as_bytes()].concat())
}

/// `packageFingerprint()`, of the program.
fn package_fingerprint() -> String {
    let program = env::current_exe().unwrap_or_default();
    let program = program.to_string_lossy();
    let (time, size) = (
        filemtime(program.as_bytes()).unwrap_or(0),
        filesize(program.as_bytes()).unwrap_or(0),
    );
    format!("{program}:{time}:{size}\n")
}
