//! Port of tests/Unit/Metadata/LiveComponentMetadataTest.php.
//!
//! Upstream: symfony/ux-live-component tests/Unit/Metadata/LiveComponentMetadataTest.php

use php_value::object::StdClass;
use php_value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_ux_live_component::attribute::live_prop::{LiveProp, LivePropArgs};
use symfony_ux_live_component::metadata::live_component_metadata::LiveComponentMetadata;
use symfony_ux_live_component::metadata::live_prop_metadata::LivePropMetadata;
use symfony_ux_live_component::metadata::url_mapping::UrlMapping;
use symfony_ux_twig_component::component_metadata::ComponentMetadata;

/// `new LivePropMetadata($name, new LiveProp(...$args), null, false,
/// false, null)`.
fn prop(name: &str, args: LivePropArgs) -> LivePropMetadata {
    LivePropMetadata::new(name, LiveProp::new(args).unwrap(), None)
}

/// `new LiveProp(updateFromParent: $update_from_parent)`.
fn update_from_parent(update_from_parent: bool) -> LivePropArgs {
    LivePropArgs {
        update_from_parent,
        ..LivePropArgs::default()
    }
}

/// `new LiveProp(url: $url)`.
fn url(url: Option<UrlMapping>) -> LivePropArgs {
    LivePropArgs {
        url,
        ..LivePropArgs::default()
    }
}

#[rstest]
fn testGetOnlyPropsThatAcceptUpdatesFromParent() {
    let prop_metadatas = vec![
        prop("noUpdateFromParent1", update_from_parent(false)),
        prop("noUpdateFromParent2", update_from_parent(false)),
        prop("yesUpdateFromParent1", update_from_parent(true)),
        prop("yesUpdateFromParent2", update_from_parent(true)),
    ];
    let live_component_metadata =
        LiveComponentMetadata::new(ComponentMetadata::new(PhpArray::new()), prop_metadatas);
    let input_props = php_array![
        "noUpdateFromParent1" => "foo",
        "yesUpdateFromParent1" => "bar",
        "totallyUnrelated" => "baz",
    ];

    let expected = php_array!["yesUpdateFromParent1" => "bar"];
    let actual =
        live_component_metadata.get_only_props_that_accept_updates_from_parent(&input_props);
    assert_eq!(Value::Array(expected), Value::Array(actual));
}

#[rstest]
fn testGetAllUrlMappings() {
    let alias_url_mapping = UrlMapping {
        as_: Some("alias".to_owned()),
        map_path: false,
    };
    let prop_metadatas = vec![
        prop("noUrlMapping", LivePropArgs::default()),
        prop("basicUrlMapping", url(Some(UrlMapping::default()))),
        prop("aliasUrlMapping", url(Some(alias_url_mapping.clone()))),
    ];
    let live_component_metadata =
        LiveComponentMetadata::new(ComponentMetadata::new(PhpArray::new()), prop_metadatas);
    let Value::Object(component) = StdClass::object(PhpArray::new()) else {
        unreachable!("an object");
    };

    let url_mappings = live_component_metadata
        .get_all_url_mappings(&component)
        .unwrap();

    assert_eq!(
        vec![
            ("basicUrlMapping".to_owned(), UrlMapping::default()),
            ("aliasUrlMapping".to_owned(), alias_url_mapping),
        ],
        url_mappings
    );
}
