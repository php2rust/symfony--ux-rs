//! tests/Unit/ComponentAttributesTest.php: names and assertions are
//! PHPUnit's (`assertNull` is `None`, `(string)` is `to_html()`). The
//! anonymous classes of the test are the PHP objects below.
//!
//! Upstream: symfony/ux-twig-component tests/Unit/ComponentAttributesTest.php

use php_value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};
use rstest::{fixture, rstest};
use symfony_stimulus_bundle::dto::stimulus_attributes::StimulusAttributes;
use symfony_ux_twig_component::component_attributes::ComponentAttributes;
use twig::runtime::escaper::EscaperRuntime;
use twig::runtime::to_php_string;
use twig::{Environment, EnvironmentOptions};
use twig_html_extra::InlineStyle;
use twig_html_extra::html_attr::{ATTRIBUTE_VALUE_INTERFACE, MERGEABLE_INTERFACE};
use twig_html_extra::runtime::html_attr;

/// `new EscaperRuntime()`.
fn escaper() -> EscaperRuntime {
    EscaperRuntime::new(b"UTF-8")
}

/// `new Environment(new ArrayLoader())`.
#[fixture]
fn env() -> Environment {
    Environment::with_options(Vec::new(), EnvironmentOptions::default()).unwrap()
}

/// A PHP array with these string keys.
fn array(entries: Vec<(&str, Value)>) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(Key::from_bytes(key.as_bytes()), value);
    }
    array
}

fn s(text: &str) -> Value {
    Value::from(text)
}

fn list(items: &[&str]) -> Value {
    Value::Array(PhpArray::list(items.iter().map(|i| s(i))))
}

/// `new ComponentAttributes($attributes, new EscaperRuntime())`.
fn attributes(entries: Vec<(&str, Value)>) -> ComponentAttributes {
    ComponentAttributes::new(array(entries), escaper())
}

/// `(string) $attributes`.
fn string(attributes: &ComponentAttributes) -> String {
    String::from_utf8(attributes.to_html().unwrap().as_bytes().to_vec()).unwrap()
}

fn render(attributes: &ComponentAttributes, name: &str) -> Option<String> {
    attributes
        .render(name.as_bytes())
        .unwrap()
        .map(|v| String::from_utf8(v).unwrap())
}

/// `new class { public function __toString(): string { ... } }`.
#[derive(Debug)]
struct Stringable(&'static str);

impl PhpObject for Stringable {
    fn class(&self) -> &'static str {
        "Stringable@anonymous"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(self.0))
    }

    fn is_stringable(&self) -> bool {
        true
    }

    fn instance_of(&self, class: &str) -> bool {
        class == "Stringable"
    }
}

pub fn stringable(text: &'static str) -> Value {
    Value::new_object(Stringable(text))
}

/// `mergeableClasses()`: a minimal space-separated token list
/// implementing the Twig HTML extra merge protocol.
#[derive(Debug)]
struct MergeableClasses(Vec<Vec<u8>>);

impl MergeableClasses {
    /// `$previous instanceof self ? $previous->classes :
    /// array_filter([(string) $previous], 'strlen')`.
    fn classes_of(value: &Value) -> Vec<Vec<u8>> {
        if let Value::Object(o) = value
            && let Some(other) = o.downcast_ref::<Self>()
        {
            return other.0.clone();
        }
        let text = to_php_string(value).unwrap();
        if text.is_empty() {
            Vec::new()
        } else {
            vec![text.as_bytes().to_vec()]
        }
    }
}

impl PhpObject for MergeableClasses {
    fn class(&self) -> &'static str {
        "AttributeValueInterface@anonymous"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == ATTRIBUTE_VALUE_INTERFACE || class == MERGEABLE_INTERFACE
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let argument = arguments.first().cloned().unwrap_or(Value::Null);
        Some(Ok(match name {
            "getValue" if self.0.is_empty() => Value::Null,
            "getValue" => Value::String(PhpString::from(self.0.join(&b' '))),
            "mergeInto" => {
                let mut classes = Self::classes_of(&argument);
                classes.extend(self.0.iter().cloned());
                Value::new_object(Self(classes))
            }
            "appendFrom" => {
                let mut classes = self.0.clone();
                classes.extend(Self::classes_of(&argument));
                Value::new_object(Self(classes))
            }
            _ => return None,
        }))
    }
}

