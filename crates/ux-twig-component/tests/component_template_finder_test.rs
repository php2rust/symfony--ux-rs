//! tests/Unit/ComponentTemplateFinderTest.php: names and assertions are
//! PHPUnit's (`assertNull` is `None`).
//!
//! Upstream: symfony/ux-twig-component tests/Unit/ComponentTemplateFinderTest.php

use rstest::rstest;
use symfony_ux_twig_component::component_template_finder::ComponentTemplateFinder;
use symfony_ux_twig_component::component_template_finder_interface::ComponentTemplateFinderInterface;
use twig::loader::{ArrayLoader, FilesystemLoader};

/// `createLoader()`: each template named after itself.
fn create_loader(templates: &[&str]) -> ArrayLoader {
    ArrayLoader::new(templates.iter().map(|t| (*t, *t)))
}

fn find(finder: &impl ComponentTemplateFinderInterface, name: &str) -> Option<String> {
    finder
        .find_anonymous_component_template(name.as_bytes())
        .unwrap()
        .map(|t| String::from_utf8(t).unwrap())
}

#[rstest]
fn testFindTemplate() {
    let loader = create_loader(&[
        "components/aa.html.twig",
        "components/aa:bb.html.twig",
        "components/bb.html.twig",
        "components/aa/bb.html.twig",
        "b",
        "components/b",
        "components/b.html.twig",
        "components/c",
    ]);
    let finder = ComponentTemplateFinder::new(loader, "components");

    assert_eq!(
        Some("components/aa.html.twig".to_owned()),
        find(&finder, "aa")
    );
    assert_eq!(
        Some("components/aa/bb.html.twig".to_owned()),
        find(&finder, "aa:bb")
    );
    assert_eq!(
        Some("components/b.html.twig".to_owned()),
        find(&finder, "b")
    );

    assert_eq!(None, find(&finder, "b.html.twig"));
    assert_eq!(None, find(&finder, "components:b"));
    assert_eq!(None, find(&finder, "c"));
}

#[rstest]
fn testFindTemplateWithinDirectory() {
    let loader = create_loader(&[
        "bar.html.twig",
        "foo/bar.html.twig",
        "bar/foo/bar.html.twig",
        "foo/foo/bar.html.twig",
        "foo/qux/index.html.twig",
        "foo/foo/baz/index.html.twig",
    ]);
    let finder = ComponentTemplateFinder::new(loader, "foo");

    assert_eq!(Some("foo/bar.html.twig".to_owned()), find(&finder, "bar"));
    assert_eq!(
        Some("foo/foo/bar.html.twig".to_owned()),
        find(&finder, "foo:bar")
    );
    assert_eq!(
        Some("foo/foo/bar.html.twig".to_owned()),
        find(&finder, "foo:bar")
    );

    assert_eq!(
        Some("foo/qux/index.html.twig".to_owned()),
        find(&finder, "qux")
    );
    assert_eq!(
        Some("foo/foo/baz/index.html.twig".to_owned()),
        find(&finder, "foo:baz")
    );
}

