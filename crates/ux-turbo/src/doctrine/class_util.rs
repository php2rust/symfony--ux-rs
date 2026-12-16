//! Port of `Symfony\UX\Turbo\Doctrine\ClassUtil`: the class of an entity,
//! through Doctrine proxies and lazy objects.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-turbo src/Doctrine/ClassUtil.php

use php_value::Value;

use crate::php::get_parent_class;

/// `LazyObjectInterface::class`.
const LAZY_OBJECT_INTERFACE: &str = "Symfony\\Component\\VarExporter\\LazyObjectInterface";

/// `ClassUtil::getEntityClass($entity)`.
#[must_use]
pub fn get_entity_class(entity: &Value) -> String {
    let Some(object) = entity.as_object() else {
        return String::new();
    };
    let class = object.class().to_owned();
    if class.contains("Proxies\\__CG__") || object.instance_of(LAZY_OBJECT_INTERFACE) {
        return get_parent_class(object).unwrap_or(class);
    }
    class
}
