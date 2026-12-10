//! Replays `data/commands.json` (`scripts/record.sh ux-icons-commands`):
//! `ux:icons:import`, `ux:icons:lock` and `ux:icons:search` run by PHP's `CommandTester` on
//! an `Iconify` whose `MockHttpClient` answers from
//! `fixtures/iconify/api.json`. The Rust commands run on the same answers
//! and must give PHP's status, display and written files. Upstream's
//! Integration tests of these commands call the live iconify.design API.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "the commands share the local registry (Arc), as PHP shares objects"
)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};
use std::{env, fs, process, str};

use php_value::json::decode_assoc;
use php_value::{PhpArray, Value, php_array};
use rstest::rstest;
use serde_json::{Map, Value as Json, json};
use symfony_cache::NullAdapter;
use symfony_console::output::output::{
    VERBOSITY_NORMAL, VERBOSITY_VERBOSE, VERBOSITY_VERY_VERBOSE,
};
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_http_client::{JsonMockResponse, MockHttpClient, MockResponse, ResponseFactory};
use symfony_ux_icons::command::import_icon_command::ImportIconCommand;
use symfony_ux_icons::command::lock_icons_command::LockIconsCommand;
use symfony_ux_icons::command::search_icon_command::SearchIconCommand;
use symfony_ux_icons::exception::Error;
use symfony_ux_icons::icon_factory::IconFactory;
use symfony_ux_icons::icon_finder_interface::{IconFinderInterface, IconNames};
use symfony_ux_icons::iconify::Iconify;
use symfony_ux_icons::registry::local_svg_icon_registry::LocalSvgIconRegistry;

use crate::fixture;

static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/commands.json")).expect("data/commands.json")
});

static API: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_slice(&fs::read(fixture("iconify/api.json")).expect("api.json"))
        .expect("api.json")
});

/// `rawurldecode()` of a query value.
fn url_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = str::from_utf8(&bytes[i + 1..i + 3]).expect("hex");
                out.push(u8::from_str_radix(hex, 16).expect("hex"));
                i += 3;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            byte => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8(out).expect("utf-8")
}

fn php(json: &Json) -> Value {
    decode_assoc(json.to_string().as_bytes(), 512, false).expect("json")
}

/// The recorder's mock API: `/collections`, and each set's icons.
fn answer(url: &str) -> symfony_http_client::Returned {
    let path_and_query = url
        .split_once("://")
        .map_or(url, |(_, rest)| rest.find('/').map_or("", |i| &rest[i..]));
    let (path, query) = path_and_query
        .split_once('?')
        .unwrap_or((path_and_query, ""));
    if path == "/collections" {
        return JsonMockResponse::new(&php(&API["collections"]), PhpArray::new())
            .expect("json")
            .into();
    }
    if path == "/search" {
        return search(query);
    }
    let prefix = &path[1..path.len() - ".json".len()];
    let Some(set) = API["sets"].get(prefix) else {
        return MockResponse::new("404", php_array!["http_code" => 404]).into();
    };
    let icons = query_value(query, "icons");
    let mut found = Map::new();
    let mut not_found = Vec::new();
    for name in icons.split(',') {
        match set["icons"].get(name) {
            Some(body) => {
                found.insert(name.to_owned(), json!({ "body": body }));
            }
            None => not_found.push(Json::from(name)),
        }
    }
    let mut data = Map::new();
    data.insert("prefix".to_owned(), Json::from(prefix));
    data.insert("icons".to_owned(), Json::Object(found));
    for key in ["width", "height"] {
        if let Some(value) = set.get(key) {
            data.insert(key.to_owned(), value.clone());
        }
    }
    if !not_found.is_empty() {
        data.insert("not_found".to_owned(), Json::Array(not_found));
    }
    JsonMockResponse::new(&php(&Json::Object(data)), PhpArray::new())
        .expect("json")
        .into()
}

/// The value of `key` in a query string.
fn query_value(query: &str, key: &str) -> String {
    query
        .split('&')
        .find_map(|pair| pair.strip_prefix(key)?.strip_prefix('='))
        .map_or_default(url_decode)
}

