//! Port of tests/Kit/KitContextRunnerTest.php.
//!
//! `extractComponentFactoryState()` reads the private
//! `$componentTemplateFinder` and `$config` of the `ComponentFactory` with
//! a bound closure; the port reads them through the factory's accessors,
//! and compares finders by identity (PHP's `assertEquals()` on two
//! finder objects).
//!
//! Upstream: symfony/ux-toolkit tests/Kit/KitContextRunnerTest.php

#![expect(
    clippy::significant_drop_tightening,
    reason = "a test case keeps its kernel and the one-at-a-time lock until the test ends, when PHPUnit's tearDown() runs"
)]
#![expect(
    clippy::disallowed_types,
    reason = "finders and loaders are shared (Arc, Rc), as PHP shares objects"
)]

use std::rc::Rc;
use std::sync::Arc;

use php_value::PhpArray;
use symfony_ux_toolkit::dependency_injection::service_objects::{
    KitContextRunnerObject, LocalRegistryObject,
};
use symfony_ux_toolkit::registry::RegistryInterface as _;
use symfony_ux_twig_component::component_factory::{
    ComponentFactory, SharedComponentTemplateFinder,
};
use symfony_ux_twig_component::dependency_injection::service_objects::component_factory_of;
use twig::loader::TemplateLoader;

use crate::kernel_case::Case;

const CLASS: &str = "Symfony\\UX\\Toolkit\\Tests\\Kit\\KitContextRunnerTest";

/// `['componentTemplateFinder' => ..., 'config' => ...]`.
fn extract_component_factory_state(
    component_factory: &ComponentFactory,
) -> (SharedComponentTemplateFinder, PhpArray) {
    (
        component_factory.component_template_finder().unwrap(),
        component_factory.config().unwrap(),
    )
}

/// `assertEquals()` of two states.
fn same_state(
    a: &(SharedComponentTemplateFinder, PhpArray),
    b: &(SharedComponentTemplateFinder, PhpArray),
) -> bool {
    Arc::ptr_eq(&a.0, &b.0) && a.1 == b.1
}

/// `assertEquals()` of two loaders.
fn same_loader(a: Option<&Rc<dyn TemplateLoader>>, b: Option<&Rc<dyn TemplateLoader>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Rc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

#[test]
fn testRunForKitShouldConfigureThenResetServices() {
    let case = Case::new(CLASS);
    let twig = case.twig().environment().unwrap();
    let initial_twig_loader = twig.loader();

    let component_factory =
        component_factory_of(&case.get("ux.twig_component.component_factory")).unwrap();
    let initial_component_factory_state = extract_component_factory_state(&component_factory);
    assert!(
        initial_component_factory_state
            .0
            .instance_of("Symfony\\UX\\TwigComponent\\ComponentTemplateFinder")
    );

    let mut executed = false;
    let kit_context_runner =
        KitContextRunnerObject::runner(&case.get("ux_toolkit.kit.kit_context_runner")).unwrap();
    let registry =
        LocalRegistryObject::of(&case.get("ux_toolkit.registry.local")).expect("a LocalRegistry");
    let kit = registry.get_kit("shadcn").unwrap();
    kit_context_runner
        .run_for_kit(
            &kit,
            |_| {
                executed = true;

                assert!(
                    !same_loader(twig.loader().as_ref(), initial_twig_loader.as_ref()),
                    "The Twig loader must be different in this current kit-aware context."
                );
                assert!(
                    !same_state(
                        &initial_component_factory_state,
                        &extract_component_factory_state(&component_factory)
                    ),
                    "The ComponentFactory state must be different in this current kit-aware context."
                );

                let template = twig.create_template(
                    br#"<twig:AspectRatio ratio="{{ 16 / 9 }}">Hello world</twig:AspectRatio>"#,
                    None,
                )?;
                let rendered_template =
                    String::from_utf8(template.render(&twig, PhpArray::new())?).unwrap();

                assert_ne!(0, rendered_template.len());
                assert!(rendered_template.contains("Hello world"));
                assert!(rendered_template.contains("style=\"aspect-ratio:"));
                Ok(())
            },
            None,
        )
        .unwrap();
    assert!(
        executed,
        "The callback passed to Symfony\\UX\\Toolkit\\Kit\\KitContextRunner::runForKit() has not been executed."
    );

    assert!(
        same_loader(twig.loader().as_ref(), initial_twig_loader.as_ref()),
        "The Twig loader must be back to its original implementation."
    );
    assert!(
        same_state(
            &initial_component_factory_state,
            &extract_component_factory_state(&component_factory)
        ),
        "The ComponentFactory must be back to its original state."
    );
}
