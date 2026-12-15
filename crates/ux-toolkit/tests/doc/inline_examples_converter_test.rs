//! Upstream: symfony/ux-toolkit tests/Doc/InlineExamplesConverterTest.php

use symfony_ux_toolkit::doc::InlineExamplesConverter;

#[test]
fn testConvertInlinesRunnableExampleWithPreviewAndOptions() {
    let readme = "## Examples\n\n::: example Basic {\"height\": \"150px\"}\n";
    let out =
        InlineExamplesConverter::convert(readme, |name| format!("<twig:Avatar name=\"{name}\" />"));

    assert!(
        out.contains(r#"```twig {"preview":true,"height":"150px"}"#),
        "{out}"
    );
    assert!(out.contains(r#"<twig:Avatar name="Basic" />"#));
    assert!(!out.contains("::: example"));
}

#[test]
fn testConvertKeepsUsageStaticWithoutPreview() {
    let readme = "## Usage\n\n::: example Usage\n";
    let out = InlineExamplesConverter::convert(readme, |_| "<twig:Avatar />".to_owned());

    assert!(out.contains("```twig\n<twig:Avatar />\n```"));
    assert!(!out.contains("preview"));
}
