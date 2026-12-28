//! Upstream: symfony/ux-toolkit tests/Functional/ProgressRenderingTest.php

use crate::kernel_case::Case;

const CLASS: &str = "Symfony\\UX\\Toolkit\\Tests\\Functional\\ProgressRenderingTest";

#[test]
fn testTheIndicatorIsSizedWithoutAnInlineStyle() {
    let rendered_code = Case::new(CLASS).render_with_shadcn(r#"<twig:Progress value="25" />"#);

    assert!(
        !rendered_code.contains("style="),
        "An inline style is dropped by a Content-Security-Policy such as \"style-src 'self'\"."
    );
    assert!(rendered_code.contains(r#"<rect width="25%""#));
}
