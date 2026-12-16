//! Port of `Symfony\UX\Autocomplete\Doctrine\EntitySearchUtil`: adds the
//! search `WHERE` clause for a query to a Doctrine query builder.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-autocomplete src/Doctrine/EntitySearchUtil.php

use php_value::numeric::{Number, numeric_value};
use php_value::{PhpArray, PhpString, Thrown, Value};
use php2rust_doctrine_dbal::WrapperParameterType;
use php2rust_doctrine_orm::query_builder::QueryBuilder;
use symfony_uid::{ulid, uuid};

use super::entity_metadata::EntityMetadata;
use super::entity_metadata_factory::EntityMetadataFactory;
use super::search_escaper::escape_dql_alias;

/// `EntitySearchUtil::class`.
pub const CLASS: &str = "Symfony\\UX\\Autocomplete\\Doctrine\\EntitySearchUtil";

/// `LIKE_ESCAPE_CHARACTER`: a backslash gives invalid SQL on
/// PostgreSQL, "!" is safe on every platform.
const LIKE_ESCAPE_CHARACTER: &str = "!";

/// `class EntitySearchUtil`.
#[derive(Debug, Clone)]
pub struct EntitySearchUtil {
    metadata_factory: EntityMetadataFactory,
}

/// What the query is, as the property types need it.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the six flags of the PHP method"
)]
struct QueryKind {
    is_numeric: bool,
    is_small_integer: bool,
    is_integer: bool,
    is_uuid: bool,
    is_ulid: bool,
}

impl QueryKind {
    fn of(query: &str) -> Self {
        let number = numeric_value(query.as_bytes());
        let is_digits = !query.is_empty() && query.bytes().all(|b| b.is_ascii_digit());
        let in_range = |min: i64, max: i64| {
            is_digits
                && match number {
                    Some(Number::Int(int)) => (min..=max).contains(&int),
                    // Digits too large for an int are a float above `max`.
                    Some(Number::Float(_)) | None => false,
                }
        };
        Self {
            is_numeric: number.is_some(),
            is_small_integer: in_range(-32768, 32767),
            is_integer: in_range(-2_147_483_648, 2_147_483_647),
            is_uuid: uuid::Uuid::is_valid(query.as_bytes(), uuid::FORMAT_RFC_4122),
            is_ulid: ulid::Ulid::is_valid(query.as_bytes(), ulid::FORMAT_BASE_32),
        }
    }
}

impl EntitySearchUtil {
    /// `new EntitySearchUtil($metadataFactory)`.
    #[must_use]
    pub const fn new(metadata_factory: EntityMetadataFactory) -> Self {
        Self { metadata_factory }
    }

    /// `addSearchClause($queryBuilder, $query, $entityClass,
    /// $searchableProperties)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for an association property without
    /// a field, and what Doctrine throws.
    pub fn add_search_clause(
        &self,
        query_builder: &mut QueryBuilder,
        query: &str,
        entity_class: &str,
        searchable_properties: Option<&[String]>,
    ) -> Result<(), Thrown> {
        let entity_metadata = self.metadata_factory.create(entity_class)?;

        let lowercase_query = query.to_lowercase();
        let kind = QueryKind::of(query);

        let numeric_query = match numeric_value(query.as_bytes()) {
            Some(Number::Int(int)) => Value::Int(int),
            Some(Number::Float(float)) => Value::Float(float),
            None => Value::from(query),
        };
        let text_query = format!(
            "%{}%",
            query_builder
                .get_entity_manager()
                .get_database_platform()
                .escape_string_for_like(&lowercase_query, LIKE_ESCAPE_CHARACTER)
        );
        let mut words_query = PhpArray::new();
        for word in lowercase_query.split(' ') {
            // a new list always has a next index
            let _ = words_query.push(Value::from(word));
        }

        let mut entities_already_joined: Vec<String> = Vec::new();
        let mut alias_already_used: Vec<String> = Vec::new();
        let searchable_properties = match searchable_properties {
            Some(properties) if !properties.is_empty() => properties.to_vec(),
            _ => entity_metadata.get_all_property_names(),
        };
        let mut expressions: Vec<Value> = Vec::new();
        for property_name in searchable_properties {
            let (entity_name, property_name, property_data_type) =
                if entity_metadata.is_association(&property_name) {
                    self.join_association(
                        query_builder,
                        &entity_metadata,
                        &property_name,
                        &mut entities_already_joined,
                        &mut alias_already_used,
                    )?
                } else {
                    let data_type = entity_metadata.get_property_data_type(&property_name)?;
                    (root_alias(query_builder)?, property_name, data_type)
                };

            let data_type = property_data_type.as_str();
            let is_small_integer_property = data_type == "smallint";
            let is_integer_property = data_type == "integer";
            let is_numeric_property = ["number", "bigint", "decimal", "float"].contains(&data_type);
            let is_text_property =
                ["string", "text", "citext", "array", "simple_array"].contains(&data_type);
            let is_guid_property = ["guid", "uuid"].contains(&data_type);
            let is_ulid_property = data_type == "ulid";
            let field = format!("{entity_name}.{property_name}");

            if (is_small_integer_property && kind.is_small_integer)
                || (is_integer_property && kind.is_integer)
                || (is_numeric_property && kind.is_numeric)
            {
                expressions.push(eq(query_builder, field, ":query_for_numbers"));
                query_builder.set_parameter("query_for_numbers", numeric_query.clone(), None);
            } else if is_guid_property && kind.is_uuid {
                expressions.push(eq(query_builder, field, ":query_for_uuids"));
                let type_ = (data_type == "uuid").then(|| WrapperParameterType::from("uuid"));
                query_builder.set_parameter("query_for_uuids", Value::from(query), type_);
            } else if is_ulid_property && kind.is_ulid {
                expressions.push(eq(query_builder, field, ":query_for_uuids"));
                query_builder.set_parameter(
                    "query_for_uuids",
                    Value::from(query),
                    Some(WrapperParameterType::from("ulid")),
                );
            } else if is_text_property {
                expressions.push(Value::from(format!(
                    "LOWER({field}) LIKE :query_for_text ESCAPE '{LIKE_ESCAPE_CHARACTER}'"
                )));
                query_builder.set_parameter(
                    "query_for_text",
                    Value::from(text_query.as_str()),
                    None,
                );

                let words = query_builder
                    .expr()
                    .r#in(&format!("LOWER({field})"), Value::from(":query_as_words"))?;
                expressions.push(Value::new_object(words));
                query_builder.set_parameter(
                    "query_as_words",
                    Value::Array(words_query.clone()),
                    None,
                );
            }
        }

        let or_x = query_builder.expr().or_x(expressions)?;
        query_builder.and_where(vec![Value::new_object(or_x)])?;
        Ok(())
    }

