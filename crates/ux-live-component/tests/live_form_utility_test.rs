//! Port of tests/Unit/Util/LiveFormUtilityTest.php.
//!
//! Upstream: symfony/ux-live-component tests/Unit/Util/LiveFormUtilityTest.php

use php_value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_form::form_view::{FormView, FormViewRef};
use symfony_ux_live_component::util::live_form_utility::{
    count_values, does_form_contain_any_errors, remove_paths_not_in_data,
};

fn paths(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|&path| path.to_owned()).collect()
}

#[rstest]
#[case::it_leaves_everything_with_simple_paths(
    &["name", "price"],
    php_array!["name" => Value::Null, "price" => 20],
    &["name", "price"],
)]
#[case::it_leaves_removes_simple_path_not_present(
    &["name", "price"],
    php_array!["price" => 20],
    &["price"],
)]
#[case::it_removes_missing_deeper_path(
    &["name", "post.title"],
    php_array!["name" => "Ryan"],
    &["name"],
)]
#[case::it_removes_missing_deeper_indexed_path(
    &["name", "posts.0.title", "posts.1.title"],
    php_array![
        "name" => "Ryan",
        "posts" => php_array![1 => php_array!["title" => "1 index post"]],
    ],
    &["name", "posts.1.title"],
)]
#[case::it_removes_changed_deeper_path(
    &["name", "post.title"],
    php_array!["name" => "Ryan", "post" => 15],
    &["name"],
)]
fn testRemovePathsNotInData(
    #[case] input_paths: &[&str],
    #[case] input_data: PhpArray,
    #[case] expected_paths: &[&str],
) {
    assert_eq!(
        paths(expected_paths),
        remove_paths_not_in_data(&paths(input_paths), &input_data)
    );
}

/// `new FormView()` with `$view->vars['errors'] = $errors`.
fn view_with_errors(errors: PhpArray) -> FormViewRef {
    let view = FormView::new(None);
    view.set_var("errors", Value::Array(errors));
    view
}

/// `new FormView()` with `$view->children[] = $child`.
fn view_with_child(child: FormViewRef) -> FormViewRef {
    let view = FormView::new(None);
    view.set_child("0", child);
    view
}

#[rstest]
#[case::no_errors_key(FormView::new(None), false)]
#[case::error_is_empty(view_with_errors(PhpArray::new()), false)]
#[case::error_is_not_empty(view_with_errors(php_array!["error"]), true)]
#[case::error_is_empty_in_children(view_with_child(FormView::new(None)), false)]
#[case::error_is_not_empty_in_children(view_with_child(view_with_errors(php_array!["error"])), true)]
fn testDoesFormContainAnyErrors(#[case] form_view: FormViewRef, #[case] expected: bool) {
    assert_eq!(expected, does_form_contain_any_errors(&form_view));
}

#[rstest]
#[case::no_values(php_array![], 0)]
#[case::nested_values(
    php_array![
        "title" => "Title",
        "content" => Value::Null,
        "comments" => php_array![
            php_array!["content" => "Comment"],
            php_array![],
            php_array!["content" => ""],
        ],
    ],
    5,
)]
fn testCountValues(#[case] values: PhpArray, #[case] expected: usize) {
    assert_eq!(expected, count_values(&values));
}
