//! Port of `Symfony\UX\Css\Tests\Integration\ConfigurationTest`.
//!
//! Upstream: symfony/ux-css tests/Integration/ConfigurationTest.php

use php_value::{PhpArray, Value};
use rstest::rstest;
use symfony_ux_css::css_generator::{CssGenerator, Format};
use symfony_ux_css::engine::Engine;
use symfony_ux_css::engine::class_name_generator::ClassNameGenerator;
use symfony_ux_css::exception::Error;
use symfony_ux_css::validation::StyleValidator;

use super::test_kernel::{App, Options};
use super::{assert_contains, assert_not_contains, boot_error, hash, value};
use crate::{at, json, text};

/// `self::SPEC_CONFIG`.
const SPEC_CONFIG: &str = r##"{
    "tokens": {
        "colors": {
            "blue": {"500": "#3b82f6", "600": "#2563eb"},
            "gray": {"50": "#f9fafb", "900": "#111827"}
        },
        "spacing": {"sm": "0.5rem", "md": "1rem", "lg": "2rem"},
        "radii": {"md": "0.375rem"}
    },
    "semantic_tokens": {
        "colors": {
            "primary": "{colors.blue.500}",
            "fg": {"base": "{colors.gray.900}", "_dark": "{colors.gray.50}"}
        }
    },
    "conditions": {
        "dark": "[data-theme=dark] &",
        "expanded": "&[aria-expanded=true]",
        "print": "@media print"
    },
    "breakpoints": {"sm": "40rem", "md": "48rem", "lg": "64rem", "xl": "80rem", "2xl": "96rem"}
}"##;

/// `self::bootKernel(['ux_css' => $config])`.
fn boot(config: PhpArray) -> App {
    App::boot(Options {
        config,
        ..Options::default()
    })
    .unwrap()
}

/// `$classNameGenerator->generate($styles)`.
fn class_names(app: &App, styles: &PhpArray) -> String {
    app.service::<ClassNameGenerator>("ux_css.class_name_generator")
        .generate(styles)
        .unwrap()
}

/// `$cssGenerator->generate($styles)`.
fn css(app: &App, styles: &[PhpArray]) -> String {
    app.service::<CssGenerator>("ux_css.css_generator")
        .generate(styles, Format::Readable)
        .unwrap()
}

/// `$validator->validate($styles)`.
fn validate(app: &App, styles: &PhpArray) -> Result<(), Error> {
    app.service::<StyleValidator>("ux_css.validator")
        .validate(styles)
}

#[test]
fn testTheSpecConfigDrivesTheRuntimeClassNames() {
    let app = boot(json(SPEC_CONFIG));
    let styles = json(
        r#"{
            "p": "md",
            "_hover": {"color": "primary"},
            "_expanded": {"color": "fg"},
            "md": {"p": "lg"}
        }"#,
    );
    assert_eq!(
        "p_md hover:c_primary expanded:c_fg md:p_lg",
        class_names(&app, &styles)
    );
}