    /// The association branch of the loop: joins every entity on the path
    /// (e.g. `foo.bar.baz.qux`) and returns the alias, the property and
    /// its data type.
    fn join_association(
        &self,
        query_builder: &mut QueryBuilder,
        entity_metadata: &EntityMetadata,
        property_name: &str,
        entities_already_joined: &mut Vec<String>,
        alias_already_used: &mut Vec<String>,
    ) -> Result<(String, String, String), Thrown> {
        let associated_properties: Vec<&str> = property_name.split('.').collect();
        let num_associated_properties = associated_properties.len();

        if num_associated_properties == 1 {
            return Err(Thrown::new(
                "InvalidArgumentException",
                format!(
                    "The \"{property_name}\" property included in the setSearchFields() method is not a valid search field. When using associated properties in search, you must also define the exact field used in the search (e.g. '{property_name}.id', '{property_name}.name', etc.)"
                ),
                0,
            ));
        }

        let original_property_metadata =
            entity_metadata.get_association_metadata(associated_properties[0])?;
        let mut associated_entity_dto = self
            .metadata_factory
            .create(&target_entity(&original_property_metadata))?;

        let mut associated_entity_alias = String::new();
        let mut associated_property_name = "";
        for i in 0..num_associated_properties - 1 {
            let associated_entity_name = associated_properties[i];
            associated_entity_alias = escape_dql_alias(associated_entity_name);
            associated_property_name = associated_properties[i + 1];

            let associated_parent_name =
                if i > 0 && root_alias(query_builder)? != associated_properties[i - 1] {
                    Some(associated_properties[i - 1])
                } else {
                    None
                };

            // `$associatedParentName ? ... : ...`: "" and "0" are falsy.
            if let Some(parent) = associated_parent_name
                && !parent.is_empty()
                && parent != "0"
            {
                associated_entity_alias = format!("{parent}_{associated_entity_alias}");
            }

            if !entities_already_joined
                .iter()
                .any(|joined| joined == associated_entity_name)
                || !alias_already_used.contains(&associated_entity_alias)
            {
                let parent_entity_name = if i == 0 {
                    root_alias(query_builder)?
                } else {
                    associated_properties[i - 1].to_owned()
                };
                query_builder.left_join(
                    &format!("{parent_entity_name}.{associated_entity_name}"),
                    &associated_entity_alias,
                    None,
                    None,
                    None,
                )?;
                entities_already_joined.push(associated_entity_name.to_owned());
                alias_already_used.push(associated_entity_alias.clone());
            }

            if i + 2 < num_associated_properties {
                let property_metadata =
                    associated_entity_dto.get_association_metadata(associated_property_name)?;
                associated_entity_dto = self
                    .metadata_factory
                    .create(&target_entity(&property_metadata))?;
            }
        }

        let data_type = associated_entity_dto.get_property_data_type(associated_property_name)?;
        Ok((
            associated_entity_alias,
            associated_property_name.to_owned(),
            data_type,
        ))
    }
}

/// `$queryBuilder->getRootAliases()[0]` (null, so "", without one).
fn root_alias(query_builder: &QueryBuilder) -> Result<String, Thrown> {
    Ok(query_builder
        .get_root_aliases()?
        .into_iter()
        .next()
        .unwrap_or_default())
}

/// `$queryBuilder->expr()->eq($field, $parameter)`.
fn eq(query_builder: &QueryBuilder, field: String, parameter: &str) -> Value {
    Value::new_object(query_builder.expr().eq(field, parameter))
}

/// `$metadata['targetEntity']`.
fn target_entity(metadata: &PhpArray) -> String {
    metadata
        .get(&php_value::Key::from("targetEntity"))
        .and_then(Value::to_php_string)
        .map_or_default(|s: PhpString| s.to_string_lossy().into_owned())
}
