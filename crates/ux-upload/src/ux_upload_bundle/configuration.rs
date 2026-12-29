//! The tree of the configuration `ux_upload`: `UXUploadBundle::configure()`.
//!
//! Upstream: none

use php_value::{PhpArray, Value};
use symfony_config::Error;
use symfony_config::definition::DefinitionConfigurator;
use symfony_config::definition::builder::NodeBuilder;

use crate::uploader::Uploader;

fn values(values: &[&str]) -> Vec<Value> {
    values.iter().map(|value| Value::from(*value)).collect()
}

/// `configure($definition)`.
pub(super) fn configure(definition: &DefinitionConfigurator) -> Result<(), Error> {
    let children = definition.root_node().children();
    add_storage(&children)?;
    add_uploads(&children)?;
    children
        .array_node("local_storage", None)?
        .add_defaults_if_not_set()
        .children()
        .scalar_node("directory")?
        .default_value(Value::from("%kernel.project_dir%/var/uploads"))?
        .end()
        .end()
        .end();
    add_uploaders(&children)
}

fn add_storage<P: Clone + 'static>(children: &NodeBuilder<P>) -> Result<(), Error> {
    children
        .enum_node("storage")?
        .values(values(&["local", "flysystem"]))?
        .default_value(Value::from("local"))?
        .info("Storage backend to use (local, flysystem)")
        .end()
        .enum_node("deployment")?
        .values(values(&["single_node", "distributed"]))?
        .default_value(Value::from("single_node"))?
        .end()
        .boolean_node("shared_lock")?
        .default_false()?
        .info("Assert that framework.lock uses a store shared by every application node")
        .end()
        .scalar_node("flysystem_service")?
        .default_null()?
        .info("Flysystem filesystem service ID to use when \"storage: flysystem\" (e.g. a service from league/flysystem-bundle). Required for the flysystem backend; never autowired by type.")
        .end()
        .scalar_node("temp_dir")?
        .default_value(Value::from("%kernel.project_dir%/var/uploads/tmp"))?
        .info("Temporary directory for chunk assembly")
        .end()
        .scalar_node("completed_prefix")?
        .default_value(Value::from(".tmp/completed"))?
        .cannot_be_empty()?
        .info("Single storage prefix for assembled temporary uploads")
        .end();
    Ok(())
}

fn add_uploads<P: Clone + 'static>(children: &NodeBuilder<P>) -> Result<(), Error> {
    children
        .scalar_node("chunk_size")?
        .default_value(Value::from("5M"))?
        .info("Size of each chunk (e.g. 5M, 10M)")
        .end()
        .integer_node("parallel_chunks")?
        .default_value(Value::from(3))?
        .min(1)?
        .max(10)?
        .end()
        .integer_node("signature_expiry")?
        .default_value(Value::from(3600))?
        .min(1)?
        .info("Time in seconds before signed URLs expire")
        .end()
        .integer_node("form_token_ttl")?
        .default_value(Value::from(86400))?
        .min(1)?
        .info("Maximum lifetime in seconds of the signed token stored in a submitted form; also capped by completed_ttl")
        .end()
        .integer_node("completed_ttl")?
        .default_value(Value::from(Uploader::DEFAULT_COMPLETED_TTL))?
        .min(60)?
        .info("Time in seconds before an assembled temporary upload expires")
        .end()
        .integer_node("max_pending_per_owner")?
        .default_value(Value::from(1000))?
        .min(1)?
        .end()
        .boolean_node("compression")?
        .default_false()?
        .info("Enable gzip compression for chunks")
        .end()
        .enum_node("integrity_algorithm")?
        .values(values(&Uploader::INTEGRITY_ALGORITHMS))?
        .default_value(Value::from("sha256"))?
        .info("Hash algorithm used for optional end-to-end file integrity verification")
        .end()
        .scalar_node("max_size")?
        .default_value(Value::from(Uploader::DEFAULT_MAX_SIZE))?
        .info("Maximum file size enforced server-side (0 = no limit, e.g. \"100M\")")
        .end()
        .array_node("allowed_types", None)?
        .scalar_prototype()?
        .end()
        .default_value(Value::from(PhpArray::new()))?
        .info("Allowed MIME types enforced server-side (empty = all types)")
        .end()
        .boolean_node("allow_anonymous")?
        .default_false()?
        .info("Accept uploads from visitors that Security cannot identify. Leave disabled unless the endpoints are meant to be public, and pair it with a rate_limiter and an UploadContextResolverInterface")
        .end()
        .scalar_node("rate_limiter")?
        .default_null()?
        .info("Service ID of a named framework.rate_limiter factory used to throttle upload initialization (for example \"limiter.ux_upload_init\")")
        .end();
    Ok(())
}

fn add_uploaders<P: Clone + 'static>(children: &NodeBuilder<P>) -> Result<(), Error> {
    children
        .array_node("uploaders", None)?
        .use_attribute_as_key("name", true)
        .array_prototype()?
        .children()
        .scalar_node("max_size")?
        .default_null()?
        .info("Maximum file size for this uploader (inherits global if null)")
        .end()
        .array_node("allowed_types", None)?
        .scalar_prototype()?
        .end()
        .default_null()?
        .info("Allowed MIME types for this uploader (inherits global if omitted)")
        .end()
        .scalar_node("chunk_size")?
        .default_null()?
        .info("Chunk size for this uploader (inherits global if null)")
        .end()
        .integer_node("parallel_chunks")?
        .default_null()?
        .min(1)?
        .max(10)?
        .info("Number of parallel chunks for this uploader (inherits global if null)")
        .end()
        .boolean_node("compression")?
        .default_null()?
        .info("Enable compression for this uploader (inherits global if null)")
        .end()
        .enum_node("integrity_algorithm")?
        .values(values(&Uploader::INTEGRITY_ALGORITHMS))?
        .default_null()?
        .info("Integrity algorithm for this uploader (inherits global if null)")
        .end()
        .integer_node("completed_ttl")?
        .default_null()?
        .min(60)?
        .info("Completed temporary upload TTL for this uploader (inherits global if null)")
        .end()
        .integer_node("max_pending_per_owner")?
        .default_null()?
        .min(1)?
        .end()
        .end()
        .end()
        .end();
    Ok(())
}
