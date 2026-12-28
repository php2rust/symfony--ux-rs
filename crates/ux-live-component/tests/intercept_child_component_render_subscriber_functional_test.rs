//! tests/Functional/EventListener/InterceptChildComponentRenderSubscriberTest.php:
//! child components a re-render skips (or re-renders) by their
//! fingerprints, through the test kernel.
//!
//! Upstream: symfony/ux-live-component tests/Functional/EventListener/InterceptChildComponentRenderSubscriberTest.php

#![expect(
    clippy::significant_drop_tightening,
    reason = "a browser keeps the test kernel until the test ends, when PHPUnit's tearDown() runs"
)]

use php_value::json::encode;
use php_value::{PhpArray, Value, php_array};
use rstest::rstest;

use crate::add_live_attributes_subscriber_test::{
    TODO_ITEM_DETERMINISTIC_PREFIX, TODO_ITEM_DETERMINISTIC_PREFIX_EMBEDDED,
};
use crate::browser::{Browser, http_build_query, json_encode};

const CLASS: &str = "Symfony\\UX\\LiveComponent\\Tests\\Functional\\EventListener\\InterceptChildComponentRenderSubscriberTest";

/// The actual ids and fingerprints that will happen inside
/// `todo_list.html.twig` if you pass in 3 "items" with data that matches
/// what's used by default in `buildUrlForTodoListComponent`.
fn actual_todo_item_fingerprints() -> Vec<(String, &'static str)> {
    vec![
        (
            format!("{TODO_ITEM_DETERMINISTIC_PREFIX}0"),
            "dSQ4+SgsF3QWeK4ngSOM1ROM50s6N1kWAK6bYW2JjZU=",
        ),
        (
            format!("{TODO_ITEM_DETERMINISTIC_PREFIX_EMBEDDED}0"),
            "sMvvf7q68tz/Cuk+vDeisDiq+7YPWzT+WZFzI37dGHY=",
        ),
        (
            format!("{TODO_ITEM_DETERMINISTIC_PREFIX}1"),
            "8AooEz36WYQyxj54BCaDm/jKbcdDdPDLaNO4/49bcQk=",
        ),
    ]
}

/// `['items' => [['text' => 'wake up'], ...]]`.
fn items() -> PhpArray {
    php_array! {
        "items" => php_array![
            php_array! { "text" => "wake up" },
            php_array! { "text" => "high five a friend" },
            php_array! { "text" => "take a nap" },
        ],
    }
}

/// `doBuildUrlForComponent($componentName, $childrenFingerprints,
/// $extraProps)`.
fn do_build_url_for_component(
    browser: &Browser,
    component_name: &str,
    children_fingerprints: &[(String, &str)],
    extra_props: &PhpArray,
) -> String {
    let mut data = items();
    for (key, value) in extra_props.iter() {
        data.insert(key.clone(), value.clone());
    }
    let component = browser.mount_component(component_name, data);
    let props = browser.dehydrate_component(&component);

    let mut query = vec![("props", json_encode(&props))];
    if !children_fingerprints.is_empty() {
        let mut children = PhpArray::new();
        for (child_id, fingerprint) in children_fingerprints {
            children.insert(
                child_id.as_str(),
                Value::Array(php_array! { "fingerprint" => *fingerprint, "tag" => "li" }),
            );
        }
        query.push(("children", json_encode(&children)));
    }

    format!("/_components/{component_name}?{}", http_build_query(&query))
}

/// `buildUrlForTodoListComponent($childrenFingerprints, $includeLiveId)`.
fn build_url_for_todo_list_component(
    browser: &Browser,
    children_fingerprints: &[(String, &str)],
    include_live_id: bool,
) -> String {
    do_build_url_for_component(
        browser,
        "todo_list",
        children_fingerprints,
        &php_array! { "includeDataLiveId" => include_live_id },
    )
}

