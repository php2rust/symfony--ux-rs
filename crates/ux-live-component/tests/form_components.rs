//! The form fixtures of the test kernel: the DTOs `Tests\Fixtures\Dto\BlogPost`
//! and `Comment`, the form types `Tests\Fixtures\Form\BlogPostFormType`,
//! `CommentFormType`, `BlogPostFormLiveCollectionType` and `UserFormType`,
//! and the
//! components `FormWithCollectionTypeComponent`,
//! `FormWithLiveCollectionTypeComponent` (`ComponentWithFormTrait`,
//! `LiveCollectionTrait`), `FormComponentWithManyDifferentFieldsType` and
//! `FormWithUserInterfaceComponent` (`ComponentWithFormTrait`), as
//! hand-written objects over the recorded classes.
//!
//! `BlogPost::$comments` is a PHP array here: upstream's constructor makes
//! it a Doctrine `ArrayCollection` ("makes the class more complex &
//! realistic"), and doctrine/collections is not a dependency of this port.
//! The form renders and submits a collection field the same way for both.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "a form type is shared (FormTypeRef is an Arc), as symfony-form's registry needs"
)]

use std::any::Any;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::{fmt, mem};

use php_value::ops::to_int;
use php_value::reflection::{ClassInfo, PropertyInfo, PropertyStore};
use php_value::value::new_object;
use php_value::{Key, Object, PhpArray, PhpObject, Thrown, Value, php_array};
use php2rust_doctrine_orm::collection_object::ArrayCollectionObject;
use symfony_form::dependency_injection::services::form_factory_of;
use symfony_form::exception::Error as FormError;
use symfony_form::extension::core::types::{collection_type, text_type, textarea_type};
use symfony_form::form_builder_interface::{BuilderChild, FormBuilderInterface};
use symfony_form::form_interface::FormRef;
use symfony_form::form_registry;
use symfony_form::form_type_interface::{FormTypeInterface, FormTypeRef};
use symfony_form::form_view::{FormViewRef, view_object};
use symfony_form::php::{declare_class, register_class};
use symfony_options_resolver::OptionsResolver;
use symfony_options_resolver::exception::Error as ResolverError;
use symfony_property_access::dependency_injection::PropertyAccessorObject;
use symfony_type_info::class_table;
use symfony_ux_live_component::component_with_form_trait::{
    ComponentWithFormTrait, Error as FormTraitError, FormState,
};
use symfony_ux_live_component::form::types::{LiveCollectionType, live_collection_type};
use symfony_ux_live_component::live_collection_trait::{
    Error as CollectionError, LiveCollectionTrait,
};
use symfony_validator::constraints::arguments::{Arguments, new_constraint};
use symfony_validator::php::attribute::{self, Argument, Attribute, ClassAttributes};
use symfony_validator::validator::ConstraintObject;

use crate::many_fields_form::{self, FormWithManyDifferentFieldsType};

const BLOG_POST: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Dto\\BlogPost";
const COMMENT: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Dto\\Comment";
const BLOG_POST_FORM_TYPE: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Form\\BlogPostFormType";
const COMMENT_FORM_TYPE: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Form\\CommentFormType";
const BLOG_POST_FORM_LIVE_COLLECTION_TYPE: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Form\\BlogPostFormLiveCollectionType";

/// `FormWithCollectionTypeComponent::class`.
pub const FORM_WITH_COLLECTION_TYPE: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Component\\FormWithCollectionTypeComponent";
/// `FormWithLiveCollectionTypeComponent::class`.
pub const FORM_WITH_LIVE_COLLECTION_TYPE: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Component\\FormWithLiveCollectionTypeComponent";

/// `FormWithUserInterfaceComponent::class`.
pub const FORM_WITH_USER_INTERFACE: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Component\\FormWithUserInterfaceComponent";
const USER: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Entity\\User";
const USER_FORM_TYPE: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Form\\UserFormType";

