//! Port of `Symfony\UX\Autocomplete\Doctrine\SearchEscaper`: escapes
//! entity names that are DQL keywords before they are used as aliases.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-autocomplete src/Doctrine/SearchEscaper.php

use php2rust_doctrine_lexer::AbstractLexer;
use php2rust_doctrine_orm::query::Lexer;

/// `SearchEscaper::DQL_ALIAS_PREFIX`.
pub const DQL_ALIAS_PREFIX: &str = "autocomplete_";

/// `SearchEscaper::escapeDqlAlias($entityName)`: the name, with
/// [`DQL_ALIAS_PREFIX`] in front when it is a DQL reserved keyword (e.g.
/// "order" becomes "`autocomplete_order`").
#[must_use]
pub fn escape_dql_alias(entity_name: &str) -> String {
    if is_dql_reserved_keyword(entity_name) {
        return format!("{DQL_ALIAS_PREFIX}{entity_name}");
    }
    entity_name.to_owned()
}

/// `isDqlReservedKeyword()`: the type of the first token is 200 or more.
fn is_dql_reserved_keyword(string: &str) -> bool {
    // The DQL patterns always compile, so `new()` does not fail.
    let Ok(mut lexer) = Lexer::new(string) else {
        return false;
    };
    lexer.move_next();
    lexer
        .lexer()
        .lookahead
        .as_ref()
        .and_then(|token| token.type_)
        .is_some_and(|token_type| token_type.value() >= 200)
}
