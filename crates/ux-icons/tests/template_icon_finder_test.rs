//! `TemplateIconFinder::icons()` on the package's fixtures, against
//! `data/template_icon_finder.json` (`scripts/record.sh
//! template-icon-finder`). Upstream tests it only through a booted
//! kernel (`WarmCacheCommandTest`, `LockIconsCommandTest`). The names are
//! compared sorted: a Finder gives files in the file system's order.
//!
//! Upstream: none

use std::path::Path;
use std::sync::LazyLock;

use rstest::rstest;
use serde_json::Value as Json;
use symfony_ux_icons::finder::template_icon_finder::{
    TemplateDirectories, TemplateIconFinder, filesystem_loader_paths,
};
use symfony_ux_icons::icon_finder_interface::IconFinderInterface as _;
use twig::loader::FilesystemLoader;

use crate::fixture;

static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/template_icon_finder.json"))
        .expect("data/template_icon_finder.json")
});

fn path(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// ux-twig-component's `templates/`.
fn components() -> String {
    path(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../ux-twig-component/templates"))
}

/// The test kernel's loader: the templates, and the `TwigComponent` and
/// `!TwigComponent` namespaces.
fn kernel() -> TemplateDirectories {
    Box::new(|| {
        let loader = FilesystemLoader::new(Vec::<String>::new(), None).unwrap();
        loader.add_path(&components(), "TwigComponent").unwrap();
        loader.add_path(&components(), "!TwigComponent").unwrap();
        loader
            .add_path(&path(&fixture("templates")), "__main__")
            .unwrap();
        vec![filesystem_loader_paths(&loader)]
    })
}

/// A chain of two filesystem loaders.
fn chain() -> TemplateDirectories {
    Box::new(|| vec![vec![path(&fixture("templates"))], vec![components()]])
}

/// A filesystem loader without paths.
fn no_paths() -> TemplateDirectories {
    Box::new(|| {
        let loader = FilesystemLoader::new(Vec::<String>::new(), None).unwrap();
        vec![filesystem_loader_paths(&loader)]
    })
}

#[rstest]
#[case::kernel("kernel", kernel(), "icons")]
#[case::chain("chain", chain(), "no-such-directory")]
#[case::no_paths("no_paths", no_paths(), "icons")]
fn icons(#[case] name: &str, #[case] templates: TemplateDirectories, #[case] icon_dir: &str) {
    let finder = TemplateIconFinder::new(templates, path(&fixture(icon_dir)));
    let mut found: Vec<String> = finder.icons().map(Result::unwrap).collect();
    found.sort();

    let expected: Vec<String> = DATA[name]
        .as_array()
        .expect("names")
        .iter()
        .map(|n| n.as_str().expect("name").to_owned())
        .collect();
    assert_eq!(expected, found);
}
