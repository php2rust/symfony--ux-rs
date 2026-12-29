//! Port of `Symfony\UX\Css\Tests\Engine\ClassNameGeneratorTest`.
//!
//! Upstream: symfony/ux-css tests/Engine/ClassNameGeneratorTest.php

use php_value::{PhpArray, PhpString, Value, php_array};
use rstest::rstest;
use symfony_ux_css::engine::class_name_generator::{ClassNameGenerator, ClassNameTables};
use symfony_ux_css::exception::Error;

use crate::{StdClass, assert_same, json};

const CONFIG: &str = r#"{
    "utilities": {
        "display": {"className": "d"},
        "color": {"className": "c"},
        "background": {"className": "bg", "shorthand": "bg"},
        "width": {"className": "w", "shorthand": "w"},
        "srOnly": {"className": "sr", "transform": {"__function": "transform"}},
        "opacity": {"className": "op"},
        "zIndex": {"className": "z"},
        "marginInline": {"className": "mx", "shorthand": ["mx", "marginX"]}
    },
    "conditions": {"hover": "&:is(:hover, [data-hover])", "dark": "[data-theme=dark] &"},
    "theme": {"breakpoints": {"sm": "640px", "md": "768px", "lg": "1024px"}}
}"#;

/// The generator of `CONFIG`, with an option.
fn generator_with(option: &str, value: impl Into<Value>) -> Result<ClassNameGenerator, Error> {
    let mut config = json(CONFIG);
    config.insert(option, value.into());
    ClassNameGenerator::from_panda_config(&config)
}

fn generator() -> ClassNameGenerator {
    ClassNameGenerator::from_panda_config(&json(CONFIG)).unwrap()
}

#[rstest]
#[case::native_property(r#"{"display":"flex"}"#, "d_flex")]
#[case::token_value(r#"{"color":"blue.300"}"#, "c_blue.300")]
#[case::utility_with_a_transform(r#"{"srOnly":true}"#, "sr_true")]
#[case::shorthand(r#"{"bg":"red"}"#, "bg_red")]
#[case::condition_in_the_value(r#"{"bg":{"_hover":"yellow.100"}}"#, "hover:bg_yellow.100")]
#[case::condition_as_key(r#"{"_hover":{"bg":"yellow.200"}}"#, "hover:bg_yellow.200")]
#[case::nested_conditions(r#"{"_hover":{"_dark":{"bg":"pink"}}}"#, "hover:dark:bg_pink")]
#[case::arbitrary_value(r##"{"color":"#fff"}"##, "c_#fff")]
#[case::arbitrary_selector(r#"{"&:data-panda":{"display":"flex"}}"#, "[&:data-panda]:d_flex")]
#[case::breakpoint(r#"{"sm":{"bg":"purple"}}"#, "sm:bg_purple")]
#[case::responsive_array(r#"{"width":["50px",null,"60px"]}"#, "w_50px md:w_60px")]
#[case::important(r#"{"color":"red !important"}"#, "c_red!")]
#[case::base_styles_go_last(r#"{"base":{"color":"red"},"display":"flex"}"#, "d_flex c_red")]
#[case::null_ignored(r#"{"color":null,"display":"flex"}"#, "d_flex")]
#[case::whitespace_collapsed(r#"{"display":"inline  flex"}"#, "d_inline_flex")]
#[case::shorthand_overrides_its_property(r#"{"width":"1px","w":"2px"}"#, "w_2px")]
#[case::conditional_value(r#"{"color":{"base":"red","md":"blue"}}"#, "c_red md:c_blue")]
#[case::breakpoint_then_condition(r#"{"md":{"_hover":{"color":"red"}}}"#, "md:hover:c_red")]
#[case::condition_then_breakpoint(r#"{"_hover":{"md":{"color":"red"}}}"#, "hover:md:c_red")]
#[case::parent_selector(r#"{"[dir=rtl] &":{"color":"red"}}"#, "[[dir=rtl]_&]:c_red")]
#[case::arbitrary_at_rule(r#"{"@media print":{"color":"red"}}"#, "[@media_print]:c_red")]
#[case::numbers(r#"{"opacity":0.5,"zIndex":10}"#, "op_0.5 z_10")]
#[case::bang_inside_a_value(r#"{"content":"\"a!b\""}"#, r#"content_"ab"!"#)]
#[case::unknown_nesting(r#"{"foo":{"bar":"x"}}"#, "bar:foo_x")]
#[case::negative_number(r#"{"mx":-2}"#, "mx_-2")]
fn testGenerateMatchesPandaRuntime(#[case] styles: &str, #[case] expected: &str) {
    assert_eq!(generator().generate(&json(styles)).unwrap(), expected);
}

