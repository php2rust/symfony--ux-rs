//! Port of `Symfony\UX\Css\Tests\CssClassListTest`.
//!
//! Upstream: symfony/ux-css tests/CssClassListTest.php

use php_value::json::encode;
use php_value::object::StdClass;
use php_value::{PhpArray, PhpObject, PhpString, Value};
use rstest::rstest;
use symfony_ux_css::css_class_list::CssClassList;
use twig::ErrorKind;

/// `new CssClassList($classes)`.
fn list(classes: &[(&str, &str)]) -> CssClassList {
    let classes = classes
        .iter()
        .map(|(class, key)| ((*class).to_owned(), (*key).to_owned()));
    CssClassList::new(classes.collect())
}

/// `(string) $list`.
fn string(list: &CssClassList) -> String {
    list.to_php_string().unwrap().to_string()
}

/// `(string) $right->mergeInto($left)`.
fn merged(right: &CssClassList, left: &CssClassList) -> String {
    string(&right.merge_into(&Value::new_object(left.clone())).unwrap())
}

#[test]
fn testItPrintsItsClassesInOrder() {
    let list = list(&[("p_md", "padding"), ("c_primary", "color")]);
    assert_eq!(string(&list), "p_md c_primary");
    assert_eq!(list.get_value(), Some(PhpString::from("p_md c_primary")));
}

#[test]
fn testAnEmptyListHasNoValue() {
    let list = list(&[]);
    assert_eq!(list.get_value(), None);
    assert_eq!(string(&list), "");
}

#[test]
fn testTwoClassesWithTheSameKeyInOneListBothStay() {
    let list = list(&[("hover:c_a", "hover:color"), ("hover:c_b", "hover:color")]);
    assert_eq!(string(&list), "hover:c_a hover:c_b");
}

#[test]
fn testTheRightListWinsPerKey() {
    let left = list(&[("p_md", "padding"), ("c_primary", "color")]);
    let right = list(&[("p_lg", "padding")]);
    assert_eq!(merged(&right, &left), "c_primary p_lg");
}

#[test]
fn testAConditionIsAnotherKey() {
    let left = list(&[("p_md", "padding")]);
    let right = list(&[("hover:p_lg", "hover:padding")]);
    assert_eq!(merged(&right, &left), "p_md hover:p_lg");
}

#[test]
fn testAShorthandAndItsLonghandAreDifferentKeys() {
    let left = list(&[("p_md", "padding")]);
    let right = list(&[("px_5", "paddingInline")]);
    assert_eq!(merged(&right, &left), "p_md px_5");
}

#[test]
fn testAnEmptyRightListKeepsTheLeftOne() {
    let left = list(&[("p_md", "padding")]);
    assert_eq!(merged(&list(&[]), &left), "p_md");
}

#[test]
fn testAPreviousStringIsKeptBefore() {
    let list = list(&[("p_lg", "padding")]);
    assert_eq!(
        string(&list.merge_into(&"card".into()).unwrap()),
        "card p_lg"
    );
}

/// A `\Stringable` of another class.
#[derive(Debug)]
struct Card;

impl PhpObject for Card {
    fn class(&self) -> &'static str {
        "Card"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some("card".into())
    }
}

#[test]
fn testAPreviousStringableIsKeptBefore() {
    let list = list(&[("p_lg", "padding")]);
    let merged = list.merge_into(&Value::new_object(Card)).unwrap();
    assert_eq!(string(&merged), "card p_lg");
}

#[test]
fn testANewStringIsAppended() {
    let list = list(&[("p_md", "padding")]);
    assert_eq!(
        string(&list.append_from(&"card".into()).unwrap()),
        "p_md card"
    );
}

#[test]
fn testStringsAreNeverDeduplicated() {
    let list = list(&[("p_md", "padding")]);
    assert_eq!(
        string(&list.append_from(&"p_md".into()).unwrap()),
        "p_md p_md"
    );
}

#[rstest]
#[case::null(Value::Null)]
#[case::a_false(Value::Bool(false))]
#[case::empty_string("".into())]
fn testEmptyValuesAreIgnored(#[case] value: Value) {
    let list = list(&[("p_md", "padding")]);
    assert_eq!(string(&list.merge_into(&value).unwrap()), "p_md");
    assert_eq!(string(&list.append_from(&value).unwrap()), "p_md");
}

#[rstest]
#[case::a_true(Value::Bool(true))]
#[case::int(Value::Int(1))]
#[case::array(PhpArray::list(["a".into()]).into())]
#[case::object(StdClass::object(PhpArray::new()))]
fn testOtherValuesCannotBeMerged(#[case] value: Value) {
    let error = list(&[("p_md", "padding")]).merge_into(&value).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Runtime);
    assert!(String::from_utf8_lossy(error.message()).contains(
        "A CssClassList can only be merged into a string, a Stringable or another CssClassList, \""
    ));
}

#[rstest]
#[case::a_true(Value::Bool(true))]
#[case::int(Value::Int(1))]
#[case::array(PhpArray::list(["a".into()]).into())]
#[case::object(StdClass::object(PhpArray::new()))]
fn testOtherValuesCannotBeAppended(#[case] value: Value) {
    let error = list(&[("p_md", "padding")])
        .append_from(&value)
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Runtime);
    assert!(String::from_utf8_lossy(error.message()).contains(
        "A CssClassList can only be appended to a string, a Stringable or another CssClassList, \""
    ));
}

#[test]
fn testMergingReturnsANewListAndKeepsBothOperands() {
    let left = list(&[("p_md", "padding"), ("c_primary", "color")]);
    let right = list(&[("p_lg", "padding")]);
    let merged = right.merge_into(&Value::new_object(left.clone())).unwrap();
    assert_ne!(left, merged);
    assert_ne!(right, merged);
    assert_eq!(string(&left), "p_md c_primary");
    assert_eq!(string(&right), "p_lg");
}

#[test]
fn testAMergedListMergesAgain() {
    let a = list(&[("p_md", "padding"), ("c_primary", "color")]);
    let b = list(&[("p_lg", "padding")]);
    let c = list(&[("c_fg", "color")]);
    let merged_b = b.merge_into(&Value::new_object(a)).unwrap();
    assert_eq!(merged(&c, &merged_b), "p_lg c_fg");
}

#[test]
fn testAListMergesIntoAListThatHoldsAString() {
    let left = list(&[("p_md", "padding")]).append_from(&"card".into());
    let right = list(&[("p_lg", "padding")]);
    assert_eq!(merged(&right, &left.unwrap()), "card p_lg");
}

#[test]
fn testAListThatHoldsAStringMergesIntoAnotherList() {
    let left = list(&[("p_md", "padding"), ("c_primary", "color")]);
    let right = list(&[("p_lg", "padding")]).append_from(&"card".into());
    assert_eq!(merged(&right.unwrap(), &left), "c_primary p_lg card");
}

#[test]
fn testItIsEncodedAsItsClassString() {
    let list = Value::new_object(list(&[("p_md", "padding")]));
    assert_eq!(encode(&list, 0, 512).unwrap().json.unwrap(), "\"p_md\"");
}
