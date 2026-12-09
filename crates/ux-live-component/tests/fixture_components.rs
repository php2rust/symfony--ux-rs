//! The fixture component classes the tests use, as class metadata: what
//! upstream reads from them with reflection.
//!
//! Upstream: none

use php_value::reflection::{ClassInfo, MethodInfo, PropertyInfo, Visibility};
use symfony_ux_live_component::attribute::live_listener::LiveListener;
use symfony_ux_live_component::attribute::post_hydrate::PostHydrate;
use symfony_ux_live_component::attribute::pre_dehydrate::PreDehydrate;
use symfony_ux_live_component::attribute::pre_re_render::PreReRender;
use symfony_ux_live_component::attribute::{LiveComponentClass, MethodAttribute};

const NAMESPACE: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Component\\";

/// `DefaultActionTrait`: a public `__invoke()`.
fn default_action_trait(info: ClassInfo) -> ClassInfo {
    info.method(MethodInfo::new("__invoke").returns("void"))
}

/// `tests/Fixtures/Component/Component4.php`.
pub fn component4() -> LiveComponentClass {
    let info = ClassInfo::new(&format!("{NAMESPACE}Component4"))
        .property(PropertyInfo::new("prop1"))
        .property(PropertyInfo::new("prop2"))
        .property(PropertyInfo::new("prop3").visibility(Visibility::Private))
        .method(MethodInfo::new("method1"))
        .method(MethodInfo::new("method2"))
        .method(MethodInfo::new("method3"))
        .method(MethodInfo::new("method4"))
        .method(MethodInfo::new("method5"))
        .method(MethodInfo::new("aListenerActionMethod"));
    LiveComponentClass::new(info)
        .with("method1", MethodAttribute::LiveAction)
        .with(
            "method3",
            MethodAttribute::PreReRender(PreReRender::default()),
        )
        .with(
            "method4",
            MethodAttribute::PreDehydrate(PreDehydrate::default()),
        )
        .with(
            "method5",
            MethodAttribute::PostHydrate(PostHydrate::default()),
        )
        .with(
            "aListenerActionMethod",
            MethodAttribute::LiveListener(LiveListener::new("the_event_name")),
        )
}

/// `tests/Fixtures/Component/Component5.php`.
pub fn component5() -> LiveComponentClass {
    let info = default_action_trait(ClassInfo::new(&format!("{NAMESPACE}Component5")));
    LiveComponentClass::new(info).extends(&component4())
}

/// `tests/Fixtures/Component/ComponentWithRepeatedLiveListener.php`.
pub fn component_with_repeated_live_listener() -> LiveComponentClass {
    let info = default_action_trait(ClassInfo::new(&format!(
        "{NAMESPACE}ComponentWithRepeatedLiveListener"
    )))
    .method(MethodInfo::new("onBar").returns("void"))
    .method(MethodInfo::new("onFooBar").returns("void"));
    let listener = |event: &str| MethodAttribute::LiveListener(LiveListener::new(event));
    LiveComponentClass::new(info)
        .with("onBar", listener("bar"))
        .with("onFooBar", listener("foo"))
        .with("onFooBar", listener("bar"))
        .with("onFooBar", listener("foo:bar"))
}