/// `FormComponentWithManyDifferentFieldsType::class`.
pub const FORM_WITH_MANY_DIFFERENT_FIELDS_TYPE: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Component\\FormComponentWithManyDifferentFieldsType";

const NOT_BLANK: &str = "Symfony\\Component\\Validator\\Constraints\\NotBlank";
const LENGTH: &str = "Symfony\\Component\\Validator\\Constraints\\Length";

/// `class BlogPost { #[NotBlank(...)] public $title; #[Length(...)]
/// public $content; public $comments; }`.
static BLOG_POST_CLASS: LazyLock<ClassInfo> = LazyLock::new(|| {
    let property = |name| {
        let mut property = PropertyInfo::new(name);
        BLOG_POST.clone_into(&mut property.class);
        property
    };
    ClassInfo::new(BLOG_POST)
        .property(property("title"))
        .property(property("content"))
        .property(property("comments"))
});

/// `class Comment { public ?string $content; public ?BlogPost $blogPost; }`.
static COMMENT_CLASS: LazyLock<ClassInfo> = LazyLock::new(|| {
    let property = |name, ty| {
        let mut property = PropertyInfo::new(name).typed(ty);
        COMMENT.clone_into(&mut property.class);
        property
    };
    ClassInfo::new(COMMENT)
        .property(property("content", "?string"))
        .property(property("blogPost", &format!("?{BLOG_POST}")))
});

/// An object of a DTO class: its public properties.
#[derive(Debug)]
struct Dto {
    info: &'static ClassInfo,
    store: PropertyStore,
}

impl PhpObject for Dto {
    fn class(&self) -> &str {
        &self.info.name
    }

    fn properties(&self) -> PhpArray {
        self.store.to_array()
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(self.info)
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.store)
    }
}

/// `new BlogPost()`.
fn blog_post() -> Value {
    let post = Dto {
        info: &BLOG_POST_CLASS,
        store: PropertyStore::new(&BLOG_POST_CLASS),
    };
    // $this->comments = new ArrayCollection();
    post.store.set("comments", Value::Array(PhpArray::new()));
    Value::Object(new_object(post))
}

/// `new BlogPost()` with a title, a content and the comments that its
/// constructor makes: an `ArrayCollection`, as upstream's.
pub fn blog_post_with(title: Value, content: Value, comments: PhpArray) -> Value {
    let post = blog_post();
    let store = post
        .as_object()
        .and_then(|post| post.property_store())
        .expect("the properties");
    store.set("title", title);
    store.set("content", content);
    store.set("comments", ArrayCollectionObject::value(comments));
    post
}

/// `new Comment()`.
fn comment() -> Value {
    Value::Object(new_object(Dto {
        info: &COMMENT_CLASS,
        store: PropertyStore::new(&COMMENT_CLASS),
    }))
}

/// `new $class(...$arguments)` of a constraint, as a value.
pub fn constraint(class: &str, arguments: &[(&str, Value)]) -> Value {
    let arguments = Arguments(
        arguments
            .iter()
            .map(|(name, value)| (Some((*name).to_owned()), value.clone()))
            .collect(),
    );
    ConstraintObject::value(new_constraint(class, arguments).expect("constraint"))
}

fn resolver_error(error: &ResolverError) -> FormError {
    FormError::php(Thrown::new(
        error.class().name(),
        error.message().clone(),
        0,
    ))
}

/// `$resolver->setDefaults(['data_class' => $class])`.
fn data_class(resolver: &OptionsResolver, class: &str) -> Result<(), FormError> {
    resolver
        .set_defaults([("data_class", Value::from(class))])
        .map(drop)
        .map_err(|e| resolver_error(&e))
}