#[test]
fn testTheSpecConfigDrivesTheBuildEngine() {
    let app = boot(json(SPEC_CONFIG));
    let engine = app.service::<Engine>("ux_css.engine");

    let padding = engine
        .utilities()
        .unwrap()
        .transform("p", &Value::from("md"))
        .unwrap();
    crate::assert_same(&padding.styles, r#"{"padding": "var(--spacing-md)"}"#);
    assert_eq!(
        Some("var(--colors-blue-500)"),
        engine
            .tokens()
            .unwrap()
            .get_value("colors.primary")
            .map(text)
    );
    let config = engine.config();
    let conditions = at(config, &["conditions"]);
    assert_eq!(
        "[data-theme=dark] &",
        text(conditions.get(&"dark".into()).unwrap())
    );
    let breakpoints = at(config, &["theme", "breakpoints"]);
    assert_eq!("48rem", text(breakpoints.get(&"md".into()).unwrap()));
}

#[test]
fn testTheCssGeneratorUsesTheProjectTokens() {
    let app = boot(json(SPEC_CONFIG));
    let css = css(&app, &[json(r#"{"color": "primary"}"#)]);
    assert_contains("--colors-primary: var(--colors-blue-500);", &css);
}

#[test]
fn testEmptyConfigUsesPandaDefaults() {
    let app = boot(PhpArray::new());
    let styles = json(r#"{"display": "flex", "md": {"p": 4}}"#);
    assert_eq!("d_flex md:p_4", class_names(&app, &styles));
}

#[test]
fn testNoDefaultTokensUnlessEnabled() {
    let app = boot(PhpArray::new());
    assert_not_contains("--colors-red-500", &css(&app, &[]));
}

#[test]
fn testPandaDefaultTokensCanBeEnabled() {
    let app = boot(hash("default_tokens", "panda"));
    validate(
        &app,
        &json(r#"{"bg": "red.500", "p": "4", "rounded": "md"}"#),
    )
    .unwrap();
    let css = css(&app, &[json(r#"{"bg": "red.500"}"#)]);
    assert_contains("--colors-red-500: #ef4444;", &css);
    assert_contains("--spacing-4: 1rem;", &css);
}

#[test]
fn testAProjectTokenReplacesTheDefaultTokenWithTheSamePath() {
    let app = boot(json(
        r##"{"default_tokens": "panda", "tokens": {"colors": {"red": {"500": "#f00"}}}}"##,
    ));
    let css = css(&app, &[]);
    assert_contains("--colors-red-500: #f00;", &css);
    assert_contains("--colors-red-600: #dc2626;", &css);
}

#[rstest]
#[case::list(
    r#"{"fonts":{"sans":["Inter","sans-serif"]}}"#,
    "--fonts-sans: Inter, sans-serif;"
)]
#[case::list_in_the_value_form(
    r#"{"fonts":{"sans":{"value":["Inter","sans-serif"]}}}"#,
    "--fonts-sans: Inter, sans-serif;"
)]
#[case::shadow_list(r#"{"shadows":{"sm":["0 0 1px red"]}}"#, "--shadows-sm: 0 0 1px red;")]
fn testAListTokenOfTheProjectReplacesTheDefaultOne(#[case] tokens: &str, #[case] variable: &str) {
    let mut config = hash("default_tokens", "panda");
    config.insert("tokens", json(tokens).into());
    assert_contains(variable, &css(&boot(config), &[]));
}

#[test]
fn testTokensAcceptPandasValueForm() {
    let app = boot(json(
        r#"{
            "tokens": {"spacing": {"sm": {"value": "0.5rem", "description": "Small gaps"}}},
            "semantic_tokens": {
                "spacing": {"gutter": {"value": {"base": "{spacing.sm}", "md": "1rem"}}}
            }
        }"#,
    ));
    let css = css(&app, &[json(r#"{"p": "sm"}"#)]);
    assert_contains("--spacing-sm: 0.5rem;", &css);
    assert_contains("--spacing-gutter: var(--spacing-sm);", &css);
}

#[rstest]
#[case::not_set("null", "false")]
#[case::disabled("false", "false")]
#[case::enabled("true", "true")]
#[case::a_scope(r#"{"scope": ".reset"}"#, r#"{"scope": ".reset", "level": "parent"}"#)]
#[case::a_scope_and_a_level(
    r#"{"scope": ".reset", "level": "element"}"#,
    r#"{"scope": ".reset", "level": "element"}"#
)]
#[case::a_scope_disabled(r#"{"enabled": false, "scope": ".reset"}"#, "false")]
fn testThePreflightOptionDrivesTheBuildEngine(#[case] preflight: &str, #[case] expected: &str) {
    let app = boot(match preflight {
        "null" => PhpArray::new(),
        preflight => hash("preflight", value(preflight)),
    });
    let engine = app.service::<Engine>("ux_css.engine");
    let preflight = engine.config().get(&"preflight".into()).unwrap();
    assert!(preflight.identical(&value(expected)), "{preflight:?}");
    assert_eq!("false" != expected, engine.has_preflight());
}

#[test]
fn testThePreflightIsWrittenByTheCssGenerator() {
    let app = boot(json(
        r#"{"preflight": {"scope": ".reset", "level": "element"}}"#,
    ));
    let css = css(&app, &[]);
    assert!(
        css.starts_with("@layer reset, tokens, utilities;\n\n@layer reset {\n  .reset {\n"),
        "{css}"
    );
    assert_contains("\n  img.reset {\n", &css);
}

#[rstest]
#[case::blurs(
    r#"{"blurs":{"sm":"4px"}}"#,
    r#"{"backdropFilter":"auto","backdropBlur":"sm"}"#,
    r#"["--blurs-sm: 4px;","--backdrop-blur: blur(var(--blurs-sm));"]"#
)]
#[case::letterspacings(
    r#"{"letterSpacings":{"wide":"0.1em"}}"#,
    r#"{"letterSpacing":"wide"}"#,
    r#"["--letter-spacings-wide: 0.1em;","letter-spacing: var(--letter-spacings-wide);"]"#
)]
#[case::borders(
    r#"{"borders":{"subtle":"1px solid #e5e7eb"}}"#,
    r#"{"border":"subtle"}"#,
    r#"["--borders-subtle: 1px solid #e5e7eb;","border: var(--borders-subtle);"]"#
)]
#[case::borderwidths(
    r#"{"borderWidths":{"thin":"1px"}}"#,
    r#"{"borderWidth":"thin"}"#,
    r#"["--border-widths-thin: 1px;","border-width: var(--border-widths-thin);"]"#
)]
#[case::gradients(
    r#"{"gradients":{"sunset":"radial-gradient(circle, #f97316, #db2777)"}}"#,
    r#"{"bgRadial":"sunset"}"#,
    r#"["--gradients-sunset: radial-gradient(circle, #f97316, #db2777);"]"#
)]
#[case::opacity(
    r#"{"opacity":{"half":"0.5"}}"#,
    r#"{"opacity":"half"}"#,
    r#"["--opacity-half: 0.5;","opacity: var(--opacity-half);"]"#
)]
#[case::aspectratios(
    r#"{"aspectRatios":{"wide":"16 / 9"}}"#,
    r#"{"aspectRatio":"wide"}"#,
    r#"["--aspect-ratios-wide: 16 / 9;","aspect-ratio: var(--aspect-ratios-wide);"]"#
)]
#[case::cursor(
    r#"{"cursor":{"click":"pointer"}}"#,
    r#"{"cursor":"click"}"#,
    r#"["--cursor-click: pointer;","cursor: var(--cursor-click);"]"#
)]
#[case::assets(
    r#"{"assets":{"logo":"url(\"/images/logo.svg\")"}}"#,
    r#"{"bgImage":"logo"}"#,
    r#"["--assets-logo: url(\"/images/logo.svg\");","background-image: var(--assets-logo);"]"#
)]
#[case::containernames(
    r#"{"containerNames":{"sidebar":"sidebar"}}"#,
    r#"{"containerName":"sidebar"}"#,
    r#"["--container-names-sidebar: sidebar;","container-name: var(--container-names-sidebar);"]"#
)]
#[case::animations(
    r#"{"animations":{"spin":"spin 1s linear infinite"}}"#,
    r#"{"animation":"spin"}"#,
    r#"["--animations-spin: spin 1s linear infinite;","animation: var(--animations-spin);"]"#
)]
fn testATokenOfEachCategoryIsDeclaredAndUsed(
    #[case] tokens: &str,
    #[case] styles: &str,
    #[case] declarations: &str,
) {
    let app = boot(hash("tokens", json(tokens)));
    let styles = json(styles);
    validate(&app, &styles).unwrap();
    let css = css(&app, &[styles]);
    for declaration in json(declarations).values() {
        assert_contains(text(declaration), &css);
    }
}

