//! `TemplateIconFinder::icons()` on the package's fixtures, against
//! `data/template_icon_finder.json` (`scripts/record.sh
//! template-icon-finder`). Upstream tests it only through a booted
//! kernel (`WarmCacheCommandTest`, `LockIconsCommandTest`). The names are
//! compared sorted: a Finder gives files in the file system's order.
//!
//! The tests with PHPUnit's names are those of
//! tests/Unit/Finder/TemplateIconFinderTest.php.
//!
//! Upstream: symfony/ux-icons tests/Unit/Finder/TemplateIconFinderTest.php

use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::LazyLock;

use rstest::{fixture, rstest};
use serde_json::Value as Json;
use symfony_ux_icons::finder::template_icon_finder::{
    TemplateDirectories, TemplateIconFinder, filesystem_loader_paths,
};
use symfony_ux_icons::icon_finder_interface::IconFinderInterface as _;
use tempfile::TempDir;
use twig::loader::FilesystemLoader;

use crate::fixture as package_fixture;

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
            .add_path(&path(&package_fixture("templates")), "__main__")
            .unwrap();
        vec![filesystem_loader_paths(&loader)]
    })
}

/// A chain of two filesystem loaders.
fn chain() -> TemplateDirectories {
    Box::new(|| {
        vec![
            vec![path(&package_fixture("templates"))],
            vec![components()],
        ]
    })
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
    let finder = TemplateIconFinder::new(templates, path(&package_fixture(icon_dir)));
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

/// `setUp()`: a directory with `templates/` and `icons/`.
struct Root(TempDir);

impl Root {
    fn path(&self, path: &str) -> String {
        format!("{}/{path}", self.0.path().to_string_lossy())
    }

    /// `finder($loader)`, for the paths that each loader has.
    fn finder(&self, loaders: Vec<Vec<String>>) -> TemplateIconFinder {
        TemplateIconFinder::new(Box::new(move || loaders.clone()), self.path("icons"))
    }
}

#[fixture]
fn root() -> Root {
    let root = Root(TempDir::with_prefix("ux-icons-template-finder-").unwrap());
    for (file, content) in [
        (
            "templates/page.html.twig",
            r#"{{ ux_icon('lucide:star') }}<twig:ux:icon name="lucide:user" />"#,
        ),
        (
            "templates/bundles/AcmeBundle/override.html.twig",
            r#"{{ ux_icon("tabler:bell") }}"#,
        ),
        (
            "icons/logo.svg",
            r#"<svg viewBox="0 0 24 24"><path d="M0 0"/></svg>"#,
        ),
    ] {
        let file = root.0.path().join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, content).unwrap();
    }
    root
}

/// The paths of a `FilesystemLoader` with these paths and namespaces.
fn loader_paths(paths: &[(&str, &str)]) -> Vec<String> {
    let loader = FilesystemLoader::new(Vec::<String>::new(), None).unwrap();
    for (path, namespace) in paths {
        loader.add_path(path, namespace).unwrap();
    }
    filesystem_loader_paths(&loader)
}

/// The names that the finder gives, sorted.
fn found(finder: &TemplateIconFinder) -> Vec<String> {
    let mut found: Vec<String> = finder.icons().map(Result::unwrap).collect();
    found.sort();
    found
}

const ICONS: [&str; 4] = ["logo", "lucide:star", "lucide:user", "tabler:bell"];

#[rstest]
fn testFindsIconNamesAndPrefixLessLocalIcons(root: Root) {
    let templates = root.path("templates");

    assert_eq!(
        ICONS,
        *found(&root.finder(vec![loader_paths(&[(&templates, "__main__")])]))
    );
}

#[rstest]
fn testADirectoryRegisteredSeveralTimesIsScannedOnce(root: Root) {
    let templates = root.path("templates");
    let once = loader_paths(&[(&templates, "__main__")]);

    // What TwigBundle does with a bundle views directory: the same path under several namespaces
    let several = loader_paths(&[
        (&templates, "__main__"),
        (&templates, "Acme"),
        (&templates, "!Acme"),
    ]);

    assert_eq!(vec![templates], several);
    assert_eq!(
        found(&root.finder(vec![once])),
        found(&root.finder(vec![several]))
    );
}

#[rstest]
fn testATemplateNestedInTwoRegisteredDirectoriesIsScannedOnce(root: Root) {
    let templates = root.path("templates");
    let bundle = root.path("templates/bundles/AcmeBundle");
    let finder = root.finder(vec![loader_paths(&[
        (&templates, "__main__"),
        (&bundle, "Acme"),
    ])]);
    let files = finder.template_files().unwrap();

    assert_eq!(ICONS, *found(&finder));
    // Finder cannot avoid walking the nested template twice, icons() must not read it twice
    assert_eq!(3, files.len());
    assert_eq!(2, files.iter().collect::<HashSet<_>>().len());
}

#[rstest]
fn testChainLoaderDoesNotScanTheSameTemplateTwice(root: Root) {
    let templates = root.path("templates");
    let finder = root.finder(vec![
        loader_paths(&[(&templates, "__main__")]),
        loader_paths(&[(&templates, "Acme")]),
    ]);
    let files = finder.template_files().unwrap();

    assert_eq!(ICONS, *found(&finder));
    assert_eq!(4, files.len());
    assert_eq!(2, files.iter().collect::<HashSet<_>>().len());
}
