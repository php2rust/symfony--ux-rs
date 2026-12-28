//! Upstream: symfony/ux-toolkit tests/Command/CreateKitCommandTest.php
//!
//! Upstream `chdir()`s into the temporary directory; the command takes it
//! as its working directory instead, as tests run in parallel.

use std::fs;

use php_value::PhpArray;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_filesystem::Filesystem;
use symfony_ux_toolkit::command::CreateKitCommand;

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one upstream test, with its expected files inline"
)]
fn testShouldBeAbleToCreateAKit() {
    let tmp_dir = tempfile::Builder::new()
        .prefix("ux_toolkit_github_")
        .tempdir()
        .unwrap();
    let dir = tmp_dir.path().to_str().unwrap().to_owned();
    let mut tester =
        CommandTester::new(CreateKitCommand::command_in(Filesystem::new(), dir.as_str()).unwrap());
    tester.set_inputs(["MyKit", "http://example.com", "MIT"]);

    let status = tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .unwrap();
    let output = tester.get_display(false).unwrap();

    assert_eq!(status, 0, "{output}");
    assert!(
        output.contains("Your kit has been created successfully, happy coding!"),
        "{output}"
    );

    let read = |file: &str| fs::read_to_string(format!("{dir}/{file}")).unwrap();
    assert_eq!(
        read("manifest.json"),
        r#"{
    "$schema": "../vendor/symfony/ux-toolkit/schema-kit-v1.json",
    "name": "MyKit",
    "description": "A custom kit for Symfony UX Toolkit.",
    "homepage": "http://example.com",
    "license": "MIT"
}"#
    );
    assert_eq!(
        read("Button/manifest.json"),
        r#"{
    "$schema": "../vendor/symfony/ux-toolkit/schema-kit-recipe-v1.json",
    "name": "Button",
    "copy-files": {
        "templates/components/": "%COMPONENTS_DIR%/"
    },
    "dependencies": {
        "composer": [
            "twig/extra-bundle",
            "twig/html-extra:^3.24.0",
            "symfony/ux-twig-component:^3.5",
            "tales-from-a-dev/twig-tailwind-extra:^1.3.0"
        ]
    }
}"#
    );
    assert_eq!(
        read("Button/templates/components/Button.html.twig"),
        r#"{% props
    ## 'button'|'submit'|'reset' The button type.
    type = 'button',
    ## 'default'|'secondary' The visual style variant.
    variant = 'default'
%}
{%- set style = html_cva(
    base: 'inline-flex items-center',
    variants: {
        variant: {
            default: "bg-primary text-primary-foreground hover:bg-primary/90",
            secondary: "bg-secondary text-secondary-foreground hover:bg-secondary/80",
        },
    },
) -%}

<button
    {{ attributes.defaults({
        class: style.apply({ variant })|tailwind_classes,
        type: 'submit',
    }) }}
>
    {## The button label. #}
    {%- block content %}{% endblock -%}
</button>"#
    );
    assert_eq!(
        read("Button/README.md"),
        r#"# Button

Displays a button or a component that looks like a button.

```twig {"preview":true}
<div class="flex flex-wrap gap-2">
    <twig:Button>Button</twig:Button>
    <twig:Button variant="secondary">Secondary</twig:Button>
</div>
```

## Installation

::: installation

## Usage

```twig
<twig:Button variant="default | secondary">
    Button
</twig:Button>
```

## Examples

### Variants

Use the `variant` prop to change the visual style of the button.

```twig {"preview":true}
<div class="flex flex-wrap gap-2">
    <twig:Button>Default</twig:Button>
    <twig:Button variant="secondary">Secondary</twig:Button>
</div>
```

## API Reference

::: api-reference
"#
    );
}
