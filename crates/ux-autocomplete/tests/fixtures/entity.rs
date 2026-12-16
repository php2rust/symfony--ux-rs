//! The fixture entities: the bodies of their constructors and methods
//! (the recorded classes declare the methods, not what they do).
//!
//! Upstream: symfony/ux-autocomplete tests/Fixtures/Entity/Category.php tests/Fixtures/Entity/CategoryTag.php tests/Fixtures/Entity/Ingredient.php tests/Fixtures/Entity/Product.php tests/Fixtures/Entity/ProductTag.php

#![expect(
    clippy::disallowed_types,
    reason = "entities are shared objects (Arc), as PHP shares them"
)]

use std::sync::{Arc, Once};

use foundry::object::instantiator::{Parameter, register_constructor};
use php_value::{Object, PhpArray, Thrown, Value};
use php2rust_doctrine_orm::collection_object::{self as collection, ArrayCollectionObject};
use php2rust_doctrine_orm::object::{
    Call, EntityObject, construct, invoke, method, register_method,
};
use php2rust_doctrine_orm::run_now::run_now;
use symfony_form::php;

/// `Category::class`.
pub const CATEGORY: &str = "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Entity\\Category";
/// `CategoryTag::class`.
pub const CATEGORY_TAG: &str = "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Entity\\CategoryTag";
/// `Ingredient::class`.
pub const INGREDIENT: &str = "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Entity\\Ingredient";
/// `Product::class`.
pub const PRODUCT: &str = "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Entity\\Product";
/// `ProductTag::class`.
pub const PRODUCT_TAG: &str = "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Entity\\ProductTag";

/// `new Product()`.
fn new_product() -> Value {
    construct(PRODUCT, &[]).map_or_else(
        |e| panic!("new Product(): {}", e.message.to_string_lossy()),
        Value::Object,
    )
}

/// `$this->$name`.
pub fn get(this: &Object, name: &str) -> Result<Value, Thrown> {
    let entity = this
        .downcast_ref::<EntityObject>()
        .ok_or_else(|| Thrown::new("Error", "not an entity", 0))?;
    Ok(entity.read(name)?.unwrap_or_default())
}

/// `$this->$name = $value`.
fn set(this: &Object, name: &str, value: Value) -> Result<(), Thrown> {
    let entity = this
        .downcast_ref::<EntityObject>()
        .ok_or_else(|| Thrown::new("Error", "not an entity", 0))?;
    entity.assign(name, value).map(drop)
}

/// `$entity->$method(...$arguments)`.
pub fn call(entity: &Value, name: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    let Value::Object(object) = entity else {
        return Err(Thrown::new(
            "Error",
            format!(
                "Call to a member function {name}() on {}",
                entity.debug_type()
            ),
            0,
        ));
    };
    invoke(object, name, Call::with(arguments))
}

/// A getter: `return $this->$property;`.
fn getter(class: &str, name: &'static str, property: &'static str) {
    register_method(class, name, method(move |this, _call| get(this, property)));
}

/// A fluent setter: `$this->$property = $value; return $this;`.
fn setter(class: &str, name: &'static str, property: &'static str) {
    register_method(
        class,
        name,
        method(move |this, call| {
            set(this, property, call.argument(0))?;
            Ok(Value::Object(this.clone()))
        }),
    );
}

/// A constructor that makes `ArrayCollection`s of `properties`.
fn constructor(class: &str, properties: &'static [&'static str]) {
    register_constructor(class, Vec::new());
    register_method(
        class,
        "__construct",
        method(move |this, _call| {
            for property in properties {
                set(
                    this,
                    property,
                    ArrayCollectionObject::value(PhpArray::new()),
                )?;
            }
            Ok(Value::Null)
        }),
    );
}

/// `$element === $this`.
fn is_this(element: &Value, this: &Object) -> bool {
    matches!(element, Value::Object(object) if Arc::ptr_eq(object, this))
}

/// An adder: `if (!$this->$property->contains($element)) {
/// $this->$property[] = $element; $element->$inverse($this); }` (no call
/// when `inverse` is `None`).
fn adder(class: &str, name: &'static str, property: &'static str, inverse: Option<&'static str>) {
    register_method(
        class,
        name,
        method(move |this, arguments| {
            let elements = get(this, property)?;
            let element = arguments.argument(0);
            if !run_now(collection::contains(&elements, &element))? {
                collection::add(&elements, element.clone())?;
                if let Some(inverse) = inverse {
                    call(&element, inverse, &[Value::Object(this.clone())])?;
                }
            }
            Ok(Value::Object(this.clone()))
        }),
    );
}

/// A remover that unsets the owning side: `if
/// ($this->$property->removeElement($element)) { if ($element->$getter()
/// === $this) { $element->$setter(null); } }`.
fn owning_remover(
    class: &str,
    name: &'static str,
    property: &'static str,
    (getter, setter): (&'static str, &'static str),
) {
    register_method(
        class,
        name,
        method(move |this, arguments| {
            let elements = get(this, property)?;
            let element = arguments.argument(0);
            if run_now(collection::remove_element(&elements, &element))?
                && is_this(&call(&element, getter, &[])?, this)
            {
                call(&element, setter, &[Value::Null])?;
            }
            Ok(Value::Object(this.clone()))
        }),
    );
}

