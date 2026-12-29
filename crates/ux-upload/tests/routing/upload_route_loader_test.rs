//! Port of `UploadRouteLoaderTest`.
//!
//! Upstream: symfony/ux-upload tests/Routing/UploadRouteLoaderTest.php

use php_value::PhpArray;
use rstest::rstest;
use symfony_ux_upload::controller::upload_controller::CLASS as UPLOAD_CONTROLLER;
use symfony_ux_upload::routing::UploadRouteLoader;

use crate::helpers::assert_same;

#[rstest]
#[case::direct("ux_upload_direct", "/", &["POST"], "direct")]
#[case::init("ux_upload_init", "/init", &["POST"], "init")]
#[case::resume("ux_upload_resume", "/resume", &["POST"], "resume")]
#[case::remove("ux_upload_remove", "/remove", &["DELETE"], "remove")]
#[case::handle("ux_upload_handle", "/{uploadId}", &["GET", "POST", "PUT", "DELETE"], "handle")]
fn testRouteIsRelativeToTheImportPrefix(
    #[case] name: &str,
    #[case] path: &str,
    #[case] methods: &[&str],
    #[case] action: &str,
) {
    let routes = UploadRouteLoader.invoke().unwrap();
    let route = routes
        .get(name.as_bytes())
        .unwrap()
        .expect("the route exists");

    assert_eq!(route.path(), path);
    assert_eq!(
        *route.methods(),
        PhpArray::list(methods.iter().map(|&method| method.into()))
    );
    assert_same(
        format!("{UPLOAD_CONTROLLER}::{action}"),
        route
            .default_value(b"_controller")
            .cloned()
            .unwrap_or_default(),
    );
}

#[rstest]
fn testLoadsNoOtherRoute() {
    assert_eq!(UploadRouteLoader.invoke().unwrap().count(), 5);
}
