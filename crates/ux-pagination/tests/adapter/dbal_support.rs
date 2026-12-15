//! The `pdo_sqlite` in-memory connection of the Doctrine DBAL tests
//! (`DriverManager::getConnection(['driver' => 'pdo_sqlite', 'memory' =>
//! true])`), and a synchronous run of its async calls.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "a source shares its connection (Arc), as PHP shares objects"
)]

use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};

use php_value::{Key, PhpArray, Value};
use php2rust_doctrine_dbal::query::QueryBuilder;
use php2rust_doctrine_dbal::schema::{AbstractSchemaManager as _, Table};
use php2rust_doctrine_dbal::{Connection, DriverManager, ParameterTypes};
use symfony_ux_pagination::adapter::dbal_query_builder_object::DbalQueryBuilderObject;

/// Runs a call of the `pdo_sqlite` driver, which is done when it is first
/// polled.
pub fn now<T>(future: impl Future<Output = T>) -> T {
    let mut future = pin!(future);
    match future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("pdo_sqlite suspended a call"),
    }
}

/// `DriverManager::getConnection(['driver' => 'pdo_sqlite', 'memory' =>
/// true])`.
pub fn connection() -> Arc<Connection> {
    let mut params = PhpArray::new();
    params.insert(Key::from("driver"), Value::from("pdo_sqlite"));
    params.insert(Key::from("memory"), Value::Bool(true));
    Arc::new(DriverManager::get_connection(params, None).unwrap())
}

/// `$connection->insert($table, $data)`.
pub fn insert(connection: &Connection, table: &str, data: &[(&str, Value)]) {
    let mut row = PhpArray::new();
    for (column, value) in data {
        row.insert(Key::from(*column), value.clone());
    }
    now(connection.insert(table, &row, &ParameterTypes::default())).unwrap();
}

/// A builder object on `connection`, set up by `configure`.
pub fn source(
    connection: &Arc<Connection>,
    configure: impl for<'c> Fn(&mut QueryBuilder<'c, Connection>) + Send + Sync + 'static,
) -> Value {
    DbalQueryBuilderObject::value(Arc::clone(connection), configure)
}

/// `$source->executeQuery()->fetchAllAssociative()`.
pub fn fetch_all(source: &Value) -> Vec<PhpArray> {
    let builder = DbalQueryBuilderObject::of(source).unwrap().build();
    now(builder.execute_query())
        .unwrap()
        .fetch_all_associative()
        .unwrap()
}

/// `$connection->executeStatement($sql, $params)`.
pub fn execute(connection: &Connection, sql: &str, params: Vec<Value>) {
    now(connection.execute_statement(sql, &PhpArray::list(params), &ParameterTypes::default()))
        .unwrap();
}

/// `$connection->delete($table, [$column => $value])`.
pub fn delete(connection: &Connection, table: &str, column: &str, value: Value) {
    let mut criteria = PhpArray::new();
    criteria.insert(Key::from(column), value);
    now(connection.delete(table, &criteria, &ParameterTypes::default())).unwrap();
}

/// A column: name, type and options.
pub type ColumnSpec<'a> = (&'a str, &'a str, &'a [(&'a str, Value)]);

/// `$table->addColumn($name, $type, $options)` for each column, the
/// first one the primary key, then `createSchemaManager()->createTable()`.
pub fn create_table(connection: &Connection, name: &str, columns: &[ColumnSpec<'_>]) {
    let mut table = Table::new(name).unwrap();
    for (column, r#type, options) in columns {
        let mut array = PhpArray::new();
        for (key, value) in *options {
            array.insert(Key::from(*key), value.clone());
        }
        table.add_column(column, r#type, &array).unwrap();
    }
    table.set_primary_key(&[columns[0].0], None).unwrap();
    let schema_manager = now(connection.create_schema_manager()).unwrap();
    now(schema_manager.create_table(&table)).unwrap();
}
