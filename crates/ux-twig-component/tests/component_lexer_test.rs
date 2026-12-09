//! `ComponentLexer` against real PHP: each template of
//! `tests/data/component_lexer.json` (recorded by
//! `oracle/recorders/twig_component_lexer.php`) tokenized by an
//! environment whose lexer is a `ComponentLexer`, as the token stream's
//! string or the error. tests/Integration/ComponentLexerTest.php renders
//! these templates through components, which wait for the runtime.
//!
//! Upstream: none

use rstest::{fixture, rstest};
use serde_json::Value as Json;
use symfony_ux_twig_component::twig::component_lexer::ComponentLexer;
use twig::{Environment, Source};

#[fixture]
fn recorded() -> Json {
    serde_json::from_str(include_str!("data/component_lexer.json")).expect("component_lexer.json")
}

/// `$twig->setLexer(new ComponentLexer($twig))`.
#[fixture]
fn environment() -> Environment {
    let mut env = Environment::default();
    let lexer = ComponentLexer::lexer(&env);
    env.set_lexer(lexer);
    env
}

#[rstest]
#[case::open_tag("tags/open_tag.html.twig")]
#[case::self_close_tag("tags/self_close_tag.html.twig")]
#[case::embedded_component("tags/embedded_component.html.twig")]
#[case::no_component("no_component")]
#[case::line_after_rewrite("line_after_rewrite")]
#[case::crlf("crlf")]
#[case::unclosed("unclosed")]
#[case::mismatched("mismatched")]
#[case::block("block")]
#[case::verbatim("verbatim")]
fn tokenizes_as_in_php(recorded: Json, environment: Environment, #[case] name: &str) {
    let record = &recorded[name];
    let code = record["code"].as_str().expect("the template");
    let actual = match environment.tokenize(Source::new(code, name)) {
        Ok(stream) => stream.to_string(),
        Err(e) => format!("{}: {}", e.class(), String::from_utf8_lossy(e.message())),
    };
    let expected = record["tokens"]
        .as_str()
        .or_else(|| record["error"].as_str())
        .expect("tokens or an error");
    assert_eq!(expected, actual);
}
