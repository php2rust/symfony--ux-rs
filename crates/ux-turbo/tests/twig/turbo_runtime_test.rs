//! Upstream: symfony/ux-turbo tests/Twig/TurboRuntimeTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the located renderers are Rc, as the environment shares them"
)]

use std::rc::Rc;
use std::sync::Mutex;

use php_value::{PhpArray, Value, php_array};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_ux_turbo::error::Result;
use symfony_ux_turbo::locator::Locator;
use symfony_ux_turbo::stream_source_renderer_interface::StreamSourceRendererInterface;
use symfony_ux_turbo::turbo_frame::TurboFrame;
use symfony_ux_turbo::twig::turbo_runtime::TurboRuntime;
use symfony_ux_turbo::twig::turbo_stream_listen_renderer_interface::TurboStreamListenRendererInterface;
use twig::Environment;

/// A `StreamSourceRendererInterface` mock: the calls it got, and what it
/// returns.
#[derive(Debug, Default)]
struct StreamSourceRenderer {
    calls: Mutex<Vec<(Value, PhpArray)>>,
    returns: String,
}

impl StreamSourceRendererInterface for StreamSourceRenderer {
    fn render(&self, topics: &Value, options: &PhpArray) -> Result<String> {
        self.calls
            .lock()
            .unwrap()
            .push((topics.clone(), options.clone()));
        Ok(self.returns.clone())
    }
}

/// A `TurboStreamListenRendererInterface` mock.
#[derive(Debug, Default)]
struct ListenRenderer {
    calls: Mutex<Vec<(Value, PhpArray)>>,
    returns: String,
}

impl TurboStreamListenRendererInterface for ListenRenderer {
    fn render_turbo_stream_listen(
        &self,
        _env: &Environment,
        topic: &Value,
        event_source_options: &PhpArray,
    ) -> Result<String> {
        self.calls
            .lock()
            .unwrap()
            .push((topic.clone(), event_source_options.clone()));
        Ok(self.returns.clone())
    }
}

/// `$this->createStub(Environment::class)`.
fn twig() -> Environment {
    Environment::new(Vec::new()).unwrap()
}

/// `new TurboFrame(new RequestStack())`.
fn turbo_frame() -> TurboFrame {
    TurboFrame::new(RequestStack::default())
}

/// A stream source renderer returning `returns`.
fn stream_source_renderer(returns: &str) -> Rc<StreamSourceRenderer> {
    Rc::new(StreamSourceRenderer {
        returns: returns.to_owned(),
        ..StreamSourceRenderer::default()
    })
}

/// A locator of stream source renderers.
fn sources(
    renderers: Vec<(&str, Rc<StreamSourceRenderer>)>,
) -> Locator<dyn StreamSourceRendererInterface> {
    Locator::of(
        renderers
            .into_iter()
            .map(|(id, r)| (id.to_owned(), r as Rc<dyn StreamSourceRendererInterface>))
            .collect(),
    )
}

/// A locator of listen renderers.
fn listeners(
    renderers: Vec<(&str, Rc<ListenRenderer>)>,
) -> Locator<dyn TurboStreamListenRendererInterface> {
    Locator::of(
        renderers
            .into_iter()
            .map(|(id, r)| {
                (
                    id.to_owned(),
                    r as Rc<dyn TurboStreamListenRendererInterface>,
                )
            })
            .collect(),
    )
}

/// Asserts the one call of a mock (`expects($this->once())->with(...)`).
fn assert_called_once_with(
    calls: &Mutex<Vec<(Value, PhpArray)>>,
    topic: &Value,
    options: &PhpArray,
) {
    let calls = calls.lock().unwrap().clone();
    assert_eq!(1, calls.len());
    assert!(calls[0].0.identical(topic));
    assert!(Value::Array(calls[0].1.clone()).identical(&Value::Array(options.clone())));
}