#[test]
fn testASemanticTokenOfEachCategoryCanReferenceATokenOrChangeWithConditions() {
    let app = boot(json(
        r##"{
            "tokens": {
                "letterSpacings": {"wide": "0.1em"},
                "borders": {"subtle": "1px solid #e5e7eb"},
                "opacity": {"dim": 0.5}
            },
            "semantic_tokens": {
                "letterSpacings": {"heading": "{letterSpacings.wide}"},
                "borders": {
                    "card": "{borders.subtle}",
                    "accent": {
                        "base": {"width": 1, "style": "solid", "color": "#2563eb"},
                        "_dark": {"width": 2, "style": "solid", "color": "#93c5fd"}
                    }
                },
                "opacity": {"disabled": {"base": "{opacity.dim}", "_dark": "0.4"}}
            }
        }"##,
    ));
    let css = css(
        &app,
        &[json(
            r#"{"letterSpacing": "heading", "border": "accent", "opacity": "disabled"}"#,
        )],
    );
    for declaration in [
        "--letter-spacings-heading: var(--letter-spacings-wide);",
        "--borders-card: var(--borders-subtle);",
        "--borders-accent: 1px solid #2563eb;",
        "--borders-accent: 2px solid #93c5fd;",
        "--opacity-disabled: var(--opacity-dim);",
        "--opacity-disabled: 0.4;",
    ] {
        assert_contains(declaration, &css);
    }
}