#[test]
fn testItAllowsFullChildRenderOnMissingFingerprints() {
    let browser = Browser::new(CLASS);
    let url = build_url_for_todo_list_component(&browser, &[], false);

    browser
        .visit(&url)
        .assert_successful()
        .assert_element_count("ul li", 3)
        .assert_contains("todo item: wake up")
        .assert_contains("todo item: high five a friend");
}

#[test]
fn testItRendersEmptyElementOnMatchingFingerprintBasic() {
    let browser = Browser::new(CLASS);
    let url = build_url_for_todo_list_component(&browser, &actual_todo_item_fingerprints(), false);

    browser
        .visit(&url)
        .assert_successful()
        // we correctly know to render an li
        .assert_element_count("ul li", 3)
        .assert_not_contains("todo item");
}

#[test]
fn testItRendersEmptyElementOnMatchingFingerprintWithCustomDataLiveId() {
    let browser = Browser::new(CLASS);
    // creating fingerprints to match todo_list.html.twig
    let fingerprints: Vec<(String, &str)> = actual_todo_item_fingerprints()
        .into_iter()
        .enumerate()
        .map(|(key, (_, fingerprint))| (format!("todo-item-{}", key + 1), fingerprint))
        .collect();
    let url = build_url_for_todo_list_component(&browser, &fingerprints, true);

    browser
        .visit(&url)
        .assert_successful()
        .assert_element_count("ul li", 3)
        .assert_not_contains("todo item");
}

#[test]
fn testItRendersNewPropWhenFingerprintDoesNotMatch() {
    let browser = Browser::new(CLASS);
    let mut fingerprints = actual_todo_item_fingerprints();
    fingerprints[1].1 = "wrong fingerprint";
    fingerprints[2].1 = "wrong fingerprint";
    let url = build_url_for_todo_list_component(&browser, &fingerprints, false);

    browser
        .visit(&url)
        .assert_successful()
        .assert_element_count("ul li", 3)
        .assert_not_contains("todo item");
    let content = browser.content();

    // 1st renders empty
    // fingerprint changed in 2nd & 3rd, so it renders new fingerprint + props
    assert!(content.contains(&format!(
        "<li id=\"{TODO_ITEM_DETERMINISTIC_PREFIX}0\" data-live-preserve=\"true\"></li>"
    )));
    // new props are JUST the "textLength" + a checksum for it specifically
    assert!(content.contains(&format!(
        "<li data-live-name-value=\"todo_item\" id=\"{TODO_ITEM_DETERMINISTIC_PREFIX_EMBEDDED}0\" data-live-fingerprint-value=\"sMvvf7q68tz/Cuk+vDeisDiq+7YPWzT+WZFzI37dGHY=\" data-live-props-updated-from-parent-value=\"{{&quot;textLength&quot;:18,&quot;@checksum&quot;:&quot;fs2eYX\\/7hDlEYz4xS1LRSY0feINIpkl8VfKD2gfiBEo=&quot;}}\" data-live-preserve=\"true\"></li>"
    )), "{content}");
    assert!(content.contains(&format!(
        "<li data-live-name-value=\"todo_item\" id=\"{TODO_ITEM_DETERMINISTIC_PREFIX}1\" data-live-fingerprint-value=\"8AooEz36WYQyxj54BCaDm/jKbcdDdPDLaNO4/49bcQk=\" data-live-props-updated-from-parent-value=\"{{&quot;textLength&quot;:10,&quot;@checksum&quot;:&quot;BImBcmZcmAC51wRYM5oJ+qnLJgwYrsNHdWdryd56reg=&quot;}}\" data-live-preserve=\"true\"></li>"
    )), "{content}");
}