#[rstest]
#[case::double_space(r#"{"display":"inline  flex"}"#, "d_inline_flex")]
#[case::tab(r#"{"display":"inline\tflex"}"#, "d_inline_flex")]
#[case::new_line(r#"{"display":"\"a b\"\n  \"c d\""}"#, r#"d_"a_b"_"c_d""#)]
#[case::no_break_space(r#"{"display":"a b"}"#, "d_a_b")]
#[case::byte_order_mark("{\"display\":\"a\u{feff}b\"}", "d_a_b")]
#[case::next_line_is_not_whitespace_in_javascript("{\"display\":\"a\u{85}b\"}", "d_a\u{85}b")]
#[case::integer(r#"{"opacity":10}"#, "op_10")]
#[case::float(r#"{"opacity":0.5}"#, "op_0.5")]
#[case::float_needing_17_digits(r#"{"opacity":0.30000000000000004}"#, "op_0.30000000000000004")]
#[case::integral_float(r#"{"opacity":1.0}"#, "op_1")]
#[case::negative_zero(r#"{"opacity":-0.0}"#, "op_0")]
#[case::true_(r#"{"opacity":true}"#, "op_true")]
#[case::false_(r#"{"opacity":false}"#, "op_false")]
#[case::responsive_list_inside_a_condition(
    r#"{"_hover":{"width":["10px",null,"30px"]}}"#,
    "hover:w_10px hover:md:w_30px"
)]
#[case::null_below_the_top_level(
    r#"{"_hover":{"color":null,"width":"1px"},"display":null}"#,
    "hover:w_1px"
)]
#[case::nested_conditions_in_both_orders(
    r#"{"md":{"_hover":{"color":"red"}},"_hover":{"md":{"color":"blue"}}}"#,
    "md:hover:c_red hover:md:c_blue"
)]
fn testValuesAreWrittenLikePandaRuntime(#[case] styles: &str, #[case] expected: &str) {
    assert_eq!(generator().generate(&json(styles)).unwrap(), expected);
}

#[rstest]
#[case::exponent("opacity", 1e21, true)]
#[case::infinity("opacity", f64::INFINITY, true)]
#[case::object("display", Value::new_object(StdClass), true)]
#[case::invalid_utf_8_with_whitespace("color", PhpString::from(&b"a \xFF b"[..]), false)]
#[case::invalid_utf_8_with_a_bang("color", PhpString::from(&b"a\xFF!"[..]), false)]
fn testInvalidValuesAreRejectedWithAnException(
    #[case] property: &str,
    #[case] value: impl Into<Value>,
    #[case] unsupported: bool,
) {
    let mut styles = PhpArray::new();
    styles.insert(property, value.into());
    let error = generator().generate(&styles).unwrap_err();
    assert_eq!(matches!(error, Error::UnsupportedStyle(_)), unsupported);
    assert_eq!(matches!(error, Error::InvalidArgument(_)), !unsupported);
}

#[test]
fn testSeparatorIsConfigurable() {
    let generator = generator_with("separator", "-").unwrap();
    let styles = php_array! { "display" => "flex" };
    assert_eq!(generator.generate(&styles).unwrap(), "d-flex");
}

