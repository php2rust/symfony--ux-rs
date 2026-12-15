//! A Doctrine DBAL `QueryBuilder` as a pagination source.
//!
//! DBAL's builder borrows its connection, while a source is a PHP value
//! that the paginator keeps. The object holds the connection and what
//! configures the builder; the adapter builds a new builder from them for
//! each call, as PHP works on `clone $source`.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "the connection is shared with the application (Arc), as PHP shares objects"
)]

use std::fmt;
use std::sync::Arc;

use php_value::{PhpArray, PhpObject, Value};
use php2rust_doctrine_dbal::Connection;
use php2rust_doctrine_dbal::query::QueryBuilder;

/// `Doctrine\DBAL\Query\QueryBuilder`.
pub const QUERY_BUILDER: &str = "Doctrine\\DBAL\\Query\\QueryBuilder";

/// What sets up a builder: `select()`, `from()`, `where()`,
/// `setParameter()` ...
pub type ConfigureQueryBuilder =
    Arc<dyn for<'c> Fn(&mut QueryBuilder<'c, Connection>) + Send + Sync>;

/// A `Doctrine\DBAL\Query\QueryBuilder` as a PHP object.
#[derive(Clone)]
pub struct DbalQueryBuilderObject {
    connection: Arc<Connection>,
    configure: ConfigureQueryBuilder,
}

impl fmt::Debug for DbalQueryBuilderObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DbalQueryBuilderObject")
            .finish_non_exhaustive()
    }
}

impl DbalQueryBuilderObject {
    /// `$connection->createQueryBuilder()`, set up by `configure`, as a PHP
    /// object.
    #[must_use]
    pub fn value(
        connection: Arc<Connection>,
        configure: impl for<'c> Fn(&mut QueryBuilder<'c, Connection>) + Send + Sync + 'static,
    ) -> Value {
        Value::new_object(Self {
            connection,
            configure: Arc::new(configure),
        })
    }

    /// The builder object of `value`, if it is one.
    #[must_use]
    pub fn of(value: &Value) -> Option<&Self> {
        value.as_object()?.downcast_ref::<Self>()
    }

    /// A new builder, set up.
    #[must_use]
    pub fn build(&self) -> QueryBuilder<'_, Connection> {
        let mut builder = QueryBuilder::new(&*self.connection);
        (self.configure)(&mut builder);
        builder
    }
}

impl PhpObject for DbalQueryBuilderObject {
    fn class(&self) -> &'static str {
        QUERY_BUILDER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}
