//! Upstream: symfony/ux-toolkit tests/Doc/MdTwigConverterTest.php

use symfony_ux_toolkit::doc::MdTwigConverter;

#[test]
fn testProducesTheFullDocumentBodyWithDirectives() {
    let doc = MdTwigConverter::convert(
        "{% extends 'toolkit/docs/_base_component.md.twig' %}

{% block demo %}
{{ toolkit_code_demo(kit_id.value, component.name, {height: '300px'}) }}
{% endblock %}

{% block examples %}
### Basic

A basic alert.

{{ toolkit_code_example(kit_id.value, component.name, 'Basic') }}

### RTL

{{ toolkit_code_example(kit_id.value, component.name, 'RTL', {height: '450px', collapseClass: true}) }}
{% endblock %}",
        "Alert",
        "Displays a callout for user attention.",
    );

    assert!(!doc.contains("{%"));
    assert!(!doc.contains("toolkit_code_"));

    // The README.md is self-contained: it opens with the recipe title and description.
    assert!(doc.starts_with("# Alert\n\nDisplays a callout for user attention."));
    // The demo, installation and API reference are laid out around the authored examples.
    assert!(
        doc.contains(r#"::: example Demo {"height": "300px"}"#),
        "{doc}"
    );
    assert!(doc.contains("## Installation\n\n::: installation"));
    assert!(doc.contains("## API Reference\n\n::: api-reference"));

    // The examples block becomes an "Examples" section made of `::: example` directives.
    assert!(doc.contains("## Examples"));
    assert!(doc.contains("### Basic"));
    assert!(doc.contains("A basic alert."));
    assert!(doc.contains("::: example Basic"));
    assert!(
        doc.contains(r#"::: example RTL {"height": "450px", "collapseClass": true}"#),
        "{doc}"
    );
}

#[test]
fn testConvertsUsageBlock() {
    let doc = MdTwigConverter::convert(
        "{% block usage %}
{{ toolkit_code_usage(kit_id.value, component.name) }}
{% endblock %}",
        "Button",
        "A button.",
    );

    assert!(doc.contains("## Usage\n\n::: example Usage"));
    // Installation and API reference are always laid out.
    assert!(doc.contains("::: installation"));
    assert!(doc.contains("::: api-reference"));
}