#[test]
fn testPandaDefaultTokensResolveTheTokensOfTheNewCategories() {
    let app = boot(hash("default_tokens", "panda"));
    let styles = json(
        r#"{"letterSpacing": "tight", "backdropFilter": "auto", "backdropBlur": "md", "animation": "spin"}"#,
    );
    validate(&app, &styles).unwrap();
    let css = css(&app, &[styles]);
    for declaration in [
        "letter-spacing: var(--letter-spacings-tight);",
        "--backdrop-blur: blur(var(--blurs-md));",
        "--animations-spin: spin 1s linear infinite;",
        "animation: var(--animations-spin);",
    ] {
        assert_contains(declaration, &css);
    }
}

#[rstest]
#[case::border(
    r##"{"borders":{"accent":{"value":{"width":1,"style":"solid","color":"#2563eb"}}}}"##,
    "--borders-accent: 1px solid #2563eb;"
)]
#[case::gradient(r##"{"gradients":{"brand":{"value":{"type":"linear","placement":"to right","stops":["#2563eb","#db2777"]}}}}"##, "--gradients-brand: linear-gradient(to right, #2563eb, #db2777);")]
#[case::shadow(r##"{"shadows":{"card":{"value":{"offsetX":0,"offsetY":4,"blur":4,"spread":0,"color":"#0000001a"}}}}"##, "--shadows-card: 0px 4px 4px 0px #0000001a;")]
#[case::url_asset(
    r#"{"assets":{"logo":{"value":{"type":"url","value":"/images/logo.svg"}}}}"#,
    r#"--assets-logo: url("/images/logo.svg");"#
)]
#[case::svg_asset(r#"{"assets":{"dot":{"value":{"type":"svg","value":"<svg xmlns=\"http://www.w3.org/2000/svg\"><circle r=\"1\"/></svg>"}}}}"#, r#"--assets-dot: url("data:image/svg+xml,%3csvg xmlns='http://www.w3.org/2000/svg'%3e%3ccircle r='1'/%3e%3c/svg%3e");"#)]
#[case::gradient_with_stop_positions(r##"{"gradients":{"fade":{"value":{"type":"linear","placement":"to bottom","stops":[{"color":"#fff","position":0},{"color":"#000","position":100}]}}}}"##, "--gradients-fade: linear-gradient(to bottom, #fff 0px, #000 100px);")]
#[case::border_with_a_width_that_has_a_unit(
    r#"{"borders":{"thin":{"value":{"width":"0.5rem","style":"dashed","color":"red"}}}}"#,
    "--borders-thin: 0.5rem dashed red;"
)]
fn testCompositeTokensAcceptAnObjectInTheValueForm(
    #[case] tokens: &str,
    #[case] declaration: &str,
) {
    let app = boot(hash("tokens", json(tokens)));
    assert_contains(declaration, &css(&app, &[]));
}

#[test]
fn testPandaDefaultTokensIncludeBlursLetterSpacingsAspectRatiosAndBorders() {
    let app = boot(hash("default_tokens", "panda"));
    let styles = json(
        r#"{"backdropFilter": "auto", "backdropBlur": "sm", "letterSpacing": "wide", "aspectRatio": "wide", "border": "none"}"#,
    );
    validate(&app, &styles).unwrap();
    let css = css(&app, &[styles]);
    for declaration in [
        "--blurs-sm: 8px;",
        "--letter-spacings-wide: 0.025em;",
        "--aspect-ratios-wide: 16 / 9;",
        "--borders-none: none;",
    ] {
        assert_contains(declaration, &css);
    }
}