#[test]
fn testItUsesKeysToRenderChildrenLiveIds() {
    let browser = Browser::new(CLASS);
    let mut fingerprints: Vec<(String, &str)> = actual_todo_item_fingerprints()
        .into_iter()
        .enumerate()
        .map(|(i, (_, fingerprint))| {
            let prefix = if i % 2 == 0 {
                "live-521026374-the-key"
            } else {
                "live-4172682817-the-key"
            };
            // creating fingerprints keys to match todo_list_with_keys.html.twig
            (format!("{prefix}{i}"), fingerprint)
        })
        .collect();
    fingerprints[1].1 = "wrong fingerprint";

    let url_simple =
        do_build_url_for_component(&browser, "todo_list_with_keys", &[], &PhpArray::new());
    let url_with_changed_fingerprints = do_build_url_for_component(
        &browser,
        "todo_list_with_keys",
        &fingerprints,
        &PhpArray::new(),
    );

    browser.add_template_map(
        "4726a6e348c4496094a4d3bf3693078e",
        "components/todo_list_with_keys.html.twig",
    );

    browser
        .visit(&url_simple)
        .assert_successful()
        .assert_element_count("ul li", 3)
        // check for the id we expect based on the key
        .assert_contains("id=\"live-521026374-the-key0\"")
        .assert_not_contains("key=\"the-key0\"")
        .visit(&url_with_changed_fingerprints)
        .assert_contains("<li id=\"live-521026374-the-key0\" data-live-preserve=\"true\"></li>")
        // this one is changed, so it renders a full element
        .assert_contains("<li data-live-name-value=\"todo_item\" id=\"live-4172682817-the-key1\"");
}

#[rstest]
// XSS payloads
#[case::script_injection_via_closing_angle("li><script>window.__pwned=1</script><li")]
#[case::open_angle_bracket("<div")]
#[case::close_angle_bracket("div>")]
#[case::embedded_angle_bracket("di>v")]
#[case::attribute_injection_via_quote("li onload=\"x\"")]
#[case::attribute_injection_via_space("li onclick=x")]
// empty / whitespace
#[case::empty_string("")]
#[case::single_space(" ")]
#[case::whitespace_only("   ")]
#[case::leading_space(" div")]
#[case::trailing_space("div ")]
#[case::internal_space("di v")]
#[case::tab("di\tv")]
#[case::newline("di\nv")]
#[case::carriage_return("di\rv")]
#[case::form_feed("di\x0cv")]
// NUL byte
#[case::leading_nul("\0div")]
#[case::embedded_nul("di\0v")]
#[case::trailing_nul("div\0")]
#[case::nul_only("\0")]
// quotes
#[case::wrapped_in_double_quotes("\"div\"")]
#[case::wrapped_in_single_quotes("'div'")]
#[case::trailing_double_quote("div\"")]
#[case::trailing_single_quote("div'")]
#[case::backtick("`div`")]
// invalid start character
#[case::leading_digit("1div")]
#[case::digits_only("123")]
#[case::leading_dash("-div")]
#[case::leading_underscore("_div")]
// disallowed inner characters
#[case::underscore_inside("div_x")]
#[case::dot_inside("my.div")]
#[case::colon_namespace("svg:rect")]
#[case::slash("div/")]
#[case::leading_slash("/div")]
#[case::backslash("di\\v")]
#[case::equals_sign("div=x")]
#[case::plus_sign("di+v")]
#[case::parenthesis("div()")]
// unicode (not allowed by [a-zA-Z0-9-])
#[case::unicode_letter_accented("divé")]
#[case::unicode_latin_extended("divñ")]
#[case::unicode_math_symbol("div×")]
#[case::unicode_greek("αβγ")]
#[case::cjk("日本")]
#[case::emoji("🚀")]
#[case::unicode_non_breaking_space("di\u{a0}v")]
fn testItRejectsInvalidChildTag(#[case] tag: &str) {
    let browser = Browser::new(CLASS);
    let mut data = items();
    data.insert("includeDataLiveId", Value::Bool(false));
    let component = browser.mount_component("todo_list", data);
    let props = browser.dehydrate_component(&component);

    let children = php_array! {
        format!("{TODO_ITEM_DETERMINISTIC_PREFIX}0") => php_array! {
            "fingerprint" => "anything",
            "tag" => tag,
        },
    };

    let url = format!(
        "/_components/todo_list?{}",
        http_build_query(&[
            ("props", json_encode(&props)),
            ("children", json_encode(&children)),
        ])
    );

    browser.visit(&url);
    assert!(
        browser.status() >= 400,
        "Invalid child tag {tag:?} must be rejected."
    );
}

