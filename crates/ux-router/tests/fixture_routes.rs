//! tests/Fixtures/routes.php, ported: the routes `RoutesDumperTest` and
//! the functional tests load with routing's `PhpFileLoader`.
//!
//! Upstream: symfony/ux-router tests/Fixtures/routes.php

#![expect(
    clippy::disallowed_types,
    reason = "the loader and its locator are shared (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::{Value, php_array};
use symfony_config::FileLocator;
use symfony_config::loader::LoaderInterface as _;
use symfony_routing::loader::configurator::{AddTrait as _, RouteTrait as _};
use symfony_routing::loader::php_file_loader::{PhpFile, PhpFileLoader};
use symfony_routing::route_collection::{RouteCollection, RouteCollectionObject};

/// `__DIR__.'/Fixtures'`.
pub const FIXTURES_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/Fixtures");

/// The port of `routes.php`.
pub fn routes_php() -> PhpFile {
    PhpFile::callable(|routes| {
        routes.add("app_home", "/")?;
        routes
            .add("app_blog_list", "/blog/{page}")?
            .defaults(&php_array!["page" => 1])?
            .requirements(&php_array!["page" => r"\d+"])?;
        routes.add("app_blog_show", "/blog/{slug}")?;
        routes.add(
            "app_about",
            Value::Array(php_array!["en" => "/about", "fr" => "/a-propos"]),
        )?;
        routes
            .add("app_lang", "/{_locale}/lang")?
            .requirements(&php_array!["_locale" => "en|fr"])?;
        routes
            .add("app_host", "/host")?
            .host("{subdomain}.example.com")?
            .defaults(&php_array!["subdomain" => "www"])?
            .requirements(&php_array!["subdomain" => "www|m"])?;
        routes.add("app_secure", "/secure")?.schemes(&["https"])?;
        routes
            .add("app_controller", "/controller")?
            .controller(r"App\Controller\SecretController::index")?;
        routes.add("app_admin_dashboard", "/admin")?;
        routes
            .add("app_private", "/private")?
            .options(&php_array!["expose" => false])?;
        routes
            .add("legacy_search", "/search")?
            .options(&php_array!["expose" => true])?;
        routes.add("internal_hidden", "/hidden")?;
        Ok(())
    })
}

/// `new PhpFileLoader(new FileLocator(__DIR__.'/Fixtures'))`, with the
/// port of `routes.php`.
pub fn loader() -> Arc<PhpFileLoader> {
    let loader = PhpFileLoader::new(Arc::new(FileLocator::new([FIXTURES_DIR])), None);
    loader.register(&format!("{FIXTURES_DIR}/routes.php"), routes_php());
    loader
}

/// `loadFixtureRoutes()`: `->load('routes.php')`.
pub fn load_fixture_routes() -> RouteCollection {
    let loaded = loader()
        .load(&Value::from("routes.php"), None)
        .expect("routes.php");
    RouteCollectionObject::of(&loaded)
        .expect("a RouteCollection")
        .lock()
        .clone()
}
