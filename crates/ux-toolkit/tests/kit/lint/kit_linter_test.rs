//! Upstream: symfony/ux-toolkit tests/Kit/Lint/KitLinterTest.php

use rstest::rstest;
use symfony_ux_toolkit::kit::lint::checker::{
    AttributesDefaultsChecker, ComposerSymbolChecker, CopyFilesExistenceChecker, JsImportChecker,
    MissingRecipeManifestChecker, RecipeReferenceChecker, StimulusControllerChecker,
};
use symfony_ux_toolkit::kit::lint::{
    KitCheckerInterface, KitLinter, LintIssue, LintReport, LintSeverity,
};
use symfony_ux_toolkit::kit::{Kit, KitManifest};

use crate::support::{KitFiles, fixture_kit_path, load_fixture_kit};

fn lint(kit_name: &str, checker: Box<dyn KitCheckerInterface>) -> LintReport {
    KitLinter::new(vec![checker])
        .lint(&load_fixture_kit(kit_name))
        .unwrap()
}

fn find_issues<'a>(
    report: &'a LintReport,
    category: &str,
    recipe: Option<&str>,
) -> Vec<&'a LintIssue> {
    report
        .get_issues()
        .iter()
        .filter(|issue| {
            issue.category == category
                && recipe.is_none_or(|recipe| issue.recipe.as_deref() == Some(recipe))
        })
        .collect()
}

fn find_recipe_issues<'a>(report: &'a LintReport, recipe: &str) -> Vec<&'a LintIssue> {
    report
        .get_issues()
        .iter()
        .filter(|issue| issue.recipe.as_deref() == Some(recipe))
        .collect()
}

#[test]
fn testMissingRecipeManifestCheckerDetectsOrphanDirectory() {
    let report = lint("lint-broken", Box::new(MissingRecipeManifestChecker));

    let issues = find_issues(&report, "manifest.missing", None);

    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].recipe.as_deref(), Some("orphan"));
    assert_eq!(issues[0].severity, LintSeverity::Error);
}

#[test]
fn testMissingRecipeManifestCheckerIgnoresTheKitFilesDirectories() {
    let kit_files = KitFiles::new();
    let linter = KitLinter::new(vec![
        Box::new(MissingRecipeManifestChecker),
        Box::new(CopyFilesExistenceChecker),
    ]);

    let report = linter.lint(&kit_files.kit()).unwrap();

    assert_eq!(report.get_issues().len(), 0, "{:?}", report.get_issues());
}

#[test]
fn testCopyFilesExistenceCheckerDetectsMissingKitDirectory() {
    let manifest = KitManifest::from_json(
        r#"{"name": "kit", "description": "A kit", "license": "MIT", "homepage": "https://example.com", "copy-files": {"assets/missing/": "assets/missing/"}}"#,
    )
    .unwrap();
    let kit = Kit::new(fixture_kit_path("with-kit-files"), manifest).unwrap();

    let issues = CopyFilesExistenceChecker.check(&kit).unwrap();

    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].category, "copy-files.missing");
    assert_eq!(issues[0].recipe, None);
    assert_eq!(issues[0].file.as_deref(), Some("assets/missing/"));
}

#[test]
fn testCopyFilesExistenceCheckerDetectsMissingDirectory() {
    let report = lint("lint-broken", Box::new(CopyFilesExistenceChecker));

    let issues = find_issues(&report, "copy-files.missing", Some("button"));

    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].file.as_deref(), Some("missing-dir/"));
    assert_eq!(issues[0].severity, LintSeverity::Error);
}

#[test]
fn testRecipeReferenceCheckerDetectsUnknownRecipe() {
    let report = lint("lint-broken", Box::new(RecipeReferenceChecker));

    let issues = find_issues(&report, "dependencies.recipe.unknown", Some("button"));

    assert_eq!(issues.len(), 1);
    assert!(issues[0].message.contains("does-not-exist"));
}