#[rstest]
#[case::list_of_values(
    r#"{"utilities":{"scrollTargetGroup":{"values":["none","auto"]}}}"#,
    r#"{"scrollTargetGroup":"auto"}"#,
    "scroll-target-group_auto",
    "scroll-target-group: auto;"
)]
#[case::class_name(
    r#"{"utilities":{"scrollTargetGroup":{"class_name":"stg"}}}"#,
    r#"{"scrollTargetGroup":"auto"}"#,
    "stg_auto",
    "scroll-target-group: auto;"
)]
#[case::map_of_names_to_css_values(
    r#"{"utilities":{"scrollTargetGroup":{"values":{"on":"auto","off":"none"}}}}"#,
    r#"{"scrollTargetGroup":"on"}"#,
    "scroll-target-group_on",
    "scroll-target-group: auto;"
)]
#[case::token_category(r#"{"tokens":{"borderWidths":{"thin":"1px"}},"utilities":{"rowRuleWidth":{"values":"borderWidths"}}}"#, r#"{"rowRuleWidth":"thin"}"#, "row-rule-width_thin", "row-rule-width: var(--border-widths-thin);")]
fn testAUtilityAddsAPropertyToTheValidatorTheRuntimeAndTheStylesheet(
    #[case] config: &str,
    #[case] styles: &str,
    #[case] class: &str,
    #[case] declaration: &str,
) {
    let app = boot(json(config));
    let styles = json(styles);
    validate(&app, &styles).unwrap();
    assert_eq!(class, class_names(&app, &styles));
    let rule = format!("  .{class} {{\n    {declaration}\n}}");
    assert_contains(&rule, &css(&app, &[styles]));
}

