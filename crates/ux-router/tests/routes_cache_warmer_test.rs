//! Port of tests/CacheWarmer/RoutesCacheWarmerTest.php. Upstream's stub
//! router and mock dumper are doubles: the router gives the collection,
//! the dumper records its `dump()` calls.
//!
//! Upstream: symfony/ux-router tests/CacheWarmer/RoutesCacheWarmerTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the warmer shares its router and dumper (Arc); the test keeps a handle on the calls"
)]

use std::sync::{Arc, Mutex};

use symfony_routing::route::Route;
use symfony_routing::route_collection::RouteCollection;
use symfony_ux_router::cache_warmer::routes_cache_warmer::{
    DumpOptions, DumpRoutes, RouteCollectionSource, RoutesCacheWarmer, WarmUp as _,
};
use symfony_ux_router::error::Error;

use crate::test_kernel::ROOT;

/// The stub router: `getRouteCollection()` gives the collection.
pub struct StubRouter(pub RouteCollection);

impl RouteCollectionSource for StubRouter {
    fn route_collection(&self) -> Result<RouteCollection, Error> {
        Ok(self.0.clone())
    }
}

/// The arguments of the `dump()` calls: the route names and the options.
type Calls = Arc<Mutex<Vec<(Vec<String>, DumpOptions)>>>;

/// The mock dumper: records each `dump()` call.
struct RecordingDumper(Calls);

impl DumpRoutes for RecordingDumper {
    fn dump(&self, routes: &RouteCollection, options: &DumpOptions) -> Result<(), Error> {
        self.0.lock().unwrap().push((
            routes
                .all()
                .into_iter()
                .map(|(name, _)| name.to_string_lossy().into_owned())
                .collect(),
            options.clone(),
        ));
        Ok(())
    }
}

#[test]
fn testWarmUp() {
    let mut routes = RouteCollection::new();
    routes.add("app_home", Route::new("/").unwrap(), 0);

    let stub_router = StubRouter(routes);

    let calls = Arc::new(Mutex::new(Vec::new()));
    let options = DumpOptions {
        dump_dir: "/tmp/routes".to_owned(),
        dump_type_script: true,
        routes_patterns: vec!["app_*".to_owned()],
        default_locale: "fr".to_owned(),
    };
    let cache_warmer = RoutesCacheWarmer::new(
        Arc::new(stub_router),
        Arc::new(RecordingDumper(Arc::clone(&calls))),
        options.clone(),
    );

    assert_eq!(
        (
            Vec::<String>::new(),
            vec![(vec!["app_home".to_owned()], options)]
        ),
        (
            cache_warmer.warm_up(&ROOT, None).unwrap(),
            calls.lock().unwrap().clone()
        )
    );
}