#[rstest]
#[case::html_attribute_form("html-form-ctrl", Some("HtmlForm.html.twig"))]
#[case::twig_hash_form("hash-form-ctrl", Some("HashForm.html.twig"))]
#[case::mixed_forms_html("mixed-html", Some("Mixed.html.twig"))]
#[case::mixed_forms_hash("mixed-hash", Some("Mixed.html.twig"))]
#[case::space_separated_1st("multi-a", Some("Multi.html.twig"))]
#[case::space_separated_2nd("multi-b", Some("Multi.html.twig"))]
#[case::shipped_controller("shipped-ctrl", None)]
fn testStimulusControllerChecker(
    #[case] controller_name: &str,
    #[case] expected_file: Option<&str>,
) {
    let report = lint("lint-stimulus", Box::new(StimulusControllerChecker));

    let needle = format!("\"{controller_name}\"");
    let matching: Vec<&LintIssue> = report
        .get_issues()
        .iter()
        .filter(|issue| {
            issue.category == "stimulus.controller.missing" && issue.message.contains(&needle)
        })
        .collect();

    let Some(expected_file) = expected_file else {
        assert_eq!(
            matching,
            Vec::<&LintIssue>::new(),
            "Controller \"{controller_name}\" must NOT be reported."
        );
        return;
    };

    assert_eq!(
        matching.len(),
        1,
        "Controller \"{controller_name}\" must be reported exactly once."
    );
    assert_eq!(matching[0].severity, LintSeverity::Warning);
    assert_eq!(matching[0].recipe.as_deref(), Some("cases"));
    assert!(
        matching[0]
            .file
            .as_deref()
            .unwrap_or_default()
            .contains(expected_file)
    );
}

#[test]
fn testStimulusControllerSatisfiedByRecipeDependency() {
    let report = lint("lint-stimulus", Box::new(StimulusControllerChecker));

    assert_eq!(
        find_issues(&report, "stimulus.controller.missing", Some("uses-dep")),
        Vec::<&LintIssue>::new(),
        "Controller shipped by a recipe declared in dependencies.recipe must not be reported."
    );

    let missing_dep_issues =
        find_issues(&report, "stimulus.controller.missing", Some("missing-dep"));
    assert_eq!(
        missing_dep_issues.len(),
        1,
        "A controller not shipped by any declared recipe dependency must still be reported."
    );
    assert!(
        missing_dep_issues[0]
            .message
            .contains("not-shipped-anywhere")
    );
}

/// Asserts the issues of one recipe: none, or exactly one warning of the
/// given category whose message contains the needle.
#[track_caller]
fn assert_single_warning(issues: &[&LintIssue], recipe: &str, expected: Option<(&str, &str)>) {
    let Some((category, needle)) = expected else {
        assert_eq!(
            issues,
            &Vec::<&LintIssue>::new(),
            "Recipe \"{recipe}\" must produce no issue."
        );
        return;
    };

    assert_eq!(
        issues.len(),
        1,
        "Recipe \"{recipe}\" must produce exactly one issue."
    );
    assert_eq!(issues[0].category, category);
    assert_eq!(issues[0].severity, LintSeverity::Warning);
    assert!(
        issues[0].message.contains(needle),
        "{:?} does not contain {needle:?}",
        issues[0].message
    );
}

#[rstest]
#[case::cva_ok_declared_used("cva-ok", None)]
#[case::classes_ok_declared_used("classes-ok", None)]
#[case::merge_ok_declared_used_filter("merge-ok", None)]
#[case::icon_fn_ok_declared_used_fn("icon-fn-ok", None)]
#[case::icon_tag_ok_declared_used_tag("icon-tag-ok", None)]
#[case::attr_ok_declared_used_fn("attr-ok", None)]
#[case::map_ok_declared_used("map-ok", None)]
#[case::provide_ok_declared_used("provide-ok", None)]
#[case::inject_ok_declared_used("inject-ok", None)]
#[case::merge_declared_but_unused(
    "merge-declared-unused",
    Some(("composer.declared-but-unused", "tales-from-a-dev/twig-tailwind-extra"))
)]
#[case::icon_declared_but_unused(
    "icon-declared-unused",
    Some(("composer.declared-but-unused", "symfony/ux-icons"))
)]
#[case::map_declared_but_unused(
    "map-declared-unused",
    Some(("composer.declared-but-unused", "symfony/ux-map"))
)]
#[case::html_cva_used_but_undeclared(
    "cva-undeclared",
    Some(("composer.symbol-undeclared", "html_cva"))
)]
#[case::tailwind_merge_used_but_undeclared(
    "merge-undeclared",
    Some(("composer.symbol-undeclared", "tailwind_merge"))
)]
#[case::html_attr_fn_used_but_undeclared(
    "attr-undeclared",
    Some(("composer.symbol-undeclared", "html_attr("))
)]
#[case::twig_ux_icon_used_but_undeclared(
    "icon-tag-undeclared",
    Some(("composer.symbol-undeclared", "<twig:ux:icon"))
)]
#[case::twig_ux_map_used_but_undeclared(
    "map-undeclared",
    Some(("composer.symbol-undeclared", "<twig:ux:map"))
)]
#[case::provide_used_but_undeclared(
    "provide-undeclared",
    Some(("composer.symbol-undeclared", "provide("))
)]
#[case::html_cva_with_sufficient_version("cva-version-ok", None)]
#[case::html_cva_with_version_too_low(
    "cva-version-too-low",
    Some(("composer.symbol-version-insufficient", "need >=3.12"))
)]
#[case::html_attr_type_with_sufficient_version("attr-type-version-ok", None)]
#[case::html_attr_type_with_version_too_low(
    "attr-type-version-too-low",
    Some(("composer.symbol-version-insufficient", "need >=3.24"))
)]
fn testComposerSymbolChecker(#[case] recipe: &str, #[case] expected: Option<(&str, &str)>) {
    let report = lint("lint-composer-symbol", Box::new(ComposerSymbolChecker));

    assert_single_warning(&find_recipe_issues(&report, recipe), recipe, expected);
}