#[test]
fn testRenderTurboStreamFrom() {
    let renderer = stream_source_renderer(
        "<turbo-mercure-stream-source src=\"https://hub/.well-known/mercure?topic=a_topic\"></turbo-mercure-stream-source>",
    );
    let runtime = TurboRuntime::new(
        listeners(Vec::new()),
        "default",
        turbo_frame(),
        sources(vec![("default", Rc::clone(&renderer))]),
    );
    let html = runtime
        .render_turbo_stream_from(
            &twig(),
            &Value::from("a_topic"),
            false,
            None,
            &PhpArray::new(),
            None,
        )
        .unwrap();

    assert_called_once_with(
        &renderer.calls,
        &Value::from("a_topic"),
        &php_array!["private" => false],
    );
    assert_eq!(
        "<turbo-mercure-stream-source src=\"https://hub/.well-known/mercure?topic=a_topic\"></turbo-mercure-stream-source>",
        html
    );
}

#[test]
fn testRenderTurboStreamFromPrivate() {
    let renderer = stream_source_renderer(
        "<turbo-mercure-stream-source src=\"https://hub/.well-known/mercure?topic=a_topic\" private></turbo-mercure-stream-source>",
    );
    let runtime = TurboRuntime::new(
        listeners(Vec::new()),
        "default",
        turbo_frame(),
        sources(vec![("default", Rc::clone(&renderer))]),
    );
    let html = runtime
        .render_turbo_stream_from(
            &twig(),
            &Value::from("a_topic"),
            true,
            None,
            &PhpArray::new(),
            None,
        )
        .unwrap();

    assert_called_once_with(
        &renderer.calls,
        &Value::from("a_topic"),
        &php_array!["private" => true],
    );
    assert_eq!(
        "<turbo-mercure-stream-source src=\"https://hub/.well-known/mercure?topic=a_topic\" private></turbo-mercure-stream-source>",
        html
    );
}

#[test]
fn testRenderTurboStreamFromUsesCustomRenderer() {
    let renderer = stream_source_renderer(
        "<my-custom-stream-source src=\"https://my-transport.example.com/subscribe?topic=chat\"></my-custom-stream-source>",
    );
    let runtime = TurboRuntime::new(
        listeners(Vec::new()),
        "default",
        turbo_frame(),
        sources(vec![("default", renderer)]),
    );
    let html = runtime
        .render_turbo_stream_from(
            &twig(),
            &Value::from("chat"),
            false,
            None,
            &PhpArray::new(),
            None,
        )
        .unwrap();

    assert_eq!(
        "<my-custom-stream-source src=\"https://my-transport.example.com/subscribe?topic=chat\"></my-custom-stream-source>",
        html
    );
}

#[test]
fn testRenderTurboStreamFromUnknownTransport() {
    let runtime = TurboRuntime::new(
        listeners(Vec::new()),
        "default",
        turbo_frame(),
        sources(Vec::new()),
    );
    let error = runtime
        .render_turbo_stream_from(
            &twig(),
            &Value::from("a_topic"),
            false,
            None,
            &PhpArray::new(),
            None,
        )
        .unwrap_err();

    assert!(error.is_instance_of("InvalidArgumentException"));
}

#[test]
fn testRenderTurboStreamListen() {
    let renderer = Rc::new(ListenRenderer {
        returns: "rendered-attributes".to_owned(),
        ..ListenRenderer::default()
    });
    let runtime = TurboRuntime::new(
        listeners(vec![("default", Rc::clone(&renderer))]),
        "default",
        turbo_frame(),
        sources(Vec::new()),
    );
    runtime
        .render_turbo_stream_listen(&twig(), &Value::from("a_topic"), None, PhpArray::new())
        .unwrap();

    assert_eq!(1, renderer.calls.lock().unwrap().len());
}

