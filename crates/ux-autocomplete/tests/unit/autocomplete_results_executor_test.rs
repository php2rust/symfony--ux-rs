//! Port of `Unit\AutocompleteResultsExecutorTest`. The PHPUnit mocks are
//! autocompleters that count their calls; the stubs are empty services.
//!
//! Upstream: symfony/ux-autocomplete tests/Unit/AutocompleteResultsExecutorTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the executor takes its services and autocompleters as Arc"
)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php_value::{PhpArray, Thrown, php_array};
use php2rust_doctrine_orm::entity_repository::EntityRepository;
use php2rust_doctrine_orm::query_builder::QueryBuilder;
use symfony_dependency_injection::container::Container;
use symfony_security_bundle::Security;
use symfony_security_bundle::services::object::ServiceObject;
use symfony_ux_autocomplete::doctrine::doctrine_registry_wrapper::DoctrineRegistryWrapper;
use symfony_ux_autocomplete::security::SecurityHelper;
use symfony_ux_autocomplete::{
    AutocompleteResults, AutocompleteResultsExecutor, Autocompleter, AutocompleterInterface,
    EntityAutocompleterInterface,
};

/// `AccessDeniedException::class`.
const ACCESS_DENIED_EXCEPTION: &str =
    "Symfony\\Component\\Security\\Core\\Exception\\AccessDeniedException";

/// `$this->createStub(Security::class)`.
fn security_stub() -> SecurityHelper {
    let security = Arc::new(Security::new(Container::new(None), Vec::new()));
    let value = ServiceObject::value(
        "Symfony\\Bundle\\SecurityBundle\\Security",
        &[],
        Arc::clone(&security),
    );
    SecurityHelper::new(value, security)
}

/// A mock `AutocompleterInterface`.
#[derive(Debug, Default)]
struct GenericMock {
    granted: bool,
    results: AutocompleteResults,
    is_granted_calls: AtomicUsize,
    fetch_results_calls: AtomicUsize,
    fetched_with: Mutex<Vec<(String, i64)>>,
}

impl AutocompleterInterface for GenericMock {
    fn fetch_results(&self, query: &str, page: i64) -> Result<AutocompleteResults, Thrown> {
        self.fetch_results_calls.fetch_add(1, Ordering::SeqCst);
        self.fetched_with
            .lock()
            .unwrap()
            .push((query.to_owned(), page));
        Ok(self.results.clone())
    }

    fn is_granted(&self, _security: &SecurityHelper) -> Result<bool, Thrown> {
        self.is_granted_calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.granted)
    }
}

/// A mock `EntityAutocompleterInterface`: only `isGranted()` is
/// expected.
#[derive(Debug, Default)]
struct EntityMock {
    is_granted_calls: AtomicUsize,
}

impl EntityAutocompleterInterface for EntityMock {
    fn get_entity_class(&self) -> Result<String, Thrown> {
        unreachable!("not expected")
    }

    fn create_filtered_query_builder(
        &self,
        _repository: &Arc<EntityRepository>,
        _query: &str,
    ) -> Result<QueryBuilder, Thrown> {
        unreachable!("not expected")
    }

    fn get_label(&self, _entity: &php_value::Value) -> Result<String, Thrown> {
        unreachable!("not expected")
    }

    fn get_value(&self, _entity: &php_value::Value) -> Result<php_value::Value, Thrown> {
        unreachable!("not expected")
    }

    fn get_attributes(&self, _entity: &php_value::Value) -> Result<PhpArray, Thrown> {
        unreachable!("not expected")
    }

    fn is_granted(&self, _security: &SecurityHelper) -> Result<bool, Thrown> {
        self.is_granted_calls.fetch_add(1, Ordering::SeqCst);
        Ok(false)
    }

    fn get_group_by(&self) -> Result<php_value::Value, Thrown> {
        unreachable!("not expected")
    }
}

#[test]
fn testItExecutesSecurity() {
    let doctrine_registry = Arc::new(DoctrineRegistryWrapper::new(None));

    let autocompleter = Arc::new(EntityMock::default());

    let executor = AutocompleteResultsExecutor::new(
        Some(doctrine_registry),
        None,
        Some(security_stub()),
        None,
    );

    let error = executor
        .fetch_results(&Autocompleter::Entity(autocompleter.clone()), "foo", 1)
        .unwrap_err();
    assert_eq!(ACCESS_DENIED_EXCEPTION, error.class);
    assert_eq!(1, autocompleter.is_granted_calls.load(Ordering::SeqCst));
}

#[test]
fn testItExecutesSecurityForGenericAutocompleter() {
    let autocompleter = Arc::new(GenericMock::default());

    let executor = AutocompleteResultsExecutor::new(None, None, Some(security_stub()), None);

    let error = executor
        .fetch_results(&Autocompleter::Generic(autocompleter.clone()), "foo", 1)
        .unwrap_err();
    assert_eq!(ACCESS_DENIED_EXCEPTION, error.class);
    assert_eq!(1, autocompleter.is_granted_calls.load(Ordering::SeqCst));
}

#[test]
fn testItDelegatesToGenericAutocompleter() {
    let expected_results = AutocompleteResults::new(
        vec![php_array!["value" => "1", "text" => "Result 1"]],
        false,
        Vec::new(),
    );

    let autocompleter = Arc::new(GenericMock {
        granted: true,
        results: expected_results.clone(),
        ..GenericMock::default()
    });

    let executor = AutocompleteResultsExecutor::new(None, None, Some(security_stub()), None);

    let results = executor
        .fetch_results(&Autocompleter::Generic(autocompleter.clone()), "foo", 1)
        .unwrap();
    assert_eq!(expected_results, results);
    assert_eq!(1, autocompleter.is_granted_calls.load(Ordering::SeqCst));
    assert_eq!(
        vec![("foo".to_owned(), 1)],
        *autocompleter.fetched_with.lock().unwrap()
    );
}

#[test]
fn testGenericAutocompleterWithoutSecurity() {
    let expected_results = AutocompleteResults::new(Vec::new(), false, Vec::new());

    let autocompleter = Arc::new(GenericMock {
        results: expected_results.clone(),
        ..GenericMock::default()
    });

    let executor = AutocompleteResultsExecutor::new(None, None, None, None);

    let results = executor
        .fetch_results(&Autocompleter::Generic(autocompleter.clone()), "bar", 2)
        .unwrap();
    assert_eq!(expected_results, results);
    assert_eq!(0, autocompleter.is_granted_calls.load(Ordering::SeqCst));
    assert_eq!(1, autocompleter.fetch_results_calls.load(Ordering::SeqCst));
    assert_eq!(
        vec![("bar".to_owned(), 2)],
        *autocompleter.fetched_with.lock().unwrap()
    );
}
