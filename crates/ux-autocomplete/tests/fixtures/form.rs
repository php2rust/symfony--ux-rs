//! The fixture form types of tests/Fixtures/Form and their constructors.
//!
//! Upstream: symfony/ux-autocomplete tests/Fixtures/Form/AlternateRouteAutocompleteType.php tests/Fixtures/Form/CategoryAutocompleteType.php tests/Fixtures/Form/CategoryNoChoiceLabelAutocompleteType.php tests/Fixtures/Form/CategoryWithCallbackAsCustomValue.php tests/Fixtures/Form/CategoryWithPropertyNameAsCustomValue.php tests/Fixtures/Form/CategoryWithChoiceFilterAutocompleteType.php tests/Fixtures/Form/CategoryWithChoicesAutocompleteType.php tests/Fixtures/Form/CategoryWithDefaultExtraOptionsAutocompleteType.php tests/Fixtures/Form/CategoryWithFilterQueryAutocompleteType.php tests/Fixtures/Form/CategoryWithPreferredChoicesAutocompleteType.php tests/Fixtures/Form/ColorAutocompleteType.php tests/Fixtures/Form/ColorWithChoiceLabelAutocompleteType.php tests/Fixtures/Form/ColorWithPreferredChoicesAutocompleteType.php tests/Fixtures/Form/IngredientAutocompleteType.php tests/Fixtures/Form/ProductType.php tests/Fixtures/Form/ProductWithTagsAutocompleteType.php

#![expect(
    clippy::disallowed_types,
    reason = "form types are shared (FormTypeRef is an Arc), as symfony-form's registry needs"
)]

use std::any::Any;
use std::sync::Arc;

use php_value::{Key, PhpArray, Thrown, Value, php_array};
use php2rust_doctrine_orm::run_now::run_now;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::Result as DiResult;
use symfony_doctrine_bridge::form::values::{
    EntityRepositoryObject, ObjectManagerObject, QueryBuilderObject,
};
use symfony_form::callable::Callable;
use symfony_form::dependency_injection::services::form_type_value;
use symfony_form::exception::Error;
use symfony_form::extension::core::types::{choice_type, text_type};
use symfony_form::form_builder_interface::{BuilderChild, FormBuilderInterface};
use symfony_form::form_type_interface::FormTypeInterface;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_options_resolver::exception::Error as OptionsError;
use symfony_options_resolver::{DefaultValue, OptionsResolver};
use symfony_ux_autocomplete::form::wrapped_entity_type_autocompleter::FilterQueryBuilder;
use symfony_ux_autocomplete::form::{autocomplete_choice_type, base_entity_autocomplete_type};
use symfony_ux_autocomplete::security::SecurityHelper;

use super::autocompleter::{argument, is_granted_unless_test_security, request_stack};
use super::entity::{CATEGORY, INGREDIENT, PRODUCT, call};
use super::{
    ALTERNATE_ROUTE_AUTOCOMPLETE_TYPE, CATEGORY_WITH_CALLBACK_AS_CUSTOM_VALUE,
    CATEGORY_WITH_PROPERTY_NAME_AS_CUSTOM_VALUE,
};

/// `CategoryAutocompleteType::class`.
pub const CATEGORY_AUTOCOMPLETE_TYPE: &str =
    "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Form\\CategoryAutocompleteType";
/// `CategoryNoChoiceLabelAutocompleteType::class`.
pub const CATEGORY_NO_CHOICE_LABEL_AUTOCOMPLETE_TYPE: &str =
    "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Form\\CategoryNoChoiceLabelAutocompleteType";
/// `CategoryWithChoiceFilterAutocompleteType::class`.
pub const CATEGORY_WITH_CHOICE_FILTER_AUTOCOMPLETE_TYPE: &str =
    "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Form\\CategoryWithChoiceFilterAutocompleteType";
/// `CategoryWithChoicesAutocompleteType::class`.
pub const CATEGORY_WITH_CHOICES_AUTOCOMPLETE_TYPE: &str =
    "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Form\\CategoryWithChoicesAutocompleteType";
/// `CategoryWithDefaultExtraOptionsAutocompleteType::class`.
pub const CATEGORY_WITH_DEFAULT_EXTRA_OPTIONS_AUTOCOMPLETE_TYPE: &str = "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Form\\CategoryWithDefaultExtraOptionsAutocompleteType";
/// `CategoryWithFilterQueryAutocompleteType::class`.
pub const CATEGORY_WITH_FILTER_QUERY_AUTOCOMPLETE_TYPE: &str =
    "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Form\\CategoryWithFilterQueryAutocompleteType";