#[test]
fn testPrefixIsAddedToTheClassNameButNotToTheConditions() {
    let generator = generator_with("prefix", "pd").unwrap();
    let styles = json(r#"{"display": "flex", "_hover": {"color": "red"}}"#);
    assert_eq!(
        generator.generate(&styles).unwrap(),
        "pd-d_flex hover:pd-c_red"
    );
}

#[test]
fn testTablesCanBeExportedAndReloaded() {
    let tables = generator_with("prefix", "pd").unwrap().tables().clone();
    let styles = json(r#"{"display": "flex", "_hover": {"color": "red"}, "p": {"md": 4}}"#);
    assert_eq!(
        ClassNameGenerator::new(tables).generate(&styles).unwrap(),
        "pd-d_flex hover:pd-c_red md:pd-p_4"
    );
}

#[test]
fn testItMapsEachClassToItsMergeKey() {
    let mut config = json(CONFIG);
    if let Some(Value::Array(utilities)) = config.get_mut(&"utilities".into()) {
        utilities.insert(
            "padding",
            php_array! { "className" => "p", "shorthand" => "p" }.into(),
        );
        utilities.insert(
            "paddingInline",
            php_array! { "className" => "px", "shorthand" => "px" }.into(),
        );
    }
    let generator = ClassNameGenerator::from_panda_config(&config).unwrap();
    let classes = |styles| -> Vec<(String, String)> {
        let classes = generator.classes(&json(styles)).unwrap();
        classes.into_iter().collect()
    };
    let expected = |pairs: &[(&str, &str)]| -> Vec<(String, String)> {
        let pairs = pairs.iter();
        pairs.map(|(a, b)| ((*a).into(), (*b).into())).collect()
    };
    assert_eq!(
        classes(r#"{"p": "md", "color": {"base": "primary", "_hover": "fg"}, "md": {"px": "lg"}}"#),
        expected(&[
            ("p_md", "padding"),
            ("c_primary", "color"),
            ("hover:c_fg", "hover:color"),
            ("md:px_lg", "md:paddingInline"),
        ])
    );
    assert_eq!(
        classes(r#"{"padding": "md!"}"#),
        expected(&[("p_md!", "padding")])
    );
}

#[test]
fn testHashedClassNamesAreNotSupported() {
    assert!(matches!(
        generator_with("hash", true),
        Err(Error::UnsupportedStyle(_))
    ));
}

/// Merges the hashes of a JSON list with the generator of
/// `mergeGenerator()`.
#[track_caller]
fn assert_merge(styles: &str, expected: &str) {
    let styles = json(styles);
    let styles: Vec<&PhpArray> = styles.values().filter_map(Value::as_array).collect();
    assert_same(&merge_generator().merge(&styles).unwrap(), expected);
}

#[test]
fn testMergeKeepsASingleHashAsIs() {
    assert_merge(r#"[{"px": "3"}, []]"#, r#"{"px": "3"}"#);
}

#[test]
fn testMergeNormalizesShorthandsBeforeMerging() {
    assert_merge(
        r#"[{"px": "3", "fontWeight": "bold"}, {"paddingInline": "5"}]"#,
        r#"{"paddingInline": "5", "fontWeight": "bold"}"#,
    );
}

#[test]
fn testMergeReplacesANestedHashWithAScalar() {
    assert_merge(
        r#"[{"color": {"base": "a", "_hover": "b"}}, {"color": "c"}]"#,
        r#"{"color": "c"}"#,
    );
}

#[test]
fn testMergeMergesNestedHashes() {
    assert_merge(
        r#"[{"_hover": {"color": "a"}}, {"_hover": {"bg": "b"}}]"#,
        r#"{"_hover": {"color": "a", "background": "b"}}"#,
    );
}

#[test]
fn testMergeTurnsResponsiveListsIntoBreakpoints() {
    assert_merge(
        r#"[{"p": ["1", "2"]}, {"p": {"base": "3"}}]"#,
        r#"{"padding": {"base": "3", "sm": "2"}}"#,
    );
}

#[test]
fn testMergeKeepsTheFirstPositionOfAReplacedKey() {
    assert_merge(
        r#"[{"px": "1", "py": "2"}, {"px": "3"}]"#,
        r#"{"paddingInline": "3", "paddingBlock": "2"}"#,
    );
}

#[test]
fn testMergeDropsNullsAndEmptyHashes() {
    assert_merge(r#"[{"color": "a"}, {"color": null}]"#, r#"{"color": "a"}"#);
    assert_merge(r#"[[], {"color": "a"}]"#, r#"{"color": "a"}"#);
    assert_merge("[]", "[]");
}

#[test]
fn testMergeSkipsPrototypeKeys() {
    assert_merge(
        r#"[{"color": "a"}, {"__proto__": "x", "bg": "b"}]"#,
        r#"{"color": "a", "background": "b"}"#,
    );
}

/// `mergeGenerator()`, also of `CvaRecipeTest`.
pub fn merge_generator() -> ClassNameGenerator {
    let shorthands = [
        ("px", "paddingInline"),
        ("py", "paddingBlock"),
        ("p", "padding"),
        ("bg", "background"),
    ];
    ClassNameGenerator::new(ClassNameTables {
        shorthands: shorthands
            .map(|(shorthand, property)| (shorthand.to_owned(), property.to_owned()))
            .into(),
        condition_names: ["_hover".to_owned()].into(),
        breakpoint_keys: ["base", "sm", "md"].map(str::to_owned).into(),
        ..ClassNameTables::default()
    })
}
