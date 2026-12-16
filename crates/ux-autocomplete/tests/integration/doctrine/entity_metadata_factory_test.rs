//! `EntityMetadataFactoryTest`.
//!
//! Upstream: symfony/ux-autocomplete tests/Integration/Doctrine/EntityMetadataFactoryTest.php

use symfony_ux_autocomplete::dependency_injection::service_objects::entity_metadata_factory_of;

use crate::fixtures::entity::PRODUCT;
use crate::foundry::fail;
use crate::integration::{test_service, with_kernel};

const CLASS: &str =
    "Symfony\\UX\\Autocomplete\\Tests\\Integration\\Doctrine\\EntityMetadataFactoryTest";

#[test]
fn testItSuccessfullyCreatesMetadata() {
    with_kernel(CLASS, |case| {
        let factory = entity_metadata_factory_of(&test_service(
            case,
            "ux.autocomplete.entity_metadata_factory",
        ))
        .expect("an EntityMetadataFactory");
        // the return type is EntityMetadata
        factory
            .create(PRODUCT)
            .unwrap_or_else(|e| panic!("{}", fail(&e)));
    });
}
