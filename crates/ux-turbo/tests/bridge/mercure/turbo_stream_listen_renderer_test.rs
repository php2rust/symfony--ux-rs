//! Port of tests/Bridge/Mercure/TurboStreamListenRendererTest.php: the
//! cases of its data provider are the recorded ones
//! (`data/create_template.json`).
//!
//! Upstream: symfony/ux-turbo tests/Bridge/Mercure/TurboStreamListenRendererTest.php

use rstest::rstest;

use crate::kernel_templates::{case, render};

const CLASS: &str = "Symfony\\UX\\Turbo\\Tests\\Bridge\\Mercure\\TurboStreamListenRendererTest";

#[rstest]
#[case::string_topic(0)]
#[case::class_name(1)]
#[case::entity(2)]
#[case::topics(3)]
#[case::with_credentials(4)]
fn testRenderTurboStreamListen(#[case] index: usize) {
    let case = case("TurboStreamListenRendererTest::provideTestCases", index);
    assert_eq!(
        Ok(case.expected.expect("expected")),
        render(CLASS, &case.template, case.context)
    );
}

#[test]
fn testRenderTurboStreamListenDoesNotSupportProtocolV1() {
    let case = case(
        "TurboStreamListenRendererTest::testRenderTurboStreamListenDoesNotSupportProtocolV1",
        0,
    );
    let (class, message) = render(CLASS, &case.template, case.context).unwrap_err();
    assert_eq!("Twig\\Error\\RuntimeError", class);
    assert!(message.contains(
        "The deprecated turbo_stream_listen() function does not support the Mercure protocol 1.0 spoken by the \"v1\" hub. Use turbo_stream_from() or the <twig:Turbo:Stream:From> Twig component instead."
    ));
}
