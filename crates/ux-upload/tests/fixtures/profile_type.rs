//! `ProfileType`: the form of the functional tests.
//!
//! Upstream: symfony/ux-upload tests/Fixtures/Form/ProfileType.php

use std::any::Any;
use std::sync::Arc;

use php_value::{PhpArray, php_array};
use symfony_form::exception::Error;
use symfony_form::extension::core::types::integer_type;
use symfony_form::form_builder_interface::{BuilderChild, FormBuilderInterface};
use symfony_form::form_registry::register_type;
use symfony_form::form_type_interface::FormTypeInterface;
use symfony_ux_upload::form::upload_type;

pub const CLASS: &str = "Symfony\\UX\\Upload\\Tests\\Fixtures\\Form\\ProfileType";

#[derive(Debug)]
struct ProfileType;

impl FormTypeInterface for ProfileType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        let fields = [
            ("age", integer_type::CLASS, PhpArray::new()),
            ("document", upload_type::CLASS, PhpArray::new()),
            (
                "attachment",
                upload_type::CLASS,
                php_array! { "required" => false },
            ),
            (
                "avatar",
                upload_type::CLASS,
                php_array! { "uploader" => "avatar", "required" => false },
            ),
        ];
        for (name, class, options) in fields {
            builder.add(BuilderChild::from(name), Some(class), options)?;
        }
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Declares the class: `new ProfileType()`.
pub fn declare() {
    register_type(CLASS, || Arc::new(ProfileType));
}
