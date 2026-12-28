//! Port of tests/Unit/Twig/LiveComponentRuntimeTest.php. Upstream takes
//! `ux.live_component.twig.component_runtime` from the kernel; here the
//! runtime is built as the container builds it, without the kernel
//! (`liveAction()` reads only the Stimulus helper).
//!
//! Upstream: symfony/ux-live-component tests/Unit/Twig/LiveComponentRuntimeTest.php
#![expect(
    clippy::disallowed_types,
    reason = "the services share the metadata factory and the hydrator (Rc), as the container does"
)]

use std::rc::Rc;
use std::sync::Arc;

use php_value::{PhpArray, Value, php_array};
use psr_container::{ContainerInterface, Throwable};
use rstest::{fixture, rstest};
use symfony_event_dispatcher::EventDispatcher;
use symfony_property_access::PropertyAccess;
use symfony_property_info::extractor::ReflectionExtractor;
use symfony_routing::request_context::RequestContext;
use symfony_routing::route_collection::RouteCollection;
use symfony_routing::url_generator::UrlGenerator;
use symfony_stimulus_bundle::helper::stimulus_helper::StimulusHelper;
use symfony_type_info::type_resolver::TypeResolver;
use symfony_ux_live_component::live_component_hydrator::LiveComponentHydrator;
use symfony_ux_live_component::metadata::live_component_metadata_factory::{
    ComponentMetadataProvider, LiveComponentMetadataFactory,
};
use symfony_ux_live_component::twig::live_component_runtime::LiveComponentRuntime;
use symfony_ux_twig_component::component_factory::ComponentFactory;
use symfony_ux_twig_component::component_metadata::ComponentMetadata;
use symfony_ux_twig_component::component_template_finder_interface::ComponentTemplateFinderInterface;
use twig::runtime::escaper::EscaperRuntime;

/// No component: `liveAction()` mounts none.
struct NoComponents;

impl ComponentMetadataProvider for NoComponents {
    fn metadata_for(&self, _name: &[u8]) -> Result<ComponentMetadata, twig::Error> {
        unreachable!("liveAction() does not ask the component factory")
    }
}

impl ComponentTemplateFinderInterface for NoComponents {
    fn find_anonymous_component_template(
        &self,
        _name: &[u8],
    ) -> Result<Option<Vec<u8>>, twig::Error> {
        Ok(None)
    }
}

impl ContainerInterface for NoComponents {
    fn get(&self, _id: &[u8]) -> Result<Value, Throwable> {
        Ok(Value::Null)
    }

    fn has(&self, _id: &[u8]) -> bool {
        false
    }
}

/// `self::getContainer()->get('ux.live_component.twig.component_runtime')`.
#[fixture]
fn runtime() -> LiveComponentRuntime {
    let metadata_factory = Rc::new(LiveComponentMetadataFactory::new(
        Box::new(NoComponents),
        Box::new(ReflectionExtractor::default()),
        TypeResolver::create(None),
        None,
        PhpArray::new(),
    ));
    let hydrator = LiveComponentHydrator::new(
        Vec::new(),
        Box::new(PropertyAccess::create_property_accessor()),
        Rc::clone(&metadata_factory),
        None,
        b"secret",
        EscaperRuntime::new(b"UTF-8"),
    )
    .unwrap();
    let factory = ComponentFactory::new(
        Arc::new(NoComponents),
        Box::new(NoComponents),
        Box::new(PropertyAccess::create_property_accessor()),
        Box::new(EventDispatcher::new()),
        PhpArray::new(),
        PhpArray::new(),
        EscaperRuntime::new(b"UTF-8"),
    );
    LiveComponentRuntime::new(
        Rc::new(hydrator),
        factory,
        Box::new(UrlGenerator::new(
            RouteCollection::default(),
            RequestContext::default(),
            None,
            None,
        )),
        metadata_factory,
        StimulusHelper::new(None),
    )
}

#[rstest]
#[case::action_only("action-name", php_array![], php_array![], None,
    r#"data-action="live#action" data-live-action-param="action-name""#)]
#[case::parameters("action-name", php_array!["prop1" => "val1", "someProp" => "val2"], php_array![], None,
    r#"data-action="live#action" data-live-prop1-param="val1" data-live-some-prop-param="val2" data-live-action-param="action-name""#)]
#[case::modifiers("action-name", php_array!["prop1" => "val1", "prop2" => "val2"], php_array!["debounce" => 300], None,
    r#"data-action="live#action" data-live-prop1-param="val1" data-live-prop2-param="val2" data-live-action-param="debounce(300)|action-name""#)]
#[case::action_options("action-name:prevent", php_array!["pro1" => "val1", "prop2" => "val2"], php_array!["debounce" => 300], None,
    r#"data-action="live#action:prevent" data-live-pro1-param="val1" data-live-prop2-param="val2" data-live-action-param="debounce(300)|action-name""#)]
#[case::action_options_no_parameters("action-name:prevent", php_array![], php_array!["debounce" => 300], None,
    r#"data-action="live#action:prevent" data-live-action-param="debounce(300)|action-name""#)]
#[case::event("action-name", php_array![], php_array![], Some("keydown.esc"),
    r#"data-action="keydown.esc->live#action" data-live-action-param="action-name""#)]
fn testGetLiveAction(
    runtime: LiveComponentRuntime,
    #[case] action_name: &str,
    #[case] parameters: PhpArray,
    #[case] modifiers: PhpArray,
    #[case] event: Option<&str>,
    #[case] expected: &str,
) {
    let props = runtime
        .live_action(
            action_name,
            parameters,
            &modifiers,
            event.map(str::as_bytes),
        )
        .unwrap();

    assert_eq!(expected, props.render().unwrap().to_string_lossy());
}

#[rstest]
#[case::a_closing_parenthesis("F-2042)|approve files(F-2042")]
#[case::a_comma("F-2042, rev 2")]
fn testLiveActionRejectsAModifierValueThatTheActionParameterCannotHold(
    runtime: LiveComponentRuntime,
    #[case] value: &str,
) {
    let error = runtime
        .live_action(
            "attachReceipt",
            php_array![],
            &php_array!["files" => value],
            None,
        )
        .unwrap_err();

    assert_eq!("InvalidArgumentException", error.class());
    assert_eq!(
        "The value of the \"files\" modifier cannot contain \")\" or \",\".",
        String::from_utf8_lossy(error.message())
    );
}