fn mergeable_classes(classes: &[&str]) -> Value {
    Value::new_object(MergeableClasses(
        classes.iter().map(|c| c.as_bytes().to_vec()).collect(),
    ))
}

#[rstest]
fn testCanConvertToString() {
    let attributes = attributes(vec![
        ("class", s("foo")),
        ("style", stringable("color:black;")),
        ("value", s("")),
        ("autofocus", Value::Bool(true)),
    ]);

    assert_eq!(
        string(&attributes),
        r#" class="foo" style="color:black;" value="" autofocus="""#
    );
}

#[rstest]
fn testNullIsOmittedNotThrown() {
    let attributes = attributes(vec![("x", Value::Null), ("class", s("foo"))]);
    assert_eq!(string(&attributes), r#" class="foo""#);
}

#[rstest]
fn testBooleanTrueRendersEmptyValue() {
    let attributes = attributes(vec![("autofocus", Value::Bool(true))]);
    assert_eq!(string(&attributes), r#" autofocus="""#);
}

#[rstest]
fn testAriaFalseRendersFalseString() {
    let attributes = attributes(vec![("aria-expanded", Value::Bool(false))]);
    assert_eq!(string(&attributes), r#" aria-expanded="false""#);
}

#[rstest]
fn testDataTrueRendersTrueString() {
    let attributes = attributes(vec![("data-open", Value::Bool(true))]);
    assert_eq!(string(&attributes), r#" data-open="true""#);
}

#[rstest]
fn testArrayValueRendersTokenList() {
    let attributes = attributes(vec![("class", list(&["a", "b"]))]);
    assert_eq!(string(&attributes), r#" class="a b""#);
}

#[rstest]
fn testEmptyRendersEmptyString() {
    let attributes = attributes(vec![]);
    assert_eq!(string(&attributes), "");
}

/// `provideParityCases()`.
#[rstest]
#[case::scalars(vec![("class", s("a b")), ("id", s("x")), ("tabindex", Value::Int(0))])]
#[case::booleans(vec![
    ("autofocus", Value::Bool(true)),
    ("disabled", Value::Bool(false)),
    ("data-open", Value::Bool(true)),
])]
#[case::aria(vec![("aria-expanded", Value::Bool(false)), ("aria-hidden", Value::Bool(true))])]
#[case::null_and_iterable(vec![("x", Value::Null), ("class", list(&["a", "b"]))])]
#[case::special_keys(vec![("@click", s("go")), (":class", s("c")), ("x-on:click", s("h"))])]
fn testOutputMatchesHtmlAttr(env: Environment, #[case] entries: Vec<(&str, Value)>) {
    let attributes = array(entries);
    let expected = html_attr(&env, &[Value::Array(attributes.clone())]).unwrap();
    let expected = if expected.is_empty() {
        String::new()
    } else {
        format!(" {}", String::from_utf8(expected).unwrap())
    };

    assert_eq!(
        string(&ComponentAttributes::new(attributes, escaper())),
        expected
    );
}

#[rstest]
fn testCanSetDefaults() {
    let attributes = attributes(vec![("class", s("foo")), ("style", s("color:black;"))]);
    let defaults = || {
        Value::Array(array(vec![
            ("class", s("bar")),
            ("style", s("font-size: 10;")),
        ]))
    };

    assert_eq!(
        attributes.defaults(&defaults()).unwrap().all(),
        array(vec![("class", s("bar foo")), ("style", s("color:black;"))])
    );
    assert_eq!(
        string(&attributes.defaults(&defaults()).unwrap()),
        r#" class="bar foo" style="color:black;""#
    );

    assert_eq!(
        ComponentAttributes::new(PhpArray::new(), escaper())
            .defaults(&Value::Array(array(vec![("class", s("foo"))])))
            .unwrap()
            .all(),
        array(vec![("class", s("foo"))])
    );
}

#[rstest]
fn testDefaultsMergesMergeableDefaultViaAppendFrom() {
    // The component default is mergeable, the caller passed a plain "class".
    let attributes = attributes(vec![("class", s("override"))]);

    let merged = attributes
        .defaults(&Value::Array(array(vec![(
            "class",
            mergeable_classes(&["base-1", "base-2"]),
        )])))
        .unwrap();

    // default (base) is on the left, caller (override) is appended on the right
    assert_eq!(string(&merged), r#" class="base-1 base-2 override""#);
    assert_eq!(
        render(&merged, "class").as_deref(),
        Some("base-1 base-2 override")
    );
}

#[rstest]
fn testDefaultsMergesMergeableCallerViaMergeInto() {
    // The caller passed a mergeable "class", the component default is a plain string.
    let attributes = attributes(vec![("class", mergeable_classes(&["override"]))]);

    let merged = attributes
        .defaults(&Value::Array(array(vec![("class", s("base"))])))
        .unwrap();

    assert_eq!(string(&merged), r#" class="base override""#);
}

#[rstest]
fn testRenderReturnsNullWhenMergeableValueResolvesToNull() {
    let attributes = attributes(vec![("class", mergeable_classes(&[]))]);

    assert_eq!(render(&attributes, "class"), None);
}

#[rstest]
fn testDefaultsMergesMergeableDefaultOnNonSpecialKey() {
    // "data-foo" is not a special key, yet a mergeable default is merged
    // instead of being overwritten by the caller's plain value.
    let attributes = attributes(vec![("data-foo", s("caller"))]);

    let merged = attributes
        .defaults(&Value::Array(array(vec![(
            "data-foo",
            mergeable_classes(&["base"]),
        )])))
        .unwrap();

    assert_eq!(render(&merged, "data-foo").as_deref(), Some("base caller"));
}

#[rstest]
fn testDefaultsMergesRealMergeableOnNonSpecialKey() {
    // Generalization with a real Twig HTML extra mergeable (InlineStyle) on "style":
    // the caller value wins conflicts, appended after the default.
    let inline_style = |rule: &str| Value::new_object(InlineStyle::new(&list(&[rule])).unwrap());
    let attributes = attributes(vec![("style", inline_style("display: block"))]);

    let merged = attributes
        .defaults(&Value::Array(array(vec![(
            "style",
            inline_style("color: red"),
        )])))
        .unwrap();

    assert_eq!(
        render(&merged, "style").as_deref(),
        Some("color: red; display: block;")
    );
}

#[rstest]
fn testCanGetOnly() {
    let attributes = attributes(vec![("class", s("foo")), ("style", s("color:black;"))]);

    assert_eq!(
        attributes.only(&[b"class"]).all(),
        array(vec![("class", s("foo"))])
    );
}

#[rstest]
fn testCanGetWithout() {
    let attributes = attributes(vec![
        ("class", s("foo")),
        ("style", s("color:black;")),
        ("data-foo", s("bar")),
    ]);

    assert_eq!(
        attributes.without(&[b"style"]).all(),
        array(vec![("class", s("foo")), ("data-foo", s("bar"))])
    );
    assert_eq!(
        attributes.without(&[b"style", b"data-foo"]).all(),
        array(vec![("class", s("foo"))])
    );
}

#[rstest]
fn testCanAddStimulusControllerViaStimulusAttributes(env: Environment) {
    let attributes = attributes(vec![
        ("class", s("foo")),
        ("data-controller", s("live")),
        ("data-live-data-value", s("{}")),
    ]);

    let stimulus_attributes = StimulusAttributes::new(&env);
    stimulus_attributes
        .add_controller(
            b"foo",
            &array(vec![
                ("name", s("ryan")),
                ("some_array", list(&["a", "b"])),
                (
                    "some_array_with_keys",
                    Value::Array(array(vec![("key1", s("value1")), ("key2", s("value2"))])),
                ),
            ]),
            &PhpArray::new(),
            &PhpArray::new(),
        )
        .unwrap();
    let attributes = attributes
        .defaults(&Value::new_object(stimulus_attributes))
        .unwrap();

    // assertEquals: the keys in any order
    let mut all: Vec<_> = attributes
        .all()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    all.sort_by(|a, b| a.0.bytes().cmp(&b.0.bytes()));
    let mut expected: Vec<_> = array(vec![
        ("class", s("foo")),
        ("data-controller", s("foo live")),
        ("data-live-data-value", s("{}")),
        ("data-foo-name-value", s("ryan")),
        ("data-foo-some-array-value", s(r#"["a","b"]"#)),
        (
            "data-foo-some-array-with-keys-value",
            s(r#"{"key1":"value1","key2":"value2"}"#),
        ),
    ])
    .iter()
    .map(|(k, v)| (k.clone(), v.clone()))
    .collect();
    expected.sort_by(|a, b| a.0.bytes().cmp(&b.0.bytes()));
    assert_eq!(all, expected);
    assert_eq!(
        string(&attributes),
        r#" data-controller="foo live" data-foo-name-value="ryan" data-foo-some-array-value="[&quot;a&quot;,&quot;b&quot;]" data-foo-some-array-with-keys-value="{&quot;key1&quot;:&quot;value1&quot;,&quot;key2&quot;:&quot;value2&quot;}" class="foo" data-live-data-value="{}""#
    );
}

#[rstest]
fn testCanAddStimulusActionViaStimulusAttributes(env: Environment) {
    let attributes = attributes(vec![("class", s("foo")), ("data-action", s("live#foo"))]);

    let stimulus_attributes = StimulusAttributes::new(&env);
    stimulus_attributes
        .add_action(b"foo", b"barMethod", None, &PhpArray::new())
        .unwrap();
    // [...$stimulusAttributes]
    let attributes = attributes
        .defaults(&Value::Array(stimulus_attributes.to_array().unwrap()))
        .unwrap();

    assert_eq!(
        attributes.all(),
        array(vec![
            ("data-action", s("foo#barMethod live#foo")),
            ("class", s("foo")),
        ])
    );
    assert_eq!(
        string(&attributes),
        r#" data-action="foo#barMethod live#foo" class="foo""#
    );
}

#[rstest]
fn testBooleanBehaviour() {
    let attributes = attributes(vec![("disabled", Value::Bool(true))]);

    assert_eq!(
        attributes.all(),
        array(vec![("disabled", Value::Bool(true))])
    );
    assert_eq!(string(&attributes), r#" disabled="""#);

    let attributes = self::attributes(vec![("disabled", Value::Bool(false))]);

    assert_eq!(
        attributes.all(),
        array(vec![("disabled", Value::Bool(false))])
    );
    assert_eq!(string(&attributes), "");
}

#[rstest]
fn testIsTraversableAndCountable() {
    let attributes = attributes(vec![("foo", s("bar"))]);

    // iterator_to_array($attributes)
    let mut iterated = PhpArray::new();
    for (key, value) in attributes.traverse().unwrap().unwrap() {
        iterated.insert(Key::from_value(&key).unwrap(), value);
    }
    assert_eq!(attributes.all(), iterated);
    assert_eq!(attributes.php_count().unwrap().unwrap(), 1);
}

#[rstest]
fn testRenderSingleAttribute() {
    let attributes = attributes(vec![("attr1", s("value1")), ("attr2", s("value2"))]);

    assert_eq!(render(&attributes, "attr1").as_deref(), Some("value1"));
    assert_eq!(render(&attributes, "attr3"), None);
}

#[rstest]
fn testRenderingSingleAttributeExcludesFromString() {
    let attributes = attributes(vec![
        ("attr1", stringable("value1")),
        ("attr2", s("value2")),
    ]);

    assert_eq!(render(&attributes, "attr1").as_deref(), Some("value1"));
    assert_eq!(string(&attributes), r#" attr2="value2""#);
}

#[rstest]
fn testRenderOmittedAttributeReturnsNull() {
    let attributes = attributes(vec![("attr1", Value::Bool(false)), ("attr2", Value::Null)]);

    assert_eq!(render(&attributes, "attr1"), None);
    assert_eq!(render(&attributes, "attr2"), None);
}

#[rstest]
fn testRenderResolvesValueLikeHtmlAttr() {
    let attributes = attributes(vec![
        ("class", list(&["a", "b"])),
        ("hidden", Value::Bool(true)),
        ("data-open", Value::Bool(true)),
        (
            "data-config",
            Value::Array(array(vec![("theme", s("dark"))])),
        ),
    ]);

    assert_eq!(render(&attributes, "class").as_deref(), Some("a b"));
    assert_eq!(render(&attributes, "hidden").as_deref(), Some(""));
    assert_eq!(render(&attributes, "data-open").as_deref(), Some("true"));
    assert_eq!(
        render(&attributes, "data-config").as_deref(),
        Some(r#"{"theme":"dark"}"#)
    );
}

#[rstest]
fn testCanCheckIfAttributeExists() {
    let attributes = attributes(vec![("foo", s("bar"))]);

    assert!(attributes.has(b"foo"));
}

#[rstest]
fn testNestedAttributes() {
    let attributes = attributes(vec![
        ("class", s("foo")),
        ("title:class", s("bar")),
        ("title:span:class", s("baz")),
    ]);

    assert_eq!(string(&attributes), r#" class="foo""#);
    assert_eq!(string(&attributes.nested(b"title")), r#" class="bar""#);
    assert_eq!(
        string(&attributes.nested(b"title").nested(b"span")),
        r#" class="baz""#
    );
    assert_eq!(string(&attributes.nested(b"invalid")), "");
}

#[rstest]
fn testPrefixedAttributes() {
    let attributes = attributes(vec![("x-click", s("x+")), ("title:x-click", s("title:x+"))]);

    assert_eq!(string(&attributes), r#" x-click="x+""#);
    assert_eq!(
        string(&attributes.nested(b"title")),
        r#" x-click="title:x+""#
    );
    assert_eq!(string(&attributes.nested(b"title").nested(b"span")), "");
    assert_eq!(string(&attributes.nested(b"invalid")), "");
}

#[rstest]
fn testConvertTrueAriaAttributeValue() {
    let attributes = attributes(vec![
        ("aria-bar", Value::Bool(false)),
        ("aria-foo", Value::Bool(true)),
        ("aria-true", s("true")),
        ("aria-false", s("false")),
        ("aria-foobar", s("foobar")),
        ("aria-number", s("1")),
    ]);

    let html = string(&attributes);
    assert!(html.contains(r#"aria-bar="false""#));
    assert!(html.contains(r#"aria-foo="true""#));
    assert!(html.contains(r#"aria-true="true""#));
    assert!(html.contains(r#"aria-false="false""#));
    assert!(html.contains(r#"aria-foobar="foobar""#));
    assert!(html.contains(r#"aria-number="1""#));

    assert_eq!(render(&attributes, "aria-foo").as_deref(), Some("true"));
    assert_eq!(render(&attributes, "aria-true").as_deref(), Some("true"));
    assert_eq!(render(&attributes, "aria-false").as_deref(), Some("false"));
    assert_eq!(
        render(&attributes, "aria-foobar").as_deref(),
        Some("foobar")
    );
    assert_eq!(render(&attributes, "aria-number").as_deref(), Some("1"));

    assert_eq!(render(&attributes, "aria-bar").as_deref(), Some("false"));
}

/// `provideSpecialSyntaxAttributeNames()`: Vue.js, then Alpine.js.
#[rstest]
#[case::vue_on("v-on:click")]
#[case::vue_at("@click")]
#[case::alpine_on("x-on:click")]
#[case::alpine_modifiers("@input.debounce.500ms")]
fn testAllowsSpecialSyntaxAttributeNames(#[case] name: &str) {
    let attributes = attributes(vec![(name, s("value"))]);

    assert_eq!(string(&attributes), format!(r#" {name}="value""#));
}

/// `nameProvider()`.
#[rstest]
// Should not escape
#[case::basic("class", "class")]
#[case::data("data-user", "data-user")]
#[case::aria("aria-label", "aria-label")]
#[case::alnum("attr123", "attr123")]
// Should escape
#[case::double_quote("\"", "&quot;")]
#[case::ampersand("&", "&amp;")]
#[case::less_than("<", "&lt;")]
#[case::greater_than(">", "&gt;")]
// Twig strict escaping
#[case::scripts("><script>", "&gt;&lt;script&gt;")]
#[case::single_quote("'", "&#x27;")]
#[case::unicode("data-🚀", "data-&#x1F680;")]
#[case::space("foo bar", "foo&#x20;bar")]
#[case::equals_sign("foo=bar", "foo&#x3D;bar")]
#[case::slash("foo/bar", "foo&#x2F;bar")]
#[case::unsafe_character_after_safe_ones(
    "data-foo_bar.baz:qux@[0]\"",
    "data-foo_bar.baz:qux@[0]&quot;"
)]
#[case::tab("foo\tbar", "foo&#x09;bar")]
#[case::null_byte("\0", "&#xFFFD;")]
#[case::delete("\x7F", "&#xFFFD;")]
#[case::only_safe_characters("a,b.c-d_e@f[g]", "a,b.c-d_e@f[g]")]
fn testEscapeName(#[case] input: &str, #[case] expected: &str) {
    let attributes = attributes(vec![(input, s("foo"))]);

    assert_eq!(string(&attributes), format!(r#" {expected}="foo""#));
}

/// `valueProvider()`.
#[rstest]
// Should not escape
#[case::plain_text("Hello", "Hello")]
#[case::numeric_value("42", "42")]
#[case::js_url("javascript:alert(1)", "javascript:alert(1)")]
// Should escape
#[case::ampersand("Hello & Welcome", "Hello &amp; Welcome")]
#[case::single_quote("O'Reilly", "O&#039;Reilly")]
#[case::double_quotes("\"Hello\"", "&quot;Hello&quot;")]
#[case::less_than("<", "&lt;")]
#[case::greater_than(">", "&gt;")]
#[case::script("<script>alert(1)</script>", "&lt;script&gt;alert(1)&lt;/script&gt;")]
#[case::inline_xss("<img src=x onerror=alert(1)>", "&lt;img src=x onerror=alert(1)&gt;")]
#[case::malicious_attr("foo=\"bar\"", "foo=&quot;bar&quot;")]
#[case::sql_injection("' OR 1=1 --", "&#039; OR 1=1 --")]
#[case::url_encoded_xss(
    "%3Cscript%3Ealert(1)%3C/script%3E",
    "%3Cscript%3Ealert(1)%3C/script%3E"
)]
fn testEscapeValue(#[case] input: &str, #[case] expected: &str) {
    let attributes = attributes(vec![("foo", s(input))]);

    assert_eq!(string(&attributes), format!(r#" foo="{expected}""#));
}

/// `new ComponentAttributes(['class' => $class], $escaper)`, rendered.
fn render_class(class: &str, escaper: EscaperRuntime) -> String {
    ComponentAttributes::new(array(vec![("class", s(class))]), escaper)
        .to_html()
        .map(|html| html.to_string_lossy().into_owned())
        .unwrap()
}

#[rstest]
// Should not escape
#[case::plain_text("Hello", "Hello")]
#[case::numeric_value("42", "42")]
#[case::js_url("javascript:alert(1)", "javascript:alert(1)")]
// Should escape
#[case::ampersand("Hello & Welcome", "Hello &amp; Welcome")]
#[case::single_quote("O'Reilly", "O&#039;Reilly")]
#[case::double_quotes("\"Hello\"", "&quot;Hello&quot;")]
#[case::less_than("<", "&lt;")]
#[case::greater_than(">", "&gt;")]
#[case::script("<script>alert(1)</script>", "&lt;script&gt;alert(1)&lt;/script&gt;")]
#[case::inline_xss("<img src=x onerror=alert(1)>", "&lt;img src=x onerror=alert(1)&gt;")]
#[case::malicious_attr("foo=\"bar\"", "foo=&quot;bar&quot;")]
#[case::sql_injection("' OR 1=1 --", "&#039; OR 1=1 --")]
#[case::url_encoded_xss(
    "%3Cscript%3Ealert(1)%3C/script%3E",
    "%3Cscript%3Ealert(1)%3C/script%3E"
)]
fn testEscapeClasses(#[case] input: &str, #[case] expected: &str) {
    assert_eq!(
        format!(" class=\"{expected}\""),
        render_class(input, escaper())
    );
}

#[rstest]
fn testEscapeTheSameClassesTwice() {
    for _ in 0..2 {
        assert_eq!(
            " class=\"[&amp;&gt;svg]:size-4\"",
            render_class("[&>svg]:size-4", escaper())
        );
    }
}

#[rstest]
#[case::utf8("UTF-8", b" class=\"caf\xEF\xBF\xBD\"")]
#[case::latin1("ISO-8859-1", b" class=\"caf\xE9\"")]
fn testEscapeClassesWithTheCharsetOfTheirEscaper(#[case] charset: &str, #[case] expected: &[u8]) {
    let mut attributes = PhpArray::new();
    attributes.insert("class", Value::String(PhpString::from(b"caf\xE9".to_vec())));

    let rendered = ComponentAttributes::new(attributes, EscaperRuntime::new(charset.as_bytes()))
        .to_html()
        .unwrap();

    assert_eq!(expected, rendered.as_bytes());
}

#[rstest]
fn testRendersIntegerName() {
    let mut attributes = PhpArray::new();
    attributes.insert(Key::Int(0), s("foo"));

    let rendered = ComponentAttributes::new(attributes, escaper())
        .to_html()
        .unwrap();

    assert_eq!(b" 0=\"foo\"", rendered.as_bytes());
}

#[rstest]
fn testThrowsOnInvalidUtf8Name() {
    let mut attributes = PhpArray::new();
    attributes.insert(Key::from_bytes(b"\xC3"), s("foo"));

    let e = ComponentAttributes::new(attributes, escaper())
        .to_html()
        .unwrap_err();

    assert_eq!("Twig\\Error\\RuntimeError", e.class());
    assert!(
        String::from_utf8_lossy(e.message())
            .contains("The string to escape is not a valid UTF-8 string.")
    );
}

#[rstest]
fn testEscapeNameWithAnotherCharset() {
    let mut attributes = PhpArray::new();
    attributes.insert(Key::from_bytes(b"data-\xE9"), s("foo"));

    let rendered = ComponentAttributes::new(attributes, EscaperRuntime::new(b"ISO-8859-1"))
        .to_html()
        .unwrap();

    assert_eq!(b" data-&#x00E9;=\"foo\"", rendered.as_bytes());
}

#[rstest]
fn testRendersStringValuesAsIs() {
    let attributes = array(vec![
        ("aria-hidden", s("true")),
        ("data-config", s("{\"a\":1}")),
        ("style", s("color:red")),
    ]);

    let rendered = ComponentAttributes::new(attributes, escaper())
        .to_html()
        .unwrap();

    assert_eq!(
        " aria-hidden=\"true\" data-config=\"{&quot;a&quot;:1}\" style=\"color:red\"",
        rendered.to_string_lossy()
    );
}