/// The recorder's `/search`: the names of the set that contain the query.
fn search(query: &str) -> symfony_http_client::Returned {
    let prefix = query_value(query, "prefix");
    let text = query_value(query, "query");
    let Some(names) = API["search"].get(&prefix).and_then(Json::as_array) else {
        return MockResponse::new("500", php_array!["http_code" => 500]).into();
    };
    let icons: Vec<Json> = names
        .iter()
        .filter_map(Json::as_str)
        .filter(|name| name.contains(&text))
        .map(|name| Json::from(format!("{prefix}:{name}")))
        .collect();
    let data = json!({ "icons": icons, "total": icons.len(), "limit": 64, "start": 0 });
    JsonMockResponse::new(&php(&data), PhpArray::new())
        .expect("json")
        .into()
}

fn iconify() -> Box<Iconify<NullAdapter, MockHttpClient>> {
    let client = MockHttpClient::with_factory(ResponseFactory::callback(|_, url, _| {
        Ok(answer(&String::from_utf8_lossy(url)))
    }));
    Box::new(Iconify::new(
        NullAdapter::new(),
        IconFactory::new(),
        "https://iconify.test",
        Some(client),
        None,
    ))
}

/// A new empty directory for the registry.
fn icon_dir(case: &str) -> PathBuf {
    let dir = env::temp_dir().join(format!("ux-icons-commands-{}-{case}", process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

/// The files under `dir`: relative path => contents.
fn files(dir: &Path) -> BTreeMap<String, String> {
    let mut files = BTreeMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        let Ok(entries) = fs::read_dir(&current) else {
            continue;
        };
        for entry in entries {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let relative = path
                    .strip_prefix(dir)
                    .expect("relative")
                    .to_string_lossy()
                    .replace('\\', "/");
                files.insert(relative, fs::read_to_string(&path).expect("file"));
            }
        }
    }
    files
}

/// A run as the recording writes it.
fn run(tester: &mut CommandTester, input: PhpArray, verbosity: i64, dir: &Path) -> Json {
    let status = tester
        .execute(
            input,
            ExecuteOptions {
                decorated: Some(false),
                verbosity: Some(verbosity),
                ..ExecuteOptions::default()
            },
        )
        .unwrap();
    let files: Map<String, Json> = files(dir)
        .into_iter()
        .map(|(k, v)| (k, Json::from(v)))
        .collect();
    json!({
        "status": status,
        "display": tester.get_display(false).unwrap(),
        "files": if files.is_empty() { json!([]) } else { Json::Object(files) },
    })
}

#[rstest]
#[case::can_import_icon("can_import_icon", &["uiw:dashboard"])]
#[case::invalid_icon_name("invalid_icon_name", &["something"])]
#[case::non_existent_icon_set("non_existent_icon_set", &["something:invalid"])]
#[case::non_existent_icon("non_existent_icon", &["lucide:not-existing-icon"])]
#[case::non_existent_icon_with_existent_one(
    "non_existent_icon_with_existent_one",
    &["lucide:circle", "lucide:not-existing-icon"]
)]
#[case::two_sets_and_a_duplicate(
    "two_sets_and_a_duplicate",
    &["lucide:mail", "uiw:dashboard", "lucide:circle", "lucide:mail"]
)]
fn import(#[case] case: &str, #[case] names: &[&str]) {
    let dir = icon_dir(&format!("import-{case}"));
    let registry = Arc::new(LocalSvgIconRegistry::new(
        IconFactory::new(),
        dir.to_string_lossy(),
        Vec::new(),
    ));
    let mut tester = CommandTester::new(ImportIconCommand::command(iconify(), registry).unwrap());
    let names = Value::Array(PhpArray::list(names.iter().map(|n| Value::from(*n))));
    let actual = vec![run(
        &mut tester,
        php_array!["names" => names],
        VERBOSITY_NORMAL,
        &dir,
    )];
    let _ = fs::remove_dir_all(&dir);

    assert_eq!(DATA["import"][case], Json::Array(actual));
}

/// The recorder's finder.
struct Finder;

impl IconFinderInterface for Finder {
    fn icons(&self) -> IconNames<'_> {
        Box::new(
            [
                "lucide:circle",
                "flag:eu-4x3",
                "iconamoon:3d-duotone",
                "lucide:mail",
                "og:twitter",
                "lucide:not-there",
                "user",
                "a:b:c",
            ]
            .into_iter()
            .map(|name| Ok::<_, Error>(name.to_owned())),
        )
    }
}