/// `title`, `content` and `comments` (of type `collection`, entries of
/// `CommentFormType`).
fn add_blog_post_fields(
    builder: &dyn FormBuilderInterface,
    collection: &str,
) -> Result<(), FormError> {
    builder.add(
        BuilderChild::from("title"),
        Some(text_type::CLASS),
        PhpArray::new(),
    )?;
    builder.add(
        BuilderChild::from("content"),
        Some(textarea_type::CLASS),
        PhpArray::new(),
    )?;
    builder.add(
        BuilderChild::from("comments"),
        Some(collection),
        php_array! {
            "entry_type" => COMMENT_FORM_TYPE,
            "allow_add" => true,
            "allow_delete" => true,
        },
    )?;
    Ok(())
}

/// `Tests\Fixtures\Form\BlogPostFormType`.
struct BlogPostFormType;

impl FormTypeInterface for BlogPostFormType {
    fn class(&self) -> &'static str {
        BLOG_POST_FORM_TYPE
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        _options: &PhpArray,
    ) -> Result<(), FormError> {
        add_blog_post_fields(builder, collection_type::CLASS)
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), FormError> {
        data_class(resolver, BLOG_POST)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `Tests\Fixtures\Form\UserFormType`.
struct UserFormType;

impl FormTypeInterface for UserFormType {
    fn class(&self) -> &'static str {
        USER_FORM_TYPE
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        _options: &PhpArray,
    ) -> Result<(), FormError> {
        builder.add(
            BuilderChild::from("username"),
            Some(text_type::CLASS),
            PhpArray::new(),
        )?;
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), FormError> {
        data_class(resolver, USER)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `Tests\Fixtures\Form\BlogPostFormLiveCollectionType`.
struct BlogPostFormLiveCollectionType;

impl FormTypeInterface for BlogPostFormLiveCollectionType {
    fn class(&self) -> &'static str {
        BLOG_POST_FORM_LIVE_COLLECTION_TYPE
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        _options: &PhpArray,
    ) -> Result<(), FormError> {
        add_blog_post_fields(builder, live_collection_type::CLASS)
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), FormError> {
        data_class(resolver, BLOG_POST)
    }

    fn get_block_prefix(&self) -> String {
        "blog_post_form".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `Tests\Fixtures\Form\CommentFormType`.
struct CommentFormType;

impl FormTypeInterface for CommentFormType {
    fn class(&self) -> &'static str {
        COMMENT_FORM_TYPE
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        _options: &PhpArray,
    ) -> Result<(), FormError> {
        let not_blank = constraint(
            NOT_BLANK,
            &[(
                "message",
                Value::from("The comment content field should not be blank"),
            )],
        );
        builder.add(
            BuilderChild::from("content"),
            Some(textarea_type::CLASS),
            php_array! {
                "constraints" => Value::Array(PhpArray::list([not_blank])),
            },
        )?;
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), FormError> {
        data_class(resolver, COMMENT)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Declares the DTOs (with `BlogPost`'s constraint attributes) and the
/// form types.
pub fn register() {
    for class in [&*BLOG_POST_CLASS, &*COMMENT_CLASS] {
        if class_table::get(&class.name).is_none() {
            class_table::declare_class(class.clone());
        }
    }
    register_class(BLOG_POST, blog_post);
    register_class(COMMENT, comment);
    let text = |s: &str| Argument::Value(Value::from(s));
    attribute::declare(
        BLOG_POST,
        ClassAttributes {
            class: Vec::new(),
            properties: vec![
                (
                    "title".to_owned(),
                    vec![
                        Attribute::new(NOT_BLANK)
                            .named("message", text("The title field should not be blank")),
                    ],
                ),
                (
                    "content".to_owned(),
                    vec![
                        Attribute::new(LENGTH)
                            .named("min", Argument::Value(Value::Int(100)))
                            .named("minMessage", text("The content field is too short")),
                    ],
                ),
                ("comments".to_owned(), Vec::new()),
            ],
            methods: Vec::new(),
        },
    );
    attribute::declare(COMMENT, ClassAttributes::default());
    form_registry::register_type(BLOG_POST_FORM_TYPE, || -> FormTypeRef {
        Arc::new(BlogPostFormType)
    });
    form_registry::register_type(BLOG_POST_FORM_LIVE_COLLECTION_TYPE, || -> FormTypeRef {
        Arc::new(BlogPostFormLiveCollectionType)
    });
    form_registry::register_type(COMMENT_FORM_TYPE, || -> FormTypeRef {
        Arc::new(CommentFormType)
    });
    // the entity of `UserFormType`'s `data_class`
    declare_class(USER);
    form_registry::register_type(USER_FORM_TYPE, || -> FormTypeRef { Arc::new(UserFormType) });
    form_registry::register_type(live_collection_type::CLASS, || -> FormTypeRef {
        Arc::new(LiveCollectionType)
    });
    many_fields_form::register();
}

/// How a component makes its form.
enum Form {
    /// `$this->createForm($type, $this->$property)` with the form type
    /// and the property.
    Create(&'static str, &'static str),
    /// `$this->formFactory->createNamed('form',
    /// FormWithManyDifferentFieldsType::class, $this->initialData)`, with
    /// the `FormFactoryInterface` the constructor got.
    ManyFields(Value),
}

/// The private properties of the trait that the object keeps beside its
/// property store, and the container `setContainer()` gave.
#[derive(Default)]
struct Private {
    form_view: Option<FormViewRef>,
    form: Option<FormRef>,
    container: Value,
}

/// `FormWithCollectionTypeComponent`, `FormWithLiveCollectionTypeComponent`
/// or `FormComponentWithManyDifferentFieldsType`.
pub struct FormComponent {
    info: ClassInfo,
    store: PropertyStore,
    private: Mutex<Private>,
    form: Form,
}

impl fmt::Debug for FormComponent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.info.name)
    }
}

impl FormComponent {
    /// `new FormWith...Component(...$arguments)` of the class `info`, or
    /// `None` for another class.
    pub fn create(info: &ClassInfo, arguments: &[Value]) -> Option<Object> {
        let form_type = match info.name.as_str() {
            FORM_WITH_COLLECTION_TYPE => BLOG_POST_FORM_TYPE,
            FORM_WITH_LIVE_COLLECTION_TYPE => BLOG_POST_FORM_LIVE_COLLECTION_TYPE,
            FORM_WITH_USER_INTERFACE => {
                return Some(new_object(Self {
                    store: PropertyStore::new(info),
                    info: info.clone(),
                    private: Mutex::default(),
                    form: Form::Create(USER_FORM_TYPE, "user"),
                }));
            }
            FORM_WITH_MANY_DIFFERENT_FIELDS_TYPE => {
                let factory = arguments.first().cloned().unwrap_or_default();
                return Some(new_object(Self {
                    store: PropertyStore::new(info),
                    info: info.clone(),
                    private: Mutex::default(),
                    form: Form::ManyFields(factory),
                }));
            }
            _ => return None,
        };
        let component = Self {
            store: PropertyStore::new(info),
            info: info.clone(),
            private: Mutex::default(),
            form: Form::Create(form_type, "post"),
        };
        // $this->post = new BlogPost();
        // start with 1 comment
        // $this->post->comments[] = new Comment();
        let post = blog_post();
        if let Some(store) = post.as_object().and_then(|post| post.property_store()) {
            store.set("comments", Value::Array(PhpArray::list([comment()])));
        }
        component.store.set("post", post);
        Some(new_object(component))
    }

    fn private(&self) -> MutexGuard<'_, Private> {
        self.private.lock().expect("form component lock")
    }

    fn get(&self, name: &str) -> Value {
        self.store.get(name).unwrap_or_default()
    }

    /// The trait's properties.
    fn state(&self) -> FormState {
        let private = self.private();
        let form_name = self.get("formName");
        FormState {
            form_view: private.form_view.clone(),
            form: private.form.clone(),
            form_name: (!form_name.is_null()).then(|| text(&form_name)),
            form_values: array(self.get("formValues")),
            is_validated: self.get("isValidated").is_truthy(),
            validated_fields: array(self.get("validatedFields")),
            should_auto_submit_form: self.get("shouldAutoSubmitForm").is_truthy(),
        }
    }

    /// Keeps the trait's properties.
    fn keep(&self, state: FormState) {
        self.store
            .set("formName", state.form_name.map_or(Value::Null, Value::from));
        self.store
            .set("formValues", Value::Array(state.form_values));
        self.store
            .set("isValidated", Value::Bool(state.is_validated));
        self.store
            .set("validatedFields", Value::Array(state.validated_fields));
        self.store.set(
            "shouldAutoSubmitForm",
            Value::Bool(state.should_auto_submit_form),
        );
        let mut private = self.private();
        private.form_view = state.form_view;
        private.form = state.form;
    }

    /// Runs `f` on the component as a `ComponentWithFormTrait`.
    fn with_trait<R>(&self, f: impl FnOnce(&mut Trait<'_>) -> R) -> R {
        let mut component = Trait {
            component: self,
            state: self.state(),
            live_collection_removed_keys: array(self.get("liveCollectionRemovedKeys")),
        };
        let result = f(&mut component);
        self.store.set(
            "liveCollectionRemovedKeys",
            Value::Array(mem::take(&mut component.live_collection_removed_keys)),
        );
        self.keep(component.state);
        result
    }

    /// `instantiateForm()`.
    fn create_form(&self) -> Result<FormRef, FormTraitError> {
        let no_factory =
            || FormTraitError::Thrown(Thrown::new("Error", "No form.factory service", 0));
        match &self.form {
            Form::Create(form_type, property) => {
                let container = self.private().container.clone();
                let factory = container
                    .as_object()
                    .and_then(|locator| locator.call_method("get", &[Value::from("form.factory")]))
                    .transpose()
                    .map_err(FormTraitError::Thrown)?
                    .and_then(|factory| form_factory_of(&factory))
                    .ok_or_else(no_factory)?;
                Ok(factory.create(form_type, self.get(property), PhpArray::new())?)
            }
            Form::ManyFields(factory) => {
                let factory = form_factory_of(factory).ok_or_else(no_factory)?;
                Ok(factory.create_named(
                    "form",
                    FormWithManyDifferentFieldsType::CLASS,
                    self.get("initialData"),
                    PhpArray::new(),
                )?)
            }
        }
    }
}

/// The component as the trait sees it.
struct Trait<'a> {
    component: &'a FormComponent,
    state: FormState,
    live_collection_removed_keys: PhpArray,
}

impl ComponentWithFormTrait for Trait<'_> {
    fn form_state(&self) -> &FormState {
        &self.state
    }

    fn form_state_mut(&mut self) -> &mut FormState {
        &mut self.state
    }

    fn instantiate_form(&mut self) -> Result<FormRef, FormTraitError> {
        self.component.create_form()
    }
}

