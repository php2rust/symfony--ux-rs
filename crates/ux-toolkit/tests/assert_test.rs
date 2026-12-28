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
#[case(";id")]
#[case("--save")]
#[case("-force")]
#[case("<fg=black>x")]
#[case("@;id/pkg")]
#[case("react\n")]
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

#[rstest]
#[case("templates/components/Button.html.twig")]
#[case("templates/components/Table/Head.html.twig")]
#[case("templates/components/Head/Title.html.twig")]
#[case("templates/components/Head/")]
#[case("assets/head")]
#[case("HEAD")]
#[case(".gitignore")]
#[case(".gitattributes")]
#[case(".github/workflows/ci.yaml")]
#[case("assets/.gitkeep")]
#[case("docs/git/config")]
#[case("docs/x.git/config")]
fn testPathIsNotReservedByGitWithValidPath(#[case] value: &str) {
    Assert::path_is_not_reserved_by_git(value).unwrap();
}

#[rstest]
#[case(".git")]
#[case(".git/")]
#[case(".git/commondir")]
#[case("./.git/config")]
#[case("vendor/acme/package/.git/config")]
#[case(".git\\config")]
#[case(".GIT/config")]
#[case(".git./config")]
#[case(".git . /config")]
#[case(".git::$INDEX_ALLOCATION/config")]
#[case("GIT~1/config")]
#[case(".g\u{200c}it/config")]
fn testPathIsNotReservedByGitWithGitPath(#[case] value: &str) {
    assert_error(
        Assert::path_is_not_reserved_by_git(value),
        INVALID_ARGUMENT,
        &format!("The path \"{value}\" is reserved by Git."),
    );
}

#[rstest]
#[case("templates/")]
#[case("templates/components/Button.html.twig")]
#[case("templates/my-dir_1/file.name.twig")]
fn testPathHasNoGlobCharactersWithValidPath(#[case] value: &str) {
    Assert::path_has_no_glob_characters(value).unwrap();
}

#[rstest]
#[case(".{.,x}/")]
#[case("templates/*")]
#[case("templates/?")]
#[case("templates/[a-z]")]
#[case("templates/{a,b}")]
#[case("templates/a]")]
#[case("templates/a}")]
fn testPathHasNoGlobCharactersWithGlobPath(#[case] value: &str) {
    assert_error(
        Assert::path_has_no_glob_characters(value),
        INVALID_ARGUMENT,
        &format!("The path \"{value}\" must not contain glob characters."),
    );
}

#[rstest]
#[case("1")]
#[case("1.2.3")]
#[case("^1.0")]
#[case("^1.0.0")]
#[case("~2.3.4")]
#[case(">=1.2 <2.0")]
#[case(">= 1.2, < 2.0")]
#[case(">=1.2,<2.0")]
#[case("!=1.5")]
#[case("^1.0 || ^2.0")]
#[case("^1.0|^2.0")]
#[case("1.0 - 2.0")]
#[case("1.x")]
#[case("1.*")]
#[case("*")]
#[case("v1.2.3")]
#[case("1.0.0-beta.1+build.5")]
#[case("1.0@dev")]
#[case("dev-main")]
#[case("dev-main as 1.0")]
#[case("latest")]
#[case("next")]
#[case("^5.0.0")]
fn testConstraintVersionWithValidVersion(#[case] value: &str) {
    Assert::constraint_version(value).unwrap();
}

#[rstest]
#[case("")]
#[case(" ")]
#[case("^1 --no-plugins")]
#[case("--no-plugins")]
#[case("-1")]
#[case("1; id")]
#[case("1 && id")]
#[case("$(id)")]
#[case("`id`")]
#[case("\"1\"")]
#[case("'1'")]
#[case("1\r2")]
#[case("1\n2")]
#[case("1\n")]
#[case("1\t2")]
#[case("1\0")]
#[case("1  2")]
#[case(" 1")]
#[case("1 ")]
#[case("<fg=black>1")]
#[case("</><fg=black>1")]
#[case("</>")]
#[case("<info>1</info>")]
#[case(">=1.2<2.0")]
#[case("1 | | 2")]
fn testConstraintVersionWithInvalidVersion(#[case] value: &str) {
    assert_error(
        Assert::constraint_version(value),
        INVALID_ARGUMENT,
        &format!("Invalid constraint version \"{value}\"."),
    );
}

#[rstest]
#[case("react")]
#[case("@hotwired/stimulus")]
#[case("bootstrap/dist/css/bootstrap.min.css")]
#[case("@scope/package/dist/Index.js")]
fn testImportmapPackageNameWithValidName(#[case] value: &str) {
    Assert::importmap_package_name(value).unwrap();
}

#[rstest]
#[case("")]
#[case("react; id")]
#[case("react --force")]
#[case("--force")]
#[case("<fg=black>react</>")]
#[case("react\r")]
#[case("react\n")]
#[case("react/../../etc")]
#[case("react/.hidden")]
#[case("react/")]
#[case("/react")]
#[case("React")]
fn testImportmapPackageNameWithInvalidName(#[case] value: &str) {
    assert_error(
        Assert::importmap_package_name(value),
        INVALID_ARGUMENT,
        &format!("Invalid importmap package name \"{value}\"."),
    );
}

#[rstest]
#[case("templates/components/Button.html.twig")]
#[case("templates/<info>/my dir/file.name.twig")]
#[case("templates/Été/Ā/ě.twig")]
#[case("templates/عربي/file.twig")]
fn testPathHasNoControlCharactersWithValidPath(#[case] value: &str) {
    Assert::path_has_no_control_characters(value).unwrap();
}

#[rstest]
#[case("notes/\x1b[2J\x1b[H/", "notes/\\x1B[2J\\x1B[H/")]
#[case("styles/app.css\n\nNext steps", "styles/app.css\\x0A\\x0ANext steps")]
#[case("styles/\rapp.css", "styles/\\x0Dapp.css")]
#[case("styles/\tapp.css", "styles/\\x09app.css")]
#[case("styles/\0app.css", "styles/\\x00app.css")]
#[case("styles/\x7fapp.css", "styles/\\x7Fapp.css")]
#[case("styles/\u{9b}2Japp.css", "styles/\\x9B2Japp.css")]
#[case("templates/\u{202e}gnp.twig", "templates/\\u{202E}gnp.twig")]
#[case(
    "templates/\u{2067}a\u{2069}.twig",
    "templates/\\u{2067}a\\u{2069}.twig"
)]
#[case("templates/\u{200f}a.twig", "templates/\\u{200F}a.twig")]
#[case("templates/\u{61c}a.twig", "templates/\\u{061C}a.twig")]
fn testPathHasNoControlCharactersWithControlCharacter(#[case] value: &str, #[case] shown: &str) {
    assert_error(
        Assert::path_has_no_control_characters(value),
        INVALID_ARGUMENT,
        &format!("The path \"{shown}\" must not contain control characters."),
    );
}

#[rstest]
#[case("button\x1b[8m", "button\\x1B[8m")]
#[case("Button\nInstalled", "Button\\x0AInstalled")]
#[case("\u{202e}nottub", "\\u{202E}nottub")]
fn testRecipeNameWithControlCharacter(#[case] value: &str, #[case] shown: &str) {
    assert_error(
        Assert::recipe_name(value),
        INVALID_ARGUMENT,
        &format!("Invalid recipe name \"{shown}\"."),
    );
}

#[test]
fn testRecipeNameWithValidName() {
    Assert::recipe_name("alert-dialog").unwrap();
    Assert::recipe_name("Alert Dialog").unwrap();
    Assert::recipe_name("<info>Button</info>").unwrap();
}