/// `CategoryWithPreferredChoicesAutocompleteType::class`.
pub const CATEGORY_WITH_PREFERRED_CHOICES_AUTOCOMPLETE_TYPE: &str = "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Form\\CategoryWithPreferredChoicesAutocompleteType";
/// `ColorWithChoiceLabelAutocompleteType::class`.
pub const COLOR_WITH_CHOICE_LABEL_AUTOCOMPLETE_TYPE: &str =
    "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Form\\ColorWithChoiceLabelAutocompleteType";
/// `ColorWithPreferredChoicesAutocompleteType::class`.
pub const COLOR_WITH_PREFERRED_CHOICES_AUTOCOMPLETE_TYPE: &str =
    "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Form\\ColorWithPreferredChoicesAutocompleteType";
/// `ColorAutocompleteType::class`.
pub const COLOR_AUTOCOMPLETE_TYPE: &str =
    "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Form\\ColorAutocompleteType";
/// `IngredientAutocompleteType::class`.
pub const INGREDIENT_AUTOCOMPLETE_TYPE: &str =
    "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Form\\IngredientAutocompleteType";
/// `ProductType::class`.
pub const PRODUCT_TYPE: &str = "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Form\\ProductType";
/// `ProductWithTagsAutocompleteType::class`.
pub const PRODUCT_WITH_TAGS_AUTOCOMPLETE_TYPE: &str =
    "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Form\\ProductWithTagsAutocompleteType";

/// An options-resolver exception, as the form throws it.
fn options_error(error: &OptionsError) -> Error {
    Error::php(Thrown::new(
        error.class().name(),
        error.message().to_string_lossy().into_owned(),
        0,
    ))
}

/// `$resolver->setDefaults($defaults)`.
fn set_defaults(
    resolver: &OptionsResolver,
    defaults: Vec<(&'static str, DefaultValue)>,
) -> Result<(), Error> {
    resolver
        .set_defaults(defaults)
        .map(|_| ())
        .map_err(|e| options_error(&e))
}

/// A plain default value.
fn value(value: impl Into<Value>) -> DefaultValue {
    DefaultValue::Value(value.into())
}

/// `'<strong>'.$entity->getName().'</strong>'`.
fn strong_name(arguments: &[Value]) -> Result<Value, Error> {
    let entity = arguments.first().cloned().unwrap_or(Value::Null);
    let name = call(&entity, "getName", &[])?;
    let name = name
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned());
    Ok(Value::from(format!("<strong>{name}</strong>")))
}

/// The repository a `query_builder` callable receives.
fn repository(arguments: &[Value]) -> Result<EntityRepositoryObject, Error> {
    arguments
        .first()
        .and_then(Value::as_object)
        .and_then(|object| object.downcast_ref::<EntityRepositoryObject>().cloned())
        .ok_or_else(|| {
            Error::php(Thrown::new(
                "TypeError",
                "{closure}(): Argument #1 ($repository) must be of type Doctrine\\ORM\\EntityRepository",
                0,
            ))
        })
}

/// What a fixture's `getParent()` names.
#[derive(Debug, Clone, Copy)]
enum Parent {
    Entity,
    Choice,
}

impl Parent {
    fn class(self) -> String {
        match self {
            Self::Entity => base_entity_autocomplete_type::CLASS.to_owned(),
            Self::Choice => autocomplete_choice_type::CLASS.to_owned(),
        }
    }
}

/// The fixture types that only set defaults over their parent.
#[derive(Debug)]
struct DefaultsType {
    class: &'static str,
    parent: Parent,
    defaults: fn() -> Vec<(&'static str, DefaultValue)>,
}

impl FormTypeInterface for DefaultsType {
    fn class(&self) -> &'static str {
        self.class
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        set_defaults(resolver, (self.defaults)())
    }