impl LiveCollectionTrait for Trait<'_> {
    fn form_name(&self) -> &str {
        self.state.form_name.as_deref().unwrap_or_default()
    }

    fn form_values_mut(&mut self) -> &mut PhpArray {
        &mut self.state.form_values
    }

    fn live_collection_removed_keys_mut(&mut self) -> &mut PhpArray {
        &mut self.live_collection_removed_keys
    }
}

fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

fn array(value: Value) -> PhpArray {
    match value {
        Value::Array(array) => array,
        _ => PhpArray::new(),
    }
}

/// What the trait throws, as PHP sees it.
fn thrown(error: FormTraitError) -> Thrown {
    error.into()
}

fn collection_thrown(error: CollectionError) -> Thrown {
    match error {
        CollectionError::PropertyAccess(error) => {
            Thrown::new(error.class_name(), error.to_string(), 0)
        }
        CollectionError::Thrown(thrown) => thrown,
    }
}

/// The property accessor of an argument.
fn property_accessor(
    value: Option<&Value>,
) -> Result<Arc<symfony_property_access::PropertyAccessor>, Thrown> {
    value
        .and_then(PropertyAccessorObject::of)
        .ok_or_else(|| Thrown::new("TypeError", "A PropertyAccessorInterface is expected", 0))
}

