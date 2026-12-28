//! Upstream: symfony/ux-toolkit tests/Functional/MessageScrollerButtonRenderingTest.php

use crate::kernel_case::Case;

const CLASS: &str = "Symfony\\UX\\Toolkit\\Tests\\Functional\\MessageScrollerButtonRenderingTest";

#[test]
fn testItRendersAnArrowAndALabelByDefault() {
    let rendered_code =
        Case::new(CLASS).render_with_shadcn(r#"<twig:MessageScroller:Button direction="start" />"#);

    assert!(rendered_code.contains("<svg"));
    assert!(rendered_code.contains(r#"<span class="sr-only">Scroll to start</span>"#));
}

#[test]
fn testItRendersTheContentItIsGivenAsHtml() {
    let rendered_code = Case::new(CLASS).render_with_shadcn(
        r#"<twig:MessageScroller:Button><span class="label">Latest</span></twig:MessageScroller:Button>"#,
    );

    assert!(rendered_code.contains(r#"<span class="label">Latest</span>"#));
    assert!(!rendered_code.contains("Scroll to end"));
}