#[test]
fn testRenderTurboStreamListenWithMultipleHubs() {
    let renderer1 = Rc::new(ListenRenderer::default());
    let renderer2 = Rc::new(ListenRenderer {
        returns: "rendered-attributes".to_owned(),
        ..ListenRenderer::default()
    });
    let runtime = TurboRuntime::new(
        listeners(vec![("hub1", renderer1), ("hub2", Rc::clone(&renderer2))]),
        "hub1",
        turbo_frame(),
        sources(Vec::new()),
    );
    runtime
        .render_turbo_stream_listen(
            &twig(),
            &Value::from("a_topic"),
            Some("hub2"),
            PhpArray::new(),
        )
        .unwrap();

    assert_called_once_with(
        &renderer2.calls,
        &Value::from("a_topic"),
        &php_array!["hub" => "hub2"],
    );
}

#[test]
fn testRenderTurboStreamListenWithDifferentsHub() {
    let renderer = Rc::new(ListenRenderer::default());
    let runtime = TurboRuntime::new(
        listeners(vec![("default", renderer)]),
        "default",
        turbo_frame(),
        sources(Vec::new()),
    );
    let error = runtime
        .render_turbo_stream_listen(
            &twig(),
            &Value::from("a_topic"),
            Some("default"),
            php_array!["hub" => "hub3"],
        )
        .unwrap_err();

    assert!(error.is_instance_of("InvalidArgumentException"));
}

#[test]
fn testRenderTurboStreamFromWithAttributes() {
    let returns = "<turbo-mercure-stream-source src=\"https://hub/.well-known/mercure?topic=a_topic\" id=\"a_topic_stream\"></turbo-mercure-stream-source>";
    let renderer = stream_source_renderer(returns);
    let runtime = TurboRuntime::new(
        listeners(Vec::new()),
        "default",
        turbo_frame(),
        sources(vec![("default", Rc::clone(&renderer))]),
    );
    let html = runtime
        .render_turbo_stream_from(
            &twig(),
            &Value::from("a_topic"),
            false,
            None,
            &php_array!["id" => "a_topic_stream"],
            None,
        )
        .unwrap();

    assert_called_once_with(
        &renderer.calls,
        &Value::from("a_topic"),
        &php_array!["private" => false, "attributes" => php_array!["id" => "a_topic_stream"]],
    );
    assert_eq!(returns, html);
}

#[test]
fn testRenderTurboStreamFromWithSubscribe() {
    let returns = "<turbo-mercure-stream-source src=\"https://hub/.well-known/mercure?topic=chat\" private></turbo-mercure-stream-source>";
    let renderer = stream_source_renderer(returns);
    let runtime = TurboRuntime::new(
        listeners(Vec::new()),
        "default",
        turbo_frame(),
        sources(vec![("default", Rc::clone(&renderer))]),
    );
    let html = runtime
        .render_turbo_stream_from(
            &twig(),
            &Value::from("chat"),
            true,
            None,
            &PhpArray::new(),
            Some(&Value::Array(php_array!["chat", "news"])),
        )
        .unwrap();

    assert_called_once_with(
        &renderer.calls,
        &Value::from("chat"),
        &php_array!["private" => true, "subscribe" => php_array!["chat", "news"]],
    );
    assert_eq!(returns, html);
}

#[test]
fn testRenderTurboStreamFromRejectsSubscribeWithoutPrivate() {
    let renderer = stream_source_renderer("");
    let runtime = TurboRuntime::new(
        listeners(Vec::new()),
        "default",
        turbo_frame(),
        sources(vec![("default", Rc::clone(&renderer))]),
    );
    let error = runtime
        .render_turbo_stream_from(
            &twig(),
            &Value::from("chat"),
            false,
            None,
            &PhpArray::new(),
            Some(&Value::Array(php_array!["chat", "news"])),
        )
        .unwrap_err();

    assert!(error.is_instance_of("InvalidArgumentException"));
    assert_eq!(
        "The \"subscribe\" option of turbo_stream_from() needs the \"private\" option.",
        error.message()
    );
    assert!(renderer.calls.lock().unwrap().is_empty());
}