impl PhpObject for FormComponent {
    fn class(&self) -> &str {
        &self.info.name
    }

    fn properties(&self) -> PhpArray {
        self.store.to_array()
    }

    fn methods(&self) -> Vec<String> {
        self.info.methods.iter().map(|m| m.name.clone()).collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let argument = |at: usize| arguments.get(at).cloned().unwrap_or_default();
        let method = name.to_ascii_lowercase();
        Some(match method.as_str() {
            "setcontainer" => {
                let mut private = self.private();
                Ok(mem::replace(&mut private.container, argument(0)))
            }
            "initializeform" => self
                .with_trait(|component| component.initialize_form(array(argument(0))))
                .map(Value::Array)
                .map_err(thrown),
            "submitformonrender" => self
                .with_trait(|component| component.submit_form_on_render())
                .map(|()| Value::Null)
                .map_err(thrown),
            "getformview" => self
                .with_trait(|component| component.get_form_view())
                .map(|view| view_object(&view))
                .map_err(thrown),
            "getformname" => self
                .with_trait(|component| component.get_form_name())
                .map(Value::from)
                .map_err(thrown),
            // $this->submitForm(); $this->resetForm();
            "submitandresetform" => self
                .with_trait(|component| {
                    component.submit_form(true)?;
                    component.reset_form(false)
                })
                .map(|()| Value::Null)
                .map_err(thrown),
            "resetformwithoutsubmitting" => self
                .with_trait(|component| component.reset_form(false))
                .map(|()| Value::Null)
                .map_err(thrown),
            "save" => self
                .with_trait(|component| component.submit_form(true))
                .map(|()| Value::Null)
                .map_err(thrown),
            // $this->formValues['comments'][] = [];
            "addcomment" => {
                let mut values = array(self.get("formValues"));
                let mut comments = array(
                    values
                        .get(&Key::from("comments"))
                        .cloned()
                        .unwrap_or_default(),
                );
                if comments.push(Value::Array(PhpArray::new())).is_err() {
                    return Some(Err(Thrown::new(
                        "Error",
                        "Cannot add element to the array as the next element is already occupied",
                        0,
                    )));
                }
                values.insert("comments", Value::Array(comments));
                self.store.set("formValues", Value::Array(values));
                Ok(Value::Null)
            }
            // unset($this->formValues['comments'][$index]);
            "removecomment" => {
                let mut values = array(self.get("formValues"));
                if let Some(Value::Array(mut comments)) =
                    values.get(&Key::from("comments")).cloned()
                {
                    comments.remove(&Key::Int(to_int(&argument(0))));
                    values.insert("comments", Value::Array(comments));
                }
                self.store.set("formValues", Value::Array(values));
                Ok(Value::Null)
            }
            "addcollectionitem" => property_accessor(arguments.first()).and_then(|accessor| {
                self.with_trait(|component| {
                    component.add_collection_item(&*accessor, &text(&argument(1)))
                })
                .map(|()| Value::Null)
                .map_err(collection_thrown)
            }),
            "removecollectionitem" => property_accessor(arguments.first()).and_then(|accessor| {
                self.with_trait(|component| {
                    component.remove_collection_item(
                        &*accessor,
                        &text(&argument(1)),
                        to_int(&argument(2)),
                    )
                })
                .map(|()| Value::Null)
                .map_err(collection_thrown)
            }),
            _ => {
                return self
                    .methods()
                    .iter()
                    .any(|m| m.eq_ignore_ascii_case(name))
                    .then_some(Ok(Value::Null));
            }
        })
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&self.info)
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.store)
    }
}
