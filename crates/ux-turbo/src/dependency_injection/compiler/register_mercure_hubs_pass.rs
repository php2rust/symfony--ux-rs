//! Port of
//! `Symfony\UX\Turbo\DependencyInjection\Compiler\RegisterMercureHubsPass`:
//! a stream renderer, a stream source renderer and a broadcaster for each
//! Mercure hub (`mercure.hub` tag).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-turbo src/DependencyInjection/Compiler/RegisterMercureHubsPass.php

use php_value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::reference::Reference;
use symfony_dependency_injection::{ContainerBuilder, Result};

use crate::classes::{
    MERCURE_BROADCASTER, MERCURE_STREAM_SOURCE_RENDERER, REGISTER_MERCURE_HUBS_PASS,
    TURBO_STREAM_LISTEN_RENDERER,
};

/// The parameter with the `mercure.ignore_cookie_domain_errors` option.
pub(crate) const IGNORE_COOKIE_DOMAIN_ERRORS: &str = ".turbo.mercure.ignore_cookie_domain_errors";

/// `final class RegisterMercureHubsPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RegisterMercureHubsPass;

/// `new Reference($id)`.
fn reference(id: &str) -> Value {
    Reference::new(id).into()
}

/// `isset($tag['default']) && $tag['default']`.
fn is_default(tag: &Value) -> bool {
    tag.as_array()
        .and_then(|tag| tag.get(&Key::from("default")))
        .is_some_and(Value::is_truthy)
}

impl CompilerPassInterface for RegisterMercureHubsPass {
    fn class(&self) -> &str {
        REGISTER_MERCURE_HUBS_PASS
    }

    /// `process($container)`.
    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        let ignore_cookie_domain_errors = container.has_parameter(IGNORE_COOKIE_DOMAIN_ERRORS)
            && container
                .get_parameter(IGNORE_COOKIE_DOMAIN_ERRORS)?
                .is_truthy();

        let hubs: Vec<(String, PhpArray)> = container
            .find_tagged_service_ids("mercure.hub", false)?
            .iter()
            .map(|(id, tags)| (id.to_owned(), tags.clone()))
            .collect();
        for (hub_id, tags) in hubs {
            let name = hub_id.replace("mercure.hub.", "");

            let renderer_id = format!("turbo.mercure.{name}.renderer");
            container
                .register(&renderer_id, Some(TURBO_STREAM_LISTEN_RENDERER))?
                .add_argument(reference(&hub_id))
                .add_argument(reference("turbo.mercure.stimulus_helper"))
                .add_argument(reference("turbo.id_accessor"))
                .add_argument(reference("twig"))
                .add_argument(Value::from(name.as_str()))
                .add_tag(
                    "turbo.renderer.stream_listen",
                    php_array!["transport" => name.as_str()],
                )
                .set_deprecated(
                    "symfony/ux-turbo",
                    "3.1",
                    &format!(
                        "The \"%service_id%\" service is deprecated since Symfony UX 3.1, use \"turbo.mercure.{name}.stream_source_renderer\" with turbo_stream_from() or the <twig:Turbo:Stream:From> Twig component instead. It will be removed in 4.0."
                    ),
                )?;

            let source_id = format!("turbo.mercure.{name}.stream_source_renderer");
            container
                .register(&source_id, Some(MERCURE_STREAM_SOURCE_RENDERER))?
                .add_argument(reference("turbo.id_accessor"))
                .add_argument(reference("twig"))
                .add_argument(Value::from(name.as_str()))
                .add_argument(reference(&hub_id))
                .add_argument(Value::Bool(ignore_cookie_domain_errors))
                .add_argument(Value::from(Reference::with_behavior(
                    "logger",
                    InvalidBehavior::Null,
                )))
                .add_tag("monolog.logger", php_array!["channel" => "turbo"])
                .add_tag(
                    "turbo.stream_source_renderer",
                    php_array!["transport" => name.as_str()],
                );

            for tag in tags.values() {
                if is_default(tag) && name != "default" {
                    container.get_definition(&renderer_id)?.add_tag(
                        "turbo.renderer.stream_listen",
                        php_array!["transport" => "default"],
                    );
                    container.get_definition(&source_id)?.add_tag(
                        "turbo.stream_source_renderer",
                        php_array!["transport" => "default"],
                    );
                }
            }

            container
                .register(
                    &format!("turbo.mercure.{name}.broadcaster"),
                    Some(MERCURE_BROADCASTER),
                )?
                .add_argument(Value::from(name.as_str()))
                .add_argument(reference(&hub_id))
                .add_tag("turbo.broadcaster", PhpArray::new());
        }
        Ok(())
    }
}
