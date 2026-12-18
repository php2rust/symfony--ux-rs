//! tests/AssetMapper/StimulusControllerLoaderFunctionalTest.php: boots
//! `StimulusTestKernel` ([`test_kernel()`]), requests its homepage and
//! reads the importmap and the module preloads the page renders.
//!
//! zenstruck/browser's `$this->browser()->get('/')->crawler()` is the
//! kernel's response to `Request::create('/')`, in a `Crawler` over its
//! content.
//!
//! Upstream: symfony/stimulus-bundle tests/AssetMapper/StimulusControllerLoaderFunctionalTest.php

use std::fs;

use php_value::json::decode_assoc;
use php_value::{Handle, Value};
use symfony_dom_crawler::Crawler;
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::http_kernel::HttpKernelInterface;

use crate::test_kernel::{ROOT, one_at_a_time, test_kernel};

/// `$this->browser()->get($uri)->crawler()`.
fn crawler(uri: &str) -> Crawler {
    let kernel = test_kernel().unwrap();
    let request: RequestHandle = Handle::new(Request::create_with(uri, Create::default()).unwrap());
    let response = kernel
        .handle(&request, <dyn HttpKernelInterface>::MAIN_REQUEST, true)
        .unwrap();
    let (status, content) = response.with(|r: &Response| {
        (
            r.get_status_code(),
            r.get_content()
                .map_or_else(Vec::new, |c| c.as_bytes().to_vec()),
        )
    });
    assert_eq!(
        200,
        status,
        "GET {uri}: {}",
        String::from_utf8_lossy(&content)
    );
    let mut crawler = Crawler::new(None, Some(&format!("http://localhost{uri}")), None).unwrap();
    crawler.add_html_content(&content, "UTF-8").unwrap();
    crawler
}

/// `'.css' === substr($key, -4)`.
#[expect(
    clippy::case_sensitive_file_extension_comparisons,
    reason = "upstream's comparison is case-sensitive"
)]
fn is_css(key: &str) -> bool {
    key.ends_with(".css")
}

#[test]
fn testFullApplicationLoad() {
    let _one = one_at_a_time();
    // $filesystem->remove(__DIR__.'/../fixtures/var/cache'): the
    // kernel's cache directory is under ROOT here
    let _ = fs::remove_dir_all(format!("{}/stimulus_test_kernel/cache", *ROOT));

    let crawler = crawler("/");

    let import_map_json = crawler
        .filter(r#"script[type="importmap"]"#)
        .unwrap()
        .html(None)
        .unwrap();
    let Value::Array(import_map) = decode_assoc(import_map_json.as_bytes(), 512, false).unwrap()
    else {
        panic!("an importmap object: {import_map_json}");
    };
    let imports = import_map
        .get(&"imports".into())
        .and_then(Value::as_array)
        .expect("imports");
    let import_map_keys: Vec<String> = imports
        .keys()
        .map(|key| String::from_utf8_lossy(&key.bytes()).into_owned())
        .collect();

    // filter out items ending in .css
    let mut import_map_js_keys: Vec<&str> = import_map_keys
        .iter()
        .map(String::as_str)
        .filter(|key| !is_css(key))
        .collect();
    let import_map_css_keys: Vec<&str> = import_map_keys
        .iter()
        .map(String::as_str)
        .filter(|key| is_css(key))
        .collect();
    import_map_js_keys.sort_unstable();
    assert_eq!(
        vec![
            // 1x import from loader.js (which is aliased to @symfony/stimulus-bundle via importmap)
            "/assets/@symfony/stimulus-bundle/controllers.js",
            // 7x from "controllers" (hello is overridden)
            "/assets/controllers/bye_controller.js",
            "/assets/controllers/hello-with-dashes-controller.js",
            "/assets/controllers/hello_with_underscores-controller.js",
            "/assets/controllers/preserved-comment_controller.js",
            "/assets/controllers/subdir/deeper-controller.js",
            "/assets/controllers/subdir/deeper-with-dashes-controller.js",
            "/assets/controllers/subdir/deeper_with_underscores-controller.js",
            "/assets/controllers/typescript-controller.ts",
            // 2x from UX packages, which are enabled in controllers.json
            "/assets/fake-vendor/ux-package1/package-controller-second.js",
            "/assets/fake-vendor/ux-package2/package-hello-controller.js",
            // 4x from more-controllers
            "/assets/more-controllers/excluded-controller.js",
            "/assets/more-controllers/hello-controller.js",
            "/assets/more-controllers/minified-controller.js",
            "/assets/more-controllers/other-controller.js",
            // 5x from importmap.php
            "@hotwired/stimulus",
            "@scoped/needed-vendor",
            "@symfony/stimulus-bundle",
            "app",
            "needed-vendor",
        ],
        import_map_js_keys
    );

    // the autoimport CSS
    assert_eq!(
        vec![
            "/assets/in/asset/mapper/controller_second1.css",
            // enabled => false
            // '/assets/in/asset/mapper/controller_second2.css',
            "/assets/fake-vendor/ux-package1/styles.css",
            // 2x from importmap.php: so they should, of course, be here.
            // But our compiler should not add "path-based" entries
            // '/assets/vendor/needed-vendor/file.css',
            // '/assets/vendor/@scoped/needed-vendor/the/file2.css',
            "needed-vendor/file.css",
            "@scoped/needed-vendor/the/file2.css",
        ],
        import_map_css_keys
    );

    // "app" is the entry. So, all non-lazy controllers should be preloaded:
    let mut pre_load_hrefs: Vec<String> = crawler
        .filter(r#"link[rel="modulepreload"]"#)
        .unwrap()
        .each(|link, _| link.attr("href", None).unwrap().unwrap_or_default());
    assert_eq!(12, pre_load_hrefs.len(), "{pre_load_hrefs:?}");
    pre_load_hrefs.sort_unstable();
    for (index, prefix) in [
        (0, "/assets/@symfony/stimulus-bundle/controllers-"),
        (1, "/assets/@symfony/stimulus-bundle/loader-"),
        (3, "/assets/controllers/hello-with-dashes-controller-"),
        (4, "/assets/controllers/hello_with_underscores-controller-"),
        (5, "/assets/controllers/subdir/deeper-controller-"),
        (
            6,
            "/assets/controllers/subdir/deeper-with-dashes-controller-",
        ),
        (
            7,
            "/assets/controllers/subdir/deeper_with_underscores-controller-",
        ),
        (8, "/assets/controllers/typescript-controller-"),
        (
            9,
            "/assets/fake-vendor/ux-package2/package-hello-controller-",
        ),
        (10, "/assets/more-controllers/hello-controller-"),
        (11, "/assets/vendor/@hotwired/stimulus/stimulus.index"),
    ] {
        assert!(
            pre_load_hrefs[index].starts_with(prefix),
            "{}: {prefix}",
            pre_load_hrefs[index]
        );
    }
}
