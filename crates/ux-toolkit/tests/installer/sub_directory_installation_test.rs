//! Upstream: symfony/ux-toolkit tests/Installer/SubDirectoryInstallationTest.php

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use rstest::rstest;
use symfony_filesystem::Filesystem;
use symfony_ux_toolkit::installer::{InstallationDirectories, Installer};

use crate::support::{load_kit_at, local_kit_path, preg_match_all};

const EXTERNAL_CONTROLLERS: [&str; 1] = ["csrf-protection"];

/// The files below `directory`: their paths relative to it, with `/`.
fn find_files(directory: &Path) -> Vec<String> {
    let mut files = Vec::new();
    let mut pending = vec![directory.to_owned()];
    while let Some(current) = pending.pop() {
        let Ok(entries) = fs::read_dir(&current) else {
            continue;
        };
        for entry in entries {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else {
                let relative = path.strip_prefix(directory).unwrap();
                files.push(relative.to_str().unwrap().replace('\\', "/"));
            }
        }
    }
    files.sort();
    files
}

#[rstest]
fn testEveryReferenceResolvesOnceTheKitIsInstalledInSubDirectories(
    #[files("kits/*")]
    #[dirs]
    kit_path: PathBuf,
) {
    let kit = load_kit_at(&local_kit_path(
        kit_path.file_name().unwrap().to_str().unwrap(),
    ));
    let temp = tempfile::Builder::new()
        .prefix("ux_toolkit_test_")
        .tempdir()
        .unwrap();
    let directories = InstallationDirectories::new(
        "templates/components",
        Some("ui"),
        "assets/controllers",
        Some("ui"),
    )
    .unwrap();
    let mut installer =
        Installer::new(Filesystem::new(), Box::new(|_, _, _| Ok(true)), directories);

    for recipe in kit.get_recipes(None) {
        installer
            .install_recipe(&kit, recipe, temp.path().to_str().unwrap(), true)
            .unwrap();
    }

    let components: Vec<String> = find_files(&temp.path().join("templates/components"))
        .iter()
        .filter_map(|file| file.strip_suffix(".html.twig"))
        .map(|name| name.replace('/', ":"))
        .collect();
    // The identifiers StimulusBundle registers for the controllers found in "assets/controllers".
    let controllers: Vec<String> = find_files(&temp.path().join("assets/controllers"))
        .iter()
        .filter_map(|file| file.strip_suffix("_controller.js"))
        .map(|name| name.replace('_', "-").replace('/', "--"))
        .collect();
    assert_ne!(components.len(), 0);

    let mut unresolved = BTreeSet::new();
    for file in find_files(temp.path()) {
        if file
            .strip_suffix(".twig")
            .or_else(|| file.strip_suffix(".js"))
            .is_none()
        {
            continue;
        }
        let contents = fs::read_to_string(temp.path().join(&file)).unwrap();

        for found in preg_match_all(r"/<\/?twig:([\w:-]+)/", &contents) {
            if !found[1].starts_with("ux:") && !components.contains(&found[1]) {
                unresolved.insert(format!("{file}: component \"{}\"", found[1]));
            }
        }

        for (reference, identifier) in find_referenced_controllers(&contents) {
            if !controllers.contains(&identifier)
                && !EXTERNAL_CONTROLLERS.contains(&identifier.as_str())
            {
                unresolved.insert(format!(
                    "{file}: controller \"{identifier}\" in {reference}"
                ));
            }
        }

        // "dataset.calendarDateParam" still reads "data-calendar-date-param" once the identifier is "ui--calendar"
        let dataset = r"/\bdataset\.[a-z]\w*(?:Target|[A-Z]\w*(?:Value|Param|Class|Outlet))\b/";
        for found in preg_match_all(dataset, &contents) {
            unresolved.insert(format!("{file}: {}", found[0]));
        }
    }

    assert_eq!(unresolved, BTreeSet::new());
}

/// Where the identifier is referenced, and the identifier.
fn find_referenced_controllers(contents: &str) -> Vec<(String, String)> {
    let mut references = Vec::new();
    let values = r#"/data-controller['"]?\s*(?:~=|=|:|,)\s*(['"])(.*?)\1/s"#;
    for found in preg_match_all(values, contents) {
        for identifier in found[2].split_whitespace() {
            if !preg_match_all("/^[a-z][a-z0-9-]*$/", identifier).is_empty() {
                references.push((
                    format!("data-controller \"{}\"", found[2]),
                    identifier.to_owned(),
                ));
            }
        }
    }

    // 'data-controller': interactive ? 'dialog' : false
    let expressions = r#"/['"]data-controller['"]\s*:\s*(?!['"])([^,}]*)/"#;
    for found in preg_match_all(expressions, contents) {
        for string in preg_match_all(r#"/(['"])([a-z][a-z0-9-]*)\1/"#, &found[1]) {
            references.push((
                format!("data-controller \"{}\"", found[1].trim()),
                string[2].clone(),
            ));
        }
    }

    // "click->dialog#open" wherever it is written, as the value of an attribute or of a variable
    let mut code = contents.to_owned();
    for comment in [
        r"/\{#.*?#\}/s",
        r"/\/\*.*?\*\//s",
        r"/(?<![:\w])\/\/[^\n]*/",
    ] {
        code = preg_remove(comment, &code);
    }
    let actions = r#"/(?:->|[\s'"(\[])([a-z][a-z0-9-]*)#(?=[\w'"])/"#;
    for found in preg_match_all(actions, &code) {
        references.push((format!("action \"{}\"", found[0].trim()), found[1].clone()));
    }

    // "data-bs-target" belongs to Bootstrap, not to a Stimulus controller
    let targets = r"/(?<![\w-])data-(?!bs-)([a-z][a-z0-9-]*?)-target(?![\w-])/";
    for found in preg_match_all(targets, contents) {
        references.push((found[0].clone(), found[1].clone()));
    }

    let calls = r#"/getControllerForElementAndIdentifier\([^,()]*,\s*(['"])([\w-]+)\1/"#;
    for found in preg_match_all(calls, contents) {
        references.push((found[0].clone(), found[2].clone()));
    }
    references
}

/// `preg_replace($pattern, '', $subject)`.
fn preg_remove(pattern: &str, subject: &str) -> String {
    let mut rest = subject;
    let mut out = String::new();
    for found in preg_match_all(pattern, subject) {
        // Matches come in order, so the first occurrence in the rest is this one or equal text.
        if let Some((before, after)) = rest.split_once(found[0].as_str()) {
            out.push_str(before);
            rest = after;
        }
    }
    out + rest
}