#[rstest]
#[case::npm_declared("npm-declared", None)]
#[case::importmap_declared("importmap-declared", None)]
#[case::kit_level_dependency_declared("kit-level-declared", None)]
#[case::undeclared_static_import("undeclared", Some(("js.import.undeclared", "lodash")))]
#[case::relative_paths_ignored("relative-ignored", None)]
#[case::implicit_hotwired_stimulus("implicit-stimulus", None)]
#[case::implicit_hotwired_turbo("implicit-turbo", None)]
#[case::implicit_symfony_stimulus_bundle("implicit-bundle", None)]
#[case::scoped_subpath_collapses("scoped-subpath", None)]
#[case::plain_subpath_collapses("plain-subpath", None)]
#[case::dynamic_import_detected("dynamic-import", Some(("js.import.undeclared", "lodash")))]
#[case::require_detected("require-import", Some(("js.import.undeclared", "lodash")))]
#[case::imports_in_ts_scanned("ts-file", Some(("js.import.undeclared", "lodash")))]
#[case::imports_in_mjs_scanned("mjs-file", Some(("js.import.undeclared", "lodash")))]
#[case::recipe_without_assets_dir("no-assets", None)]
#[case::noise_in_strings_and_comments("import-in-string-noise", None)]
#[case::export_from_re_export("export-re-export", Some(("js.import.undeclared", "lodash")))]
fn testJsImportChecker(#[case] recipe: &str, #[case] expected: Option<(&str, &str)>) {
    let report = lint("lint-js-import", Box::new(JsImportChecker));

    assert_single_warning(&find_recipe_issues(&report, recipe), recipe, expected);
}

#[rstest]
#[case::controller_action_type_is_valid("ValidControllerAction.html.twig", 0)]
#[case::data_slot_in_defaults_tailwind("DataSlotInDefaults.html.twig", 1)]
#[case::aria_in_defaults_tailwind("AriaInDefaults.html.twig", 1)]
#[case::aria_label_in_defaults_tailwind_is_valid("AriaLabelInDefaults.html.twig", 0)]
#[case::stimulus_value_in_defaults_tailwind("StimulusValueInDefaults.html.twig", 1)]
#[case::state_data_in_defaults_tailwind("StateDataInDefaults.html.twig", 1)]
#[case::class_aria_in_defaults_non_tailwind_is_ignored("NonTailwindClassInDefaults.html.twig", 0)]
#[case::data_slot_in_defaults_non_tailwind_still_flagged("NonTailwindDataSlot.html.twig", 1)]
fn testAttributesDefaultsChecker(#[case] file: &str, #[case] expected_count: usize) {
    let report = lint(
        "lint-attributes-defaults",
        Box::new(AttributesDefaultsChecker),
    );

    let matching: Vec<&LintIssue> = report
        .get_issues()
        .iter()
        .filter(|issue| {
            issue.category.starts_with("component.attributes.")
                && issue.file.as_deref().is_some_and(|f| f.contains(file))
        })
        .collect();

    assert_eq!(
        matching.len(),
        expected_count,
        "File \"{file}\" must produce {expected_count} issue(s)."
    );
    for issue in matching {
        assert_eq!(issue.severity, LintSeverity::Error);
        assert_eq!(issue.recipe.as_deref(), Some("cases"));
    }
}
