//! Upstream: symfony/ux-toolkit tests/Functional/TooltipContentRenderingTest.php

use crate::kernel_case::Case;
use crate::support::preg_match_all;

const CLASS: &str = "Symfony\\UX\\Toolkit\\Tests\\Functional\\TooltipContentRenderingTest";

#[test]
fn testTheArrowIsPositionedWithoutAnInlineStyle() {
    let rendered_code = Case::new(CLASS).render_with_shadcn(
        r#"<twig:Tooltip id="demo"><twig:Tooltip:Content>Content</twig:Tooltip:Content></twig:Tooltip>"#,
    );

    assert!(
        !rendered_code.contains("style="),
        "An inline style is dropped by a Content-Security-Policy such as \"style-src 'self'\"."
    );
    let arrow = r#"/data-tooltip-target="arrow"[^>]* class="absolute /"#;
    assert_eq!(preg_match_all(arrow, &rendered_code).len(), 1);
}