#[test]
fn testItKeepsTheCustomIdWhenFingerprintDoesNotMatch() {
    let browser = Browser::new(CLASS);
    // the ids set in todo_list.html.twig, with fingerprints that do not match
    let ids = ["todo-item-1", "todo-item-2", "todo-item-3"];
    let fingerprints = ids.map(|id| (id.to_owned(), "wrong fingerprint"));
    let url = build_url_for_todo_list_component(&browser, &fingerprints, true);

    browser
        .visit(&url)
        .assert_successful()
        .assert_element_count("ul li", 3)
        .assert_not_contains("todo item");
    for id in ids {
        browser.assert_see_element(&format!(
            "li#{id}[data-live-preserve][data-live-props-updated-from-parent-value]"
        ));
    }
}

#[test]
fn testItRendersNonLiveComponentsSharingALineWithALiveChild() {
    let browser = Browser::new(CLASS);
    let component = browser.mount_component(
        "todo_list_with_sibling",
        php_array! {
            "items" => php_array![
                php_array! { "text" => "wake up" },
                php_array! { "text" => "take a nap" },
            ],
        },
    );
    let props = json_encode(&browser.dehydrate_component(&component));
    let url = format!(
        "/_components/todo_list_with_sibling?{}",
        http_build_query(&[("props", props)])
    );

    let found = browser
        .visit(&url)
        .crawler()
        .filter("[data-live-name-value=\"todo_item\"]")
        .expect("filter");
    let mut children = PhpArray::new();
    for at in 0..found.count() {
        let child = found.eq(i64::try_from(at).unwrap());
        let attr = |name: &str| child.attr(name, None).expect("attr").expect("attribute");
        children.insert(
            attr("id").as_str(),
            Value::Array(php_array! {
                "fingerprint" => attr("data-live-fingerprint-value"),
                "tag" => "li",
            }),
        );
    }

    browser
        .visit(&format!(
            "{url}&{}",
            http_build_query(&[("children", json_encode(&children))])
        ))
        .assert_successful()
        .assert_element_count("ul > div", 2)
        .assert_element_count("ul > li[data-live-preserve]", 2);
}

/// `provideMalformedChildren()`: `[$id => $entry]`.
fn child(entry: impl Into<Value>) -> Value {
    Value::Array(php_array! { format!("{TODO_ITEM_DETERMINISTIC_PREFIX}0") => entry.into() })
}

#[rstest]
#[case::children_is_a_string(Value::from("foo"))]
#[case::children_is_an_integer(Value::Int(1))]
#[case::entry_is_a_string(child("foo"))]
#[case::fingerprint_is_missing(child(php_array! { "tag" => "li" }))]
#[case::fingerprint_is_an_array(
    child(php_array! { "fingerprint" => php_array!["foo"], "tag" => "li" })
)]
#[case::tag_is_missing(child(php_array! { "fingerprint" => "anything" }))]
#[case::tag_is_an_array(
    child(php_array! { "fingerprint" => "anything", "tag" => php_array!["li"] })
)]
fn testItRejectsMalformedChildrenPayloadWithABadRequest(#[case] children: Value) {
    let browser = Browser::new(CLASS);
    let component = browser.mount_component(
        "todo_list",
        php_array! {
            "items" => php_array![php_array! { "text" => "wake up" }],
            "includeDataLiveId" => false,
        },
    );
    let props = browser.dehydrate_component(&component);
    let children = encode(&children, 0, 512).unwrap().json.unwrap();

    browser
        .visit(&format!(
            "/_components/todo_list?{}",
            http_build_query(&[("props", json_encode(&props)), ("children", children)])
        ))
        .assert_status(400);
}
