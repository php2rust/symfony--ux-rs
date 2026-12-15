//! Upstream: symfony/ux-toolkit tests/AssertTest.php

use rstest::rstest;
use symfony_ux_toolkit::Assert;

use crate::support::{INVALID_ARGUMENT, assert_error};

#[rstest]
#[case("my-kit")]
#[case("my-kit-with-dashes")]
#[case("1-my-kit")]
#[case("my-kit-1")]
#[case("my-kit-1-with-dashes")]
#[case("Shadcn UI")]
#[case("Shadcn UI-1")]
#[case("a")]
#[case("1")]
#[case(&format!("a{}a", "-".repeat(61)))]
#[case("abc123")]
#[case("123abc")]
#[case("a1b2c3")]
#[case("a-b-c")]
#[case("a1-b2-c3")]
#[case("A1-B2-C3")]
#[case("my_kit")]
fn testValidKitName(#[case] name: &str) {
    Assert::kit_name(name).unwrap();
}

#[rstest]
#[case("my-kit-")]
#[case("my-kit/qsd")]
#[case("")]
#[case("-my-kit")]
#[case("my-kit-")]
#[case("my.kit")]
#[case("my@kit")]
#[case(&format!("a{}a", "-".repeat(62)))]
#[case("-abc")]
#[case("@abc")]
#[case(".abc")]
fn testInvalidKitName(#[case] name: &str) {
    assert_error(
        Assert::kit_name(name),
        INVALID_ARGUMENT,
        &format!("Invalid kit name \"{name}\"."),
    );
}

#[rstest]
#[case("Table")]
#[case("TableBody")]
#[case("Table:Body")]
#[case("Table:Body:Header")]
#[case("MyComponent")]
#[case("MyComponent:SubComponent")]
#[case("A")]
#[case("A:B")]
#[case("Component123")]
#[case("Component123:Sub456")]
fn testValidComponentName(#[case] name: &str) {
    Assert::component_name(name).unwrap();
}

#[rstest]
#[case("")]
#[case("table-body")]
#[case("table_body")]
#[case("table.body")]
#[case("table@body")]
#[case("table/body")]
#[case(":Table")]
#[case("123Table")]
#[case("@Table")]
#[case("Table:")]
#[case("Table::Body")]
#[case(":Table:Body")]
#[case("table")]
#[case("table:Body")]
#[case("123")]
#[case("123:456")]
fn testInvalidComponentName(#[case] name: &str) {
    assert_error(
        Assert::component_name(name),
        INVALID_ARGUMENT,
        &format!("Invalid component name \"{name}\"."),
    );
}

#[rstest]
#[case("twig/html-extra")]
#[case("tales-from-a-dev/twig-tailwind-extra")]
fn testValidPhpPackageName(#[case] name: &str) {
    Assert::php_package_name(name).unwrap();
}

#[rstest]
#[case("")]
#[case("twig")]
#[case("twig/html-extra/")]
#[case("twig/html-extra/twig")]
fn testInvalidPhpPackageName(#[case] name: &str) {
    assert_error(
        Assert::php_package_name(name),
        INVALID_ARGUMENT,
        &format!("Invalid PHP package name \"{name}\"."),
    );
}

#[rstest]
#[case("react")]
#[case("@babel/core")]
#[case("lodash")]
#[case("@types/node")]
#[case("my-package")]
#[case("my_package")]
#[case("my.package")]
#[case("my-package123")]
#[case("@scope/my-package")]
#[case("~foo")]
fn testValidNpmPackageName(#[case] name: &str) {
    Assert::npm_package_name(name).unwrap();
}

#[rstest]
#[case("")]
#[case("@")]
#[case("@scope/")]
#[case("my package")]
#[case("my/package")]
#[case("my@package")]
#[case("my/package/name")]
#[case("@scope//my-package")]
fn testInvalidNpmPackageName(#[case] name: &str) {
    assert_error(
        Assert::npm_package_name(name),
        INVALID_ARGUMENT,
        &format!("Invalid NPM package name \"{name}\"."),
    );
}

#[rstest]
#[case("templates/")]
#[case("templates/components/Button.html.twig")]
#[case("templates/components/Table/Body.html.twig")]
#[case("..foo")]
#[case("templates/..foo.twig")]
fn testPathDoesNotEscapeDirectoryWithValidPath(#[case] name: &str) {
    Assert::path_does_not_escape_directory(name).unwrap();
}

#[rstest]
#[case("..")]
#[case("../templates")]
#[case("../../../../tmp/PWNED")]
#[case("templates/../../etc/passwd")]
#[case("..\\..\\tmp\\PWNED")]
#[case("templates\\..\\..\\etc")]
fn testPathDoesNotEscapeDirectoryWithTraversingPath(#[case] name: &str) {
    assert_error(
        Assert::path_does_not_escape_directory(name),
        INVALID_ARGUMENT,
        &format!("The path \"{name}\" must not escape its target directory."),
    );
}

#[rstest]
#[case("id")]
#[case("variant")]
#[case("openOnLoad")]
#[case("asIcon")]
#[case("defaultValue")]
#[case("as")]
#[case("a")]
#[case("value123")]
fn testValidPropName(#[case] name: &str) {
    Assert::prop_name(name).unwrap();
}

#[rstest]
#[case("")]
#[case("Variant")]
#[case("bad_name")]
#[case("1prop")]
#[case("my-prop")]
#[case("foo bar")]
fn testInvalidPropName(#[case] name: &str) {
    assert_error(
        Assert::prop_name(name),
        INVALID_ARGUMENT,
        &format!("Invalid prop name \"{name}\"."),
    );
}

#[rstest]
#[case("content")]
#[case("icon")]
#[case("Content")]
#[case("myBlock")]
#[case("block_1")]
#[case("_private")]
fn testValidBlockName(#[case] name: &str) {
    Assert::block_name(name).unwrap();
}

#[rstest]
#[case("")]
#[case("1bad")]
#[case("bad-name")]
#[case("a b")]
#[case("has.dot")]
fn testInvalidBlockName(#[case] name: &str) {
    assert_error(
        Assert::block_name(name),
        INVALID_ARGUMENT,
        &format!("Invalid block name \"{name}\"."),
    );
}

#[test]
fn testCommonMarkAvailableDoesNotThrowWhenInstalled() {
    Assert::common_mark_available().unwrap();
}
