//! Port of tests/Bridge/Mercure/MercureStreamSourceRendererTest.php: the
//! cases of its data providers are the recorded ones
//! (`data/create_template.json`).
//!
//! Upstream: symfony/ux-turbo tests/Bridge/Mercure/MercureStreamSourceRendererTest.php

use mercure_bundle::service_objects::hub_of;
use rstest::rstest;
use symfony_ux_turbo::bridge::mercure::topic_resolver::TopicResolver;

use crate::kernel_templates::{case, render, service};

const CLASS: &str = "Symfony\\UX\\Turbo\\Tests\\Bridge\\Mercure\\MercureStreamSourceRendererTest";

/// Case `index` of `provider`, rendered.
fn assert_case(provider: &str, index: usize) {
    let case = case(
        &format!("MercureStreamSourceRendererTest::{provider}"),
        index,
    );
    assert_eq!(
        Ok(case.expected.expect("expected")),
        render(CLASS, &case.template, case.context)
    );
}

#[rstest]
#[case::string_topic_public(0)]
#[case::string_topic_private(1)]
#[case::class_name_single_backslash(2)]
#[case::class_name_double_backslash(3)]
#[case::entity_topic(4)]
#[case::array_of_topics(5)]
fn testRenderTurboStreamFrom(#[case] index: usize) {
    assert_case("provideTestCases", index);
}

#[rstest]
#[case::string_topic(0)]
#[case::entity_topic(1)]
#[case::class_name(2)]
#[case::topics_and_a_class_name(3)]
#[case::private(4)]
#[case::private_class_name(5)]
fn testRenderTurboStreamFromWithProtocolV1(#[case] index: usize) {
    assert_case("provideProtocolV1TestCases", index);
}

#[test]
fn testRenderTurboStreamFromFollowsTheHubProtocol() {
    let hub = hub_of(&service(CLASS, "mercure.hub.default")).expect("a HubInterface");
    let expected = if TopicResolver::speaks_protocol_v1(Some(&hub)) {
        "<turbo-mercure-stream-source src=\"http://127.0.0.1:3000/.well-known/mercure?match_urlpattern=https%3A%2F%2Fsymfony.com%2Fux-turbo%2FSymfony%255CUX%255CTurbo%255CTests%255CFixtures%255CBook%2F%3Aid\"></turbo-mercure-stream-source>"
    } else {
        "<turbo-mercure-stream-source src=\"http://127.0.0.1:3000/.well-known/mercure?topic=https%3A%2F%2Fsymfony.com%2Fux-turbo%2FSymfony%255CUX%255CTurbo%255CTests%255CFixtures%255CBook%2F%7Bid%7D\"></turbo-mercure-stream-source>"
    };
    let case = case(
        "MercureStreamSourceRendererTest::testRenderTurboStreamFromFollowsTheHubProtocol",
        0,
    );
    assert_eq!(
        Ok(expected.to_owned()),
        render(CLASS, &case.template, case.context)
    );
}