#[test]
fn testAUtilityOnlyAcceptsTheValuesItLists() {
    let app = boot(json(
        r#"{"utilities": {"scrollTargetGroup": {"values": ["none", "auto"]}}}"#,
    ));
    match validate(&app, &json(r#"{"scrollTargetGroup": "nope"}"#)) {
        Err(Error::InvalidStyle(message)) => assert_contains(
            r#"Invalid value "nope" for "scrollTargetGroup". Did you mean "none"?"#,
            &message,
        ),
        result => panic!("{result:?}"),
    }
}

#[test]
fn testAUtilityWithTheNameOfADefaultOneOnlyReplacesTheKeysItSets() {
    let app = boot(json(
        r#"{"utilities": {"display": {"values": ["flex", "grid"]}}}"#,
    ));
    let styles = json(r#"{"display": "grid"}"#);
    validate(&app, &styles).unwrap();
    assert_eq!("d_grid", class_names(&app, &styles));
}

#[rstest]
#[case::preflight_level_without_a_scope(
    r#"{"preflight":{"level":"element"}}"#,
    r#"The "scope" option is required when the "level" option is set."#
)]
#[case::preflight_with_an_empty_scope(
    r#"{"preflight":{"scope":""}}"#,
    r#"The path "ux_css.preflight.scope" cannot contain an empty value, but got ""."#
)]
#[case::unknown_preflight_level(r#"{"preflight":{"scope":".reset","level":"child"}}"#, r#"The value "child" is not allowed for path "ux_css.preflight.level". Permissible values: "parent", "element""#)]
#[case::unknown_token_category(
    r##"{"tokens":{"colours":{"red":"#f00"}}}"##,
    r#"Unknown token category "colours". Did you mean "colors"?"#
)]
#[case::unknown_semantic_token_category(
    r#"{"semantic_tokens":{"spacings":{"gutter":"1rem"}}}"#,
    r#"Unknown token category "spacings". Did you mean "spacing"?"#
)]
#[case::broken_reference(r##"{"tokens":{"colors":{"blue":{"500":"#00f"}}},"semantic_tokens":{"colors":{"primary":"{colors.blue.50}"}}}"##, r#"The "colors.primary" token references the unknown token "colors.blue.50". Did you mean "colors.blue.500"?"#)]
#[case::circular_reference(
    r#"{"semantic_tokens":{"colors":{"a":"{colors.b}","b":"{colors.a}"}}}"#,
    r#"Circular token reference: "colors.a -> colors.b -> colors.a"."#
)]
#[case::unknown_condition_in_a_semantic_token(r##"{"tokens":{"colors":{"white":"#fff","black":"#000"}},"semantic_tokens":{"colors":{"fg":{"base":"{colors.black}","_drak":"{colors.white}"}}}}"##, r#"The "colors.fg" token uses the unknown condition "_drak". Did you mean "_dark"?"#)]
#[case::condition_without_or(
    r#"{"conditions":{"active":".is-active"}}"#,
    r#"The "active" condition must contain "&" or start with "@", ".is-active" given."#
)]
#[case::invalid_static_css(r#"{"static_css":{"css":[{"properties":{"display":["flexx"]}}]}}"#, r#"The ux_css.static_css rules are invalid: Invalid value "flexx" for "display". Did you mean "flex"?"#)]
#[case::token_value_that_is_a_hash(
    r#"{"tokens":{"spacing":{"sm":{"value":{"min":"0.5rem"}}}}}"#,
    r#"The value of the "spacing.sm" token must be a string or a number, array given."#
)]
#[case::border_that_is_not_a_width_a_style_and_a_color(r#"{"tokens":{"borders":{"subtle":{"value":{"width":1,"style":"solid"}}}}}"#, r##"The value of the "borders.subtle" token must be a string or an object like { width: 1, style: "solid", color: "#ccc" }, {"width":1,"style":"solid"} given."##)]
#[case::asset_of_an_unknown_type(r#"{"tokens":{"assets":{"logo":{"value":{"type":"png","value":"/logo.png"}}}}}"#, r#"The value of the "assets.logo" token must be a string or an object like { type: "url", value: "/logo.svg" }, {"type":"png","value":"/logo.png"} given."#)]
#[case::gradient_without_stops(r#"{"semantic_tokens":{"gradients":{"brand":{"value":{"type":"linear","placement":"to right"}}}}}"#, r#"The value of the "gradients.brand" token must be a string or an object like { type: "linear", placement: "to right", stops: ["red", "blue"] }, {"type":"linear","placement":"to right"} given."#)]
#[case::list_in_a_category_that_takes_none(
    r#"{"tokens":{"letterSpacings":{"wide":{"value":["0.1em"]}}}}"#,
    r#"The value of the "letterSpacings.wide" token must be a string or a number, array given."#
)]
#[case::new_category_with_a_typo(
    r#"{"tokens":{"letterSpacing":{"wide":"0.1em"}}}"#,
    r#"Unknown token category "letterSpacing". Did you mean "letterSpacings"?"#
)]
#[case::unknown_token_in_a_semantic_token_of_a_new_category(
    r#"{"tokens":{"blurs":{"md":"12px"}},"semantic_tokens":{"blurs":{"glass":"{blurs.mdd}"}}}"#,
    r#"The "blurs.glass" token references the unknown token "blurs.mdd". Did you mean "blurs.md"?"#
)]
#[case::breakpoint_named_like_a_shorthand(
    r#"{"breakpoints":{"p":"40rem"}}"#,
    r#"The "p" breakpoint has the same name as a CSS property or shorthand."#
)]
#[case::breakpoint_named_like_a_utility_of_the_project(
    r#"{"utilities":{"tablet":[]},"breakpoints":{"tablet":"48rem"}}"#,
    r#"The "tablet" breakpoint has the same name as a CSS property or shorthand."#
)]
#[case::breakpoint_named_like_the_shorthand_of_a_default_utility_the_project_changes(
    r#"{"utilities":{"padding":{"class_name":"pad"}},"breakpoints":{"p":"48rem"}}"#,
    r#"The "p" breakpoint has the same name as a CSS property or shorthand."#
)]
#[case::utility_values_from_an_unknown_token_category(r#"{"utilities":{"rowRuleWidth":{"values":"borderWidth"}}}"#, r#"The "rowRuleWidth" utility takes its values from the unknown token category "borderWidth". Did you mean "borderWidths"?"#)]
#[case::utility_values_that_are_not_a_list_or_a_map_of_values(r#"{"utilities":{"scrollTargetGroup":{"values":{"on":["auto"]}}}}"#, r#"The values of the "scrollTargetGroup" utility must be a token category, a list of values or a map of names to values, {"on":["auto"]} given."#)]
fn testInvalidConfigsAreRejectedWhenTheContainerCompiles(
    #[case] config: &str,
    #[case] message: &str,
) {
    let error = boot_error(App::boot(Options {
        config: json(config),
        ..Options::default()
    }));
    assert_eq!(
        "Symfony\\Component\\Config\\Definition\\Exception\\InvalidConfigurationException",
        error.class()
    );
    assert_contains(message, &error.message());
}