/// A remover: `$this->$property->removeElement($element)`, then
/// `$element->$inverse($this)` when it was there and `inverse` is given.
fn remover(class: &str, name: &'static str, property: &'static str, inverse: Option<&'static str>) {
    register_method(
        class,
        name,
        method(move |this, arguments| {
            let elements = get(this, property)?;
            let element = arguments.argument(0);
            if run_now(collection::remove_element(&elements, &element))?
                && let Some(inverse) = inverse
            {
                call(&element, inverse, &[Value::Object(this.clone())])?;
            }
            Ok(Value::Object(this.clone()))
        }),
    );
}

/// The bodies of the entities' constructors and methods, once.
pub fn declare() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // class_exists() for the forms' data_class
        for class in [CATEGORY, CATEGORY_TAG, INGREDIENT, PRODUCT_TAG] {
            php::declare_class(class);
        }
        // ProductType's data_class: `new Product()` on submit
        php::register_class(PRODUCT, new_product);
        declare_category();
        declare_category_tag();
        declare_ingredient();
        declare_product();
        declare_product_tag();
    });
}

fn declare_category() {
    constructor(CATEGORY, &["products", "tags"]);
    getter(CATEGORY, "getId", "id");
    getter(CATEGORY, "getName", "name");
    setter(CATEGORY, "setName", "name");
    setter(CATEGORY, "setCode", "code");
    getter(CATEGORY, "getCode", "code");
    getter(CATEGORY, "getProducts", "products");
    adder(CATEGORY, "addProduct", "products", Some("setCategory"));
    owning_remover(
        CATEGORY,
        "removeProduct",
        "products",
        ("getCategory", "setCategory"),
    );
    getter(CATEGORY, "getTags", "tags");
    adder(CATEGORY, "addTag", "tags", Some("addCategory"));
    remover(CATEGORY, "removeTag", "tags", None);
    // __toString(): return $this->getName();
    register_method(
        CATEGORY,
        "__toString",
        method(|this, _call| call(&Value::Object(this.clone()), "getName", &[])),
    );
}

fn declare_category_tag() {
    constructor(CATEGORY_TAG, &["categories"]);
    getter(CATEGORY_TAG, "getId", "id");
    getter(CATEGORY_TAG, "getName", "name");
    setter(CATEGORY_TAG, "setName", "name");
    getter(CATEGORY_TAG, "getCategories", "categories");
    adder(CATEGORY_TAG, "addCategory", "categories", None);
    remover(CATEGORY_TAG, "removeCategory", "categories", None);
}

fn declare_ingredient() {
    // __construct(UuidV4 $id)
    register_constructor(INGREDIENT, vec![Parameter::required("id")]);
    register_method(
        INGREDIENT,
        "__construct",
        method(|this, call| {
            set(this, "id", call.argument(0))?;
            Ok(Value::Null)
        }),
    );
    getter(INGREDIENT, "getId", "id");
    getter(INGREDIENT, "getName", "name");
    setter(INGREDIENT, "setName", "name");
    register_method(
        INGREDIENT,
        "setProduct",
        method(|this, call| {
            set(this, "product", call.argument(0))?;
            Ok(Value::Null)
        }),
    );
    getter(INGREDIENT, "getProduct", "product");
}

fn declare_product() {
    constructor(PRODUCT, &["ingredients", "tags"]);
    getter(PRODUCT, "getId", "id");
    getter(PRODUCT, "getName", "name");
    setter(PRODUCT, "setName", "name");
    getter(PRODUCT, "getDescription", "description");
    setter(PRODUCT, "setDescription", "description");
    getter(PRODUCT, "getPrice", "price");
    setter(PRODUCT, "setPrice", "price");
    getter(PRODUCT, "isEnabled", "isEnabled");
    setter(PRODUCT, "setIsEnabled", "isEnabled");
    getter(PRODUCT, "getCategory", "category");
    setter(PRODUCT, "setCategory", "category");
    getter(PRODUCT, "getIngredients", "ingredients");
    adder(PRODUCT, "addIngredient", "ingredients", Some("setProduct"));
    owning_remover(
        PRODUCT,
        "removeIngredient",
        "ingredients",
        ("getProduct", "setProduct"),
    );
    getter(PRODUCT, "getTags", "tags");
    adder(PRODUCT, "addTag", "tags", Some("addProduct"));
    remover(PRODUCT, "removeTag", "tags", Some("removeProduct"));
}

fn declare_product_tag() {
    constructor(PRODUCT_TAG, &["products"]);
    getter(PRODUCT_TAG, "getId", "id");
    getter(PRODUCT_TAG, "getName", "name");
    setter(PRODUCT_TAG, "setName", "name");
    getter(PRODUCT_TAG, "getProducts", "products");
    adder(PRODUCT_TAG, "addProduct", "products", None);
    remover(PRODUCT_TAG, "removeProduct", "products", None);
}