    fn get_parent(&self) -> Option<String> {
        Some(self.parent.class())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `AlternateRouteAutocompleteType::configureOptions()`.
fn alternate_route_defaults() -> Vec<(&'static str, DefaultValue)> {
    vec![
        ("class", value(INGREDIENT)),
        (
            "choice_label",
            value(
                Callable::new(|arguments| {
                    let ingredient = arguments.first().cloned().unwrap_or(Value::Null);
                    Ok(call(&ingredient, "getName", &[])?)
                })
                .to_value(),
            ),
        ),
        ("multiple", value(true)),
    ]
}

/// `CategoryNoChoiceLabelAutocompleteType::configureOptions()`.
fn category_no_choice_label_defaults() -> Vec<(&'static str, DefaultValue)> {
    vec![
        ("class", value(CATEGORY)),
        ("placeholder", value("What should we eat?")),
    ]
}

/// `CategoryWithCallbackAsCustomValue::configureOptions()`.
fn category_with_callback_defaults() -> Vec<(&'static str, DefaultValue)> {
    vec![
        ("class", value(CATEGORY)),
        ("placeholder", value("What should we eat?")),
        (
            "choice_value",
            value(
                Callable::new(|arguments| {
                    // `$category?->getCode()`
                    match arguments.first() {
                        None | Some(Value::Null) => Ok(Value::Null),
                        Some(category) => Ok(call(category, "getCode", &[])?),
                    }
                })
                .to_value(),
            ),
        ),
    ]
}

/// `CategoryWithPropertyNameAsCustomValue::configureOptions()`.
fn category_with_property_name_defaults() -> Vec<(&'static str, DefaultValue)> {
    vec![
        ("class", value(CATEGORY)),
        ("placeholder", value("What should we eat?")),
        ("choice_value", value("code")),
    ]
}

/// `ColorAutocompleteType::configureOptions()`.
fn color_defaults() -> Vec<(&'static str, DefaultValue)> {
    vec![
        (
            "choices",
            value(php_array! {
                "Red" => "red",
                "Green" => "green",
                "Blue" => "blue",
                "Yellow" => "yellow",
                "Purple" => "purple",
                "Orange" => "orange",
                "Pink" => "pink",
                "Brown" => "brown",
                "Black" => "black",
                "White" => "white",
                "Gray" => "gray",
                "Cyan" => "cyan",
            }),
        ),
        ("placeholder", value("Pick a color")),
        ("max_results", value(5)),
    ]
}

/// `$repository->findBy($criteria, $orderBy)` of the categories.
fn find_categories(
    entity_manager: &Value,
    criteria: &PhpArray,
    order_by: Option<&PhpArray>,
) -> Result<Value, OptionsError> {
    let find = || {
        let repository = ObjectManagerObject::entity_manager_of(entity_manager)
            .ok_or_else(|| Thrown::new("TypeError", "not an entity manager", 0))?
            .get_repository(CATEGORY)?;
        run_now(repository.find_by(criteria, order_by, None, None))
    };
    find()
        .map(|entities| Value::Array(PhpArray::list(entities.into_iter().map(Value::Object))))
        .map_err(|e| OptionsError::other(e.class, e.message))
}

/// `CategoryWithChoiceFilterAutocompleteType::configureOptions()`.
fn category_with_choice_filter_defaults() -> Vec<(&'static str, DefaultValue)> {
    vec![
        ("class", value(CATEGORY)),
        ("choice_label", value("name")),
        (
            "choice_filter",
            value(
                Callable::new(|arguments| match arguments.first() {
                    None | Some(Value::Null) => Ok(Value::Bool(false)),
                    Some(category) => Ok(Value::Bool(
                        call(category, "getCode", &[])?.identical(&Value::from("public")),
                    )),
                })
                .to_value(),
            ),
        ),
    ]
}

/// `CategoryWithChoicesAutocompleteType::configureOptions()`.
fn category_with_choices_defaults() -> Vec<(&'static str, DefaultValue)> {
    vec![
        ("class", value(CATEGORY)),
        ("choice_label", value("name")),
        (
            "choices",
            DefaultValue::lazy(|options| {
                find_categories(
                    &options.offset_get("em")?,
                    &php_array! { "code" => "public" },
                    None,
                )
            }),
        ),
    ]
}

/// `CategoryWithDefaultExtraOptionsAutocompleteType::configureOptions()`.
fn category_with_default_extra_options_defaults() -> Vec<(&'static str, DefaultValue)> {
    vec![
        ("class", value(CATEGORY)),
        ("choice_label", value("name")),
        ("extra_options", value(php_array! { "code" => "public" })),
        (
            "query_builder",
            DefaultValue::lazy(|options| {
                let code = match &options.offset_get("extra_options")? {
                    Value::Array(extra) => extra.get(&Key::from("code")).cloned(),
                    _ => None,
                };
                Ok(Callable::new(move |arguments| {
                    let make = repository(arguments)?.create_query_builder("category");
                    let code = code.clone();
                    Ok(QueryBuilderObject::value(Arc::new(move || {
                        let mut qb = make()?;
                        if let Some(code) = &code {
                            qb.and_where(vec![Value::from("category.code = :code")])?
                                .set_parameter("code", code.clone(), None);
                        }
                        Ok(qb)
                    })))
                })
                .to_value())
            }),
        ),
    ]
}

/// `CategoryWithFilterQueryAutocompleteType::configureOptions()`.
fn category_with_filter_query_defaults() -> Vec<(&'static str, DefaultValue)> {
    vec![
        ("class", value(CATEGORY)),
        (
            "filter_query",
            value(
                Callable::new(|arguments| {
                    let query = arguments.get(1).cloned().unwrap_or(Value::Null);
                    if !query.is_truthy() {
                        return Ok(Value::Null);
                    }
                    let query = query.to_php_string().unwrap_or_default();
                    let builder = arguments.first().cloned().unwrap_or(Value::Null);
                    FilterQueryBuilder::with(&builder, |qb| {
                        qb.and_where(vec![Value::from("entity.name LIKE :filter")])?
                            .set_parameter(
                                "filter",
                                format!("%{}%", query.to_string_lossy()),
                                None,
                            );
                        Ok::<_, Thrown>(())
                    })
                    .expect("the query builder")?;
                    Ok(Value::Null)
                })
                .to_value(),
            ),
        ),
    ]
}

/// `ColorWithChoiceLabelAutocompleteType::configureOptions()`.
fn color_with_choice_label_defaults() -> Vec<(&'static str, DefaultValue)> {
    vec![
        (
            "choices",
            value(php_array! {
                "Red (#ff0000)" => "red",
                "Green (#00ff00)" => "green",
            }),
        ),
        (
            "choice_label",
            value(
                Callable::new(|arguments| {
                    // `strstr($key, ' (', true)`
                    let key = arguments
                        .get(1)
                        .and_then(Value::to_php_string)
                        .unwrap_or_default();
                    let key = key.to_string_lossy();
                    Ok(Value::from(key.split(" (").next().unwrap_or_default()))
                })
                .to_value(),
            ),
        ),
    ]
}

/// `ColorWithPreferredChoicesAutocompleteType::configureOptions()`.
fn color_with_preferred_choices_defaults() -> Vec<(&'static str, DefaultValue)> {
    vec![
        (
            "choices",
            value(php_array! {
                "Red" => "red",
                "Green" => "green",
                "Blue" => "blue",
                "Yellow" => "yellow",
                "Orange" => "orange",
                "Pink" => "pink",
            }),
        ),
        (
            "preferred_choices",
            value(PhpArray::list([Value::from("pink"), Value::from("blue")])),
        ),
        ("max_results", value(3)),
    ]
}

/// `CategoryWithPreferredChoicesAutocompleteType`: its preferred choices
/// come from the entity manager.
struct CategoryWithPreferredChoicesAutocompleteType {
    entity_manager: Value,
}

impl FormTypeInterface for CategoryWithPreferredChoicesAutocompleteType {
    fn class(&self) -> &'static str {
        CATEGORY_WITH_PREFERRED_CHOICES_AUTOCOMPLETE_TYPE
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        let entity_manager = self.entity_manager.clone();
        set_defaults(
            resolver,
            vec![
                ("class", value(CATEGORY)),
                ("choice_label", value("name")),
                (
                    "query_builder",
                    value(
                        Callable::new(|arguments| {
                            let make = repository(arguments)?.create_query_builder("category");
                            Ok(QueryBuilderObject::value(Arc::new(move || {
                                let mut qb = make()?;
                                qb.order_by("category.name", Some("ASC".into()))?;
                                Ok(qb)
                            })))
                        })
                        .to_value(),
                    ),
                ),
                (
                    "preferred_choices",
                    DefaultValue::lazy(move |_| {
                        find_categories(
                            &entity_manager,
                            &php_array! { "code" => "preferred" },
                            Some(&php_array! { "name" => "DESC" }),
                        )
                    }),
                ),
                ("max_results", value(2)),
            ],
        )
    }

    fn get_parent(&self) -> Option<String> {
        Some(Parent::Entity.class())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `IngredientAutocompleteType::configureOptions()`.
fn ingredient_defaults() -> Vec<(&'static str, DefaultValue)> {
    vec![
        ("class", value(INGREDIENT)),
        ("choice_label", value(Callable::new(strong_name).to_value())),
        ("multiple", value(true)),
        (
            "query_builder",
            // function (Options $options): callable
            DefaultValue::lazy(|options| {
                let extra_options = options.offset_get("extra_options")?;
                let banned = match &extra_options {
                    Value::Array(extra) => extra
                        .get(&Key::from("banned_ingredient"))
                        .cloned()
                        .unwrap_or(Value::Null),
                    _ => Value::Null,
                };
                Ok(Callable::new(move |arguments| {
                    let make = repository(arguments)?.create_query_builder("o");
                    let banned = banned.clone();
                    Ok(QueryBuilderObject::value(Arc::new(move || {
                        let mut qb = make()?;
                        if banned.is_truthy() {
                            qb.and_where(vec![Value::from("o.name != :banned_ingredient")])?
                                .set_parameter("banned_ingredient", banned.clone(), None);
                        }
                        Ok(qb)
                    })))
                })
                .to_value())
            }),
        ),
    ]
}

/// `ProductWithTagsAutocompleteType::configureOptions()`.
fn product_with_tags_defaults() -> Vec<(&'static str, DefaultValue)> {
    vec![
        ("class", value(PRODUCT)),
        ("choice_label", value(Callable::new(strong_name).to_value())),
        ("multiple", value(true)),
        (
            "searchable_fields",
            value(PhpArray::list([
                Value::from("tags.name"),
                Value::from("category.tags.name"),
            ])),
        ),
    ]
}

/// `CategoryAutocompleteType`: its `security` option reads the request.
#[derive(Debug)]
struct CategoryAutocompleteType {
    request_stack: RequestStack,
}

impl FormTypeInterface for CategoryAutocompleteType {
    fn class(&self) -> &'static str {
        CATEGORY_AUTOCOMPLETE_TYPE
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        let request_stack = self.request_stack.clone();
        set_defaults(
            resolver,
            vec![
                ("class", value(CATEGORY)),
                ("choice_label", value(Callable::new(strong_name).to_value())),
                (
                    "query_builder",
                    value(Callable::new(|arguments| {
                        let make = repository(arguments)?.create_query_builder("category");
                        Ok(QueryBuilderObject::value(Arc::new(move || {
                            let mut qb = make()?;
                            qb.and_where(vec![Value::from("category.name LIKE :search")])?
                                .set_parameter("search", "%foo%", None);
                            Ok(qb)
                        })))
                    })
                    .to_value()),
                ),
                (
                    "security",
                    value(Callable::new(move |arguments| {
                        let security = arguments
                            .first()
                            .and_then(SecurityHelper::of)
                            .ok_or_else(|| {
                                Error::php(Thrown::new(
                                    "TypeError",
                                    "{closure}(): Argument #1 ($security) must be of type Symfony\\Bundle\\SecurityBundle\\Security",
                                    0,
                                ))
                            })?;
                        Ok(Value::Bool(is_granted_unless_test_security(
                            &request_stack,
                            &security,
                        )?))
                    })
                    .to_value()),
                ),
                ("placeholder", value("What should we eat?")),
                (
                    "attr",
                    value(php_array! { "data-controller" => "custom-autocomplete" }),
                ),
                ("max_results", value(25)),
                ("max_options", value(60)),
                ("min_characters", value(2)),
            ],
        )
    }

    fn get_parent(&self) -> Option<String> {
        Some(Parent::Entity.class())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `ProductType`.
#[derive(Debug)]
struct ProductType;

impl FormTypeInterface for ProductType {
    fn class(&self) -> &'static str {
        PRODUCT_TYPE
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        let fields: Vec<(&str, &str, PhpArray)> = vec![
            (
                "category",
                CATEGORY_AUTOCOMPLETE_TYPE,
                php_array! { "extra_options" => php_array! { "some" => "cool_option" } },
            ),
            (
                "ingredients",
                INGREDIENT_AUTOCOMPLETE_TYPE,
                php_array! {
                    "extra_options" => php_array! { "banned_ingredient" => "Modified Flour" },
                },
            ),
            (
                "portionSize",
                choice_type::CLASS,
                php_array! {
                    "choices" => php_array! {
                        "extra small <span>🥨</span>" => "xs",
                        "small" => "s",
                        "medium" => "m",
                        "large" => "l",
                        "extra large" => "xl",
                        "all you can eat" => "∞",
                    },
                    "options_as_html" => true,
                    "autocomplete" => true,
                    "mapped" => false,
                },
            ),
            (
                "tags",
                text_type::CLASS,
                php_array! {
                    "mapped" => false,
                    "autocomplete" => true,
                    "tom_select_options" => php_array! {
                        "create" => true,
                        "createOnBlur" => true,
                    },
                },
            ),
            (
                "portionSizeResetOnFocus",
                choice_type::CLASS,
                php_array! {
                    "choices" => php_array! { "small" => "s", "medium" => "m", "large" => "l" },
                    "autocomplete" => true,
                    "reset_on_focus" => true,
                    "mapped" => false,
                },
            ),
        ];
        for (name, type_, options) in fields {
            builder.add(BuilderChild::from(name), Some(type_), options)?;
        }
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        set_defaults(
            resolver,
            vec![
                ("data_class", value(PRODUCT)),
                ("csrf_protection", value(false)),
            ],
        )
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// The `defaults()` of a fixture type.
type Defaults = fn() -> Vec<(&'static str, DefaultValue)>;

/// The fixture types that only set defaults.
const DEFAULTS_TYPES: [(&str, Parent, Defaults); 13] = [
    (
        CATEGORY_WITH_CHOICE_FILTER_AUTOCOMPLETE_TYPE,
        Parent::Entity,
        category_with_choice_filter_defaults,
    ),
    (
        CATEGORY_WITH_CHOICES_AUTOCOMPLETE_TYPE,
        Parent::Entity,
        category_with_choices_defaults,
    ),
    (
        CATEGORY_WITH_DEFAULT_EXTRA_OPTIONS_AUTOCOMPLETE_TYPE,
        Parent::Entity,
        category_with_default_extra_options_defaults,
    ),
    (
        CATEGORY_WITH_FILTER_QUERY_AUTOCOMPLETE_TYPE,
        Parent::Entity,
        category_with_filter_query_defaults,
    ),
    (
        COLOR_WITH_CHOICE_LABEL_AUTOCOMPLETE_TYPE,
        Parent::Choice,
        color_with_choice_label_defaults,
    ),
    (
        COLOR_WITH_PREFERRED_CHOICES_AUTOCOMPLETE_TYPE,
        Parent::Choice,
        color_with_preferred_choices_defaults,
    ),
    (
        ALTERNATE_ROUTE_AUTOCOMPLETE_TYPE,
        Parent::Entity,
        alternate_route_defaults,
    ),
    (
        CATEGORY_NO_CHOICE_LABEL_AUTOCOMPLETE_TYPE,
        Parent::Entity,
        category_no_choice_label_defaults,
    ),
    (
        CATEGORY_WITH_CALLBACK_AS_CUSTOM_VALUE,
        Parent::Entity,
        category_with_callback_defaults,
    ),
    (
        CATEGORY_WITH_PROPERTY_NAME_AS_CUSTOM_VALUE,
        Parent::Entity,
        category_with_property_name_defaults,
    ),
    (COLOR_AUTOCOMPLETE_TYPE, Parent::Choice, color_defaults),
    (
        INGREDIENT_AUTOCOMPLETE_TYPE,
        Parent::Entity,
        ingredient_defaults,
    ),
    (
        PRODUCT_WITH_TAGS_AUTOCOMPLETE_TYPE,
        Parent::Entity,
        product_with_tags_defaults,
    ),
];

/// `$class`'s metadata (the recorded one, if any) with `constructor`.
fn add_constructor(
    registry: &mut ClassRegistry,
    class: &str,
    constructor: impl Fn(&PhpArray) -> DiResult<Value> + Send + Sync + 'static,
) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// The constructors of the fixture form types.
pub fn register_classes(registry: &mut ClassRegistry) {
    for (class, parent, defaults) in DEFAULTS_TYPES {
        add_constructor(registry, class, move |_| {
            Ok(form_type_value(Arc::new(DefaultsType {
                class,
                parent,
                defaults,
            })))
        });
    }
    add_constructor(registry, CATEGORY_AUTOCOMPLETE_TYPE, |arguments| {
        let request_stack = request_stack(CATEGORY_AUTOCOMPLETE_TYPE, arguments, 0)?;
        Ok(form_type_value(Arc::new(CategoryAutocompleteType {
            request_stack,
        })))
    });
    add_constructor(
        registry,
        CATEGORY_WITH_PREFERRED_CHOICES_AUTOCOMPLETE_TYPE,
        |arguments| {
            Ok(form_type_value(Arc::new(
                CategoryWithPreferredChoicesAutocompleteType {
                    entity_manager: argument(arguments, 0, "entityManager"),
                },
            )))
        },
    );
    add_constructor(registry, PRODUCT_TYPE, |_| {
        Ok(form_type_value(Arc::new(ProductType)))
    });
}
