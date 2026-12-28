//! Upstream: symfony/ux-toolkit tests/Functional/DialogContentRenderingTest.php

use rstest::rstest;

use crate::kernel_case::Case;

const CLASS: &str = "Symfony\\UX\\Toolkit\\Tests\\Functional\\DialogContentRenderingTest";

#[rstest]
#[case::dialog("Dialog")]
#[case::sheet("Sheet")]
#[case::drawer("Drawer")]
fn testItClosesOnAnyCloseRequestByDefault(#[case] recipe: &str) {
    let rendered_code = Case::new(CLASS).render_with_shadcn(&format!(
        r#"<twig:{recipe} id="demo"><twig:{recipe}:Content>Content</twig:{recipe}:Content></twig:{recipe}>"#
    ));

    assert_eq!(rendered_code.matches("closedby=").count(), 1);
    assert!(rendered_code.contains(r#"closedby="any""#));
}

#[rstest]
#[case::dialog("Dialog")]
#[case::sheet("Sheet")]
#[case::drawer("Drawer")]
fn testItLetsTheClosedbyAttributeBeOverridden(#[case] recipe: &str) {
    let rendered_code = Case::new(CLASS).render_with_shadcn(&format!(
        r#"<twig:{recipe} id="demo"><twig:{recipe}:Content closedby="closerequest">Content</twig:{recipe}:Content></twig:{recipe}>"#
    ));

    assert_eq!(rendered_code.matches("closedby=").count(), 1);
    assert!(rendered_code.contains(r#"closedby="closerequest""#));
}
