//! `UXUploadBundle` against what PHP recorded in `data/kernel.json`
//! (`scripts/record.sh upload-kernel`): the reference of its configuration
//! and the services that it loads.
//!
//! Upstream: none

use php_value::json::{decode_assoc, encode};
use php_value::{Key, PhpArray, Value, php_array};
use rstest::rstest;
use serde_json::Value as Json;
use symfony_config::definition::dumper::XmlReferenceDumper;
use symfony_dependency_injection::argument::AbstractArgument;
use symfony_dependency_injection::kernel::BundleInterface as _;
use symfony_dependency_injection::{ContainerBuilder, Reference};
use symfony_ux_upload::ux_upload_bundle::UxUploadBundle;

use crate::helpers::{field, text};
use crate::test_kernel::{DATA, recorded_classes};

/// An argument as the recorder describes it.
fn describe(value: &Value) -> Value {
    if let Some(reference) = Reference::from_value(value) {
        return php_array! {
            "service" => reference.id(),
            "invalid" => reference.invalid_behavior() as i64,
        }
        .into();
    }
    if let Some(argument) = AbstractArgument::from_value(value) {
        return php_array! { "abstract" => argument.text() }.into();
    }
    match value {
        Value::Array(array) => Value::Array(
            array
                .iter()
                .map(|(key, value)| (key.clone(), describe(value)))
                .collect(),
        ),
        value => value.clone(),
    }
}

/// The value as JSON, which sorts the keys: named arguments have no order.
fn sorted(value: &Value) -> Json {
    let json = encode(value, 0, 512).unwrap().json.unwrap();
    serde_json::from_str(&json).unwrap()
}

fn container(bundles: &[&str]) -> ContainerBuilder {
    let bundles: PhpArray = bundles
        .iter()
        .map(|name| {
            let class = format!("Symfony\\Bundle\\{name}\\{name}");
            (Key::from(*name), Value::from(class))
        })
        .collect();
    let mut container = ContainerBuilder::new();
    container.set_class_registry(recorded_classes());
    for (name, value) in [
        ("kernel.bundles", Value::from(bundles)),
        ("kernel.environment", Value::from("test")),
        ("kernel.debug", Value::from(false)),
        ("kernel.build_dir", Value::from("/tmp/build")),
        ("kernel.project_dir", Value::from("/tmp/project")),
    ] {
        container.set_parameter(name, value).unwrap();
    }
    container
}

#[rstest]
fn the_configuration_has_the_recorded_reference() {
    let extension = UxUploadBundle::bundle().get_container_extension();
    let extension = extension.unwrap().unwrap();
    let configuration = extension.get_configuration(&[], &container(&[])).unwrap();
    let reference = XmlReferenceDumper::new()
        .dump(&*configuration, None)
        .unwrap();
    assert_eq!(
        String::from_utf8(reference).unwrap(),
        DATA["tree"].as_str().unwrap()
    );
}

fn options() -> PhpArray {
    php_array! {
        "temp_dir" => "/tmp/chunks",
        "completed_prefix" => "done",
        "chunk_size" => "1M",
        "parallel_chunks" => 5,
        "signature_expiry" => 60,
        "form_token_ttl" => 120,
        "completed_ttl" => 90,
        "max_pending_per_owner" => 7,
        "compression" => true,
        "integrity_algorithm" => "sha512",
        "max_size" => "2M",
        "allowed_types" => php_array!["image/*"],
        "allow_anonymous" => true,
        "rate_limiter" => "limiter.ux_upload_init",
        "local_storage" => php_array! { "directory" => "/srv/uploads" },
        "uploaders" => php_array! {
            "same" => PhpArray::new(),
            "other" => php_array! {
                "max_size" => 0,
                "allowed_types" => PhpArray::new(),
                "chunk_size" => "64K",
                "parallel_chunks" => 1,
                "compression" => false,
                "integrity_algorithm" => "sha256",
                "completed_ttl" => 60,
                "max_pending_per_owner" => 1,
            },
        },
    }
}

fn distributed() -> PhpArray {
    php_array! {
        "storage" => "flysystem",
        "flysystem_service" => "app.files",
        "deployment" => "distributed",
        "shared_lock" => true,
    }
}

#[rstest]
#[case::default("default", PhpArray::new(), &["TwigBundle"])]
#[case::security("security", PhpArray::new(), &["TwigBundle", "SecurityBundle"])]
#[case::options("options", options(), &["TwigBundle"])]
#[case::distributed("distributed", distributed(), &[])]
fn the_bundle_loads_the_recorded_services(
    #[case] name: &str,
    #[case] config: PhpArray,
    #[case] bundles: &[&str],
) {
    let mut container = container(bundles);
    let extension = UxUploadBundle::bundle().get_container_extension();
    let extension = extension.unwrap().unwrap();
    extension.load(&[config.into()], &mut container).unwrap();

    let recorded = DATA["definitions"][name].to_string();
    let Value::Array(recorded) = decode_assoc(recorded.as_bytes(), 512, false).unwrap() else {
        panic!("no definitions of {name}");
    };
    let services: PhpArray = container
        .get_definitions()
        .iter()
        .filter(|(id, _)| *id != "service_container")
        .map(|(id, definition)| {
            let service = php_array! {
                "class" => definition.class().map_or(Value::Null, Value::from),
                "arguments" => describe(&Value::Array(definition.arguments())),
                "tags" => definition.tags(),
                "public" => definition.is_public(),
                "autowired" => definition.is_autowired(),
            };
            (Key::from(id), Value::Array(service))
        })
        .collect();
    let aliases: PhpArray = container
        .get_aliases()
        .iter()
        .map(|(id, alias)| {
            let alias = php_array! { "id" => alias.id(), "public" => alias.is_public() };
            (Key::from(id), Value::Array(alias))
        })
        .collect();
    for (key, actual) in [("services", services), ("aliases", aliases)] {
        let Value::Array(expected) = field(&recorded, key) else {
            panic!("no {key} of {name}");
        };
        for (id, expected) in &expected {
            let id = text(Some(&id.clone().into()));
            assert_eq!(sorted(&field(&actual, &id)), sorted(expected), "{id}");
        }
        assert_eq!(sorted(&actual.into()), sorted(&expected.into()));
    }
}