#[rstest]
fn testFindTemplateFromExternalBundle() {
    let loader = create_loader(&[
        "@Acme/components/Button.html.twig",
        "@Acme/components/Alert.html.twig",
        "@Acme/components/Menu/index.html.twig",
        "@Acme/components/Button/Primary.html.twig",
        "@Acme/components/Button/Secondary/index.html.twig",
        "@Acme/components/Card/Header/index.html.twig",
        "@Acme/components/Index.html.twig",
        "@Acme/components/Index/index.html.twig",
        "@Acme/components/index.html.twig",
        "@Acme/components/index/index.html.twig",
        "@Acme/components/Foo/Index.html.twig",
        "@Acme/components/Foo/Index/index.html.twig",
        "@Acme/components/Foo/index.html.twig",
        "@Acme/components/Foo/index/index.html.twig",
        "@Acme/components/Index/Index.html.twig",
        "@Acme/components/Index/Index/index.html.twig",
        "@Acme/components/Index/index.html.twig",
    ]);
    let finder = ComponentTemplateFinder::new(loader, "components");
    let some = |t: &str| Some(t.to_owned());

    // Regular .html.twig files from external bundles
    assert_eq!(
        some("@Acme/components/Button.html.twig"),
        find(&finder, "Acme:Button")
    );
    assert_eq!(
        some("@Acme/components/Alert.html.twig"),
        find(&finder, "Acme:Alert")
    );

    // index.html.twig files from external bundles
    assert_eq!(
        some("@Acme/components/Menu/index.html.twig"),
        find(&finder, "Acme:Menu")
    );

    // Nested components with regular .html.twig
    assert_eq!(
        some("@Acme/components/Button/Primary.html.twig"),
        find(&finder, "Acme:Button:Primary")
    );

    // Nested components with index.html.twig
    assert_eq!(
        some("@Acme/components/Button/Secondary/index.html.twig"),
        find(&finder, "Acme:Button:Secondary")
    );
    assert_eq!(
        some("@Acme/components/Card/Header/index.html.twig"),
        find(&finder, "Acme:Card:Header")
    );

    // Edge cases: Component named "Index" (capitalized)
    assert_eq!(
        some("@Acme/components/Index.html.twig"),
        find(&finder, "Acme:Index")
    );

    // Edge cases: Component named "index" (lowercase)
    assert_eq!(
        some("@Acme/components/index.html.twig"),
        find(&finder, "Acme:index")
    );

    // Edge cases: Nested component Acme:Foo:Index
    assert_eq!(
        some("@Acme/components/Foo/Index.html.twig"),
        find(&finder, "Acme:Foo:Index")
    );

    // Edge cases: Acme:Foo:index
    assert_eq!(
        some("@Acme/components/Foo/index.html.twig"),
        find(&finder, "Acme:Foo")
    );
    assert_eq!(
        some("@Acme/components/Foo/index.html.twig"),
        find(&finder, "Acme:Foo:index")
    );

    // Edge cases: Acme:Index:index (directory "Index" with component "index")
    assert_eq!(
        some("@Acme/components/Index/index.html.twig"),
        find(&finder, "Acme:Index:index")
    );

    // Edge cases: Acme:Index:Index (directory "Index" with component "Index")
    assert_eq!(
        some("@Acme/components/Index/Index.html.twig"),
        find(&finder, "Acme:Index:Index")
    );

    // Non-existent components
    assert_eq!(None, find(&finder, "Acme:NonExistent"));
    assert_eq!(None, find(&finder, "Acme:Button:NonExistent"));

    // Test case: Acme:Index should match Index/index.html.twig when Index.html.twig doesn't exist
    let loader_without_index_html = create_loader(&["@Acme/components/Index/index.html.twig"]);
    let finder_without_index_html =
        ComponentTemplateFinder::new(loader_without_index_html, "components");
    assert_eq!(
        some("@Acme/components/Index/index.html.twig"),
        find(&finder_without_index_html, "Acme:Index")
    );
}

#[rstest]
fn testFindTemplateFromExternalBundleWithPrecedence() {
    let loader = create_loader(&[
        "@Acme/components/Button.html.twig",
        "@Acme/components/Button/index.html.twig",
        "@Acme/components/Menu.html.twig",
        "@Acme/components/Menu/index.html.twig",
    ]);
    let finder = ComponentTemplateFinder::new(loader, "components");

    // Regular .html.twig should take precedence over index.html.twig
    assert_eq!(
        Some("@Acme/components/Button.html.twig".to_owned()),
        find(&finder, "Acme:Button")
    );
    assert_eq!(
        Some("@Acme/components/Menu.html.twig".to_owned()),
        find(&finder, "Acme:Menu")
    );
}

#[rstest]
#[case::parent_segment("../admin/panel")]
#[case::parent_segment_alone("..")]
#[case::colon_separated_parent_segment("a:..:b")]
#[case::leading_colon_separated_parent_segment("..:admin:panel")]
#[case::trailing_parent_segment("a:..")]
#[case::slash_separated_parent_segment("a/../b")]
#[case::backslash_separated_parent_segment(r"..\admin\panel")]
#[case::leading_slash("/x")]
#[case::leading_colon(":x")]
#[case::slash_only("/")]
fn testDoNotFindTemplateOutsideOfTheComponentsDirectory(#[case] name: &str) {
    let loader = create_loader(&[
        "components/../admin/panel.html.twig",
        "components/a/../b.html.twig",
        "components/b.html.twig",
        "components//x.html.twig",
        "components/x.html.twig",
        "admin/panel.html.twig",
    ]);
    let finder = ComponentTemplateFinder::new(loader, "components");

    assert_eq!(None, find(&finder, name));
}

#[rstest]
fn testDoNotFindTemplateOutsideOfTheComponentsDirectoryWithFilesystemLoader() {
    let loader = FilesystemLoader::new(
        [concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/templates"
        )],
        None,
    )
    .unwrap();
    let finder = ComponentTemplateFinder::new(loader, "components");

    assert_eq!(None, find(&finder, "../base"));
}

#[rstest]
fn testFindTemplateWithDotsInSegment() {
    let finder = ComponentTemplateFinder::new(
        create_loader(&["components/a..b.html.twig", "components/a/.b.html.twig"]),
        "components",
    );

    assert_eq!(
        Some("components/a..b.html.twig".to_owned()),
        find(&finder, "a..b")
    );
    assert_eq!(
        Some("components/a/.b.html.twig".to_owned()),
        find(&finder, "a:.b")
    );
}
