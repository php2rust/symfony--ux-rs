//! Port of `Symfony\UX\TwigComponent\Twig\ComponentLexer`: a Twig lexer
//! that runs [`TwigPreLexer`] on the source first.
//!
//! As in PHP, the source the tokens and errors keep is the rewritten one,
//! under the template's name and path.
//!
//! Upstream: symfony/ux-twig-component src/Twig/ComponentLexer.php

#[expect(
    clippy::disallowed_types,
    reason = "twig's Lexer shares its LexerOverride (PHP's subclass) between clones"
)]
use std::rc::Rc;

use twig::lexer::LexerOverride;
use twig::{Environment, Error, Lexer, LexerOptions, Source, TokenStream};

use crate::twig::twig_pre_lexer::TwigPreLexer;

/// `ComponentLexer`, the `tokenize()` it overrides.
#[derive(Debug, Clone, Copy, Default)]
pub struct ComponentLexer;

impl ComponentLexer {
    /// `new ComponentLexer($environment)`: a lexer with the environment's
    /// operators and the default options, to give to
    /// [`Environment::set_lexer`] (`TwigComponentPass` calls
    /// `setLexer()` with it).
    #[must_use]
    #[expect(
        clippy::disallowed_types,
        reason = "twig's Lexer shares its LexerOverride (PHP's subclass) between clones"
    )]
    pub fn lexer(environment: &Environment) -> Lexer {
        environment
            .new_lexer(LexerOptions::default())
            .with_override(Rc::new(Self))
    }
}

impl LexerOverride for ComponentLexer {
    fn tokenize(&self, parent: &Lexer, source: Source) -> Result<TokenStream, Error> {
        let mut pre_lexer = TwigPreLexer::default();
        let preparsed = pre_lexer.pre_lex_components(source.code())?;
        parent.tokenize_base(Source::with_path(
            preparsed,
            source.name(),
            source.path().to_vec(),
        ))
    }
}