#[rstest]
#[case::import_found_icons(
    "import_found_icons",
    &[(false, VERBOSITY_VERY_VERBOSE), (false, VERBOSITY_NORMAL)]
)]
#[case::force_import_found_icons(
    "force_import_found_icons",
    &[(false, VERBOSITY_NORMAL), (true, VERBOSITY_VERBOSE)]
)]
fn lock(#[case] case: &str, #[case] runs: &[(bool, i64)]) {
    let dir = icon_dir(&format!("lock-{case}"));
    let registry = Arc::new(LocalSvgIconRegistry::new(
        IconFactory::new(),
        dir.to_string_lossy(),
        Vec::new(),
    ));
    let mut tester = CommandTester::new(
        LockIconsCommand::command(
            iconify(),
            registry,
            Box::new(Finder),
            php_array!["foo" => "lucide:circle", "bar" => "lu:circle-off"],
            php_array!["lu" => "lucide"],
        )
        .unwrap(),
    );
    let actual: Vec<Json> = runs
        .iter()
        .map(|&(force, verbosity)| {
            let input = if force {
                php_array!["--force" => true]
            } else {
                PhpArray::new()
            };
            run(&mut tester, input, verbosity, &dir)
        })
        .collect();
    let _ = fs::remove_dir_all(&dir);

    assert_eq!(DATA["lock"][case], Json::Array(actual));
}

#[rstest]
#[case::one_set("one_set", php_array!["prefix" => "lucide"], VERBOSITY_NORMAL, None)]
#[case::sets_matching_prefix("sets_matching_prefix", php_array!["prefix" => "box"], VERBOSITY_NORMAL, None)]
#[case::sets_matching_name("sets_matching_name", php_array!["prefix" => "ICONS"], VERBOSITY_NORMAL, None)]
#[case::no_set(
    "no_set",
    php_array!["prefix" => "nothing", "name" => "arrow"],
    VERBOSITY_NORMAL,
    None
)]
#[case::search_all_pages(
    "search_all_pages",
    php_array!["prefix" => "lucide", "name" => "arrow"],
    VERBOSITY_NORMAL,
    Some(&["yes"][..])
)]
#[case::search_first_page(
    "search_first_page",
    php_array!["prefix" => "lucide", "name" => "arrow"],
    VERBOSITY_NORMAL,
    Some(&["no"][..])
)]
#[case::search_one_page(
    "search_one_page",
    php_array!["prefix" => "lucide", "name" => "circle"],
    VERBOSITY_NORMAL,
    None
)]
#[case::search_nothing_found(
    "search_nothing_found",
    php_array!["prefix" => "lucide", "name" => "zzz"],
    VERBOSITY_NORMAL,
    None
)]
#[case::choose_set(
    "choose_set",
    php_array!["prefix" => "box", "name" => "arrow"],
    VERBOSITY_NORMAL,
    Some(&["Boxicons Brands"][..])
)]
#[case::exact_prefix(
    "exact_prefix",
    php_array!["prefix" => "boxicons", "name" => "arrow"],
    VERBOSITY_NORMAL,
    None
)]
#[case::search_error(
    "search_error",
    php_array!["prefix" => "uiw", "name" => "arrow"],
    VERBOSITY_NORMAL,
    None
)]
#[case::search_error_verbose(
    "search_error_verbose",
    php_array!["prefix" => "uiw", "name" => "arrow"],
    VERBOSITY_VERBOSE,
    None
)]
#[case::ask_prefix("ask_prefix", PhpArray::new(), VERBOSITY_NORMAL, Some(&["flag"][..]))]
fn search_command(
    #[case] case: &str,
    #[case] input: PhpArray,
    #[case] verbosity: i64,
    #[case] inputs: Option<&[&str]>,
) {
    let mut tester = CommandTester::new(SearchIconCommand::command(iconify()).unwrap());
    if let Some(inputs) = inputs {
        tester.set_inputs(inputs.iter().copied());
    }
    let status = tester
        .execute(
            input,
            ExecuteOptions {
                decorated: Some(false),
                verbosity: Some(verbosity),
                interactive: Some(inputs.is_some()),
            },
        )
        .unwrap();
    let actual = json!({ "status": status, "display": tester.get_display(false).unwrap() });

    assert_eq!(DATA["search"][case], actual);
}
