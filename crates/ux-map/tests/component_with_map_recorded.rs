//! `ComponentWithMapTrait` on the port of the Live Component hydrator,
//! compared with `tests/data/live.json` (recorded with
//! `scripts/record.sh map-live`; upstream has no test of the trait).
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "the hydrator shares the metadata factory (Rc), as upstream's services do"
)]

use std::rc::Rc;
use std::sync::LazyLock;

use php_value::json::{decode_assoc, encode};
use php_value::reflection::{ClassInfo, MethodInfo, PropertyInfo, PropertyStore};
use php_value::value::new_object;
use php_value::{Key, Object, PhpArray, PhpObject, Thrown, Value, php_array};
use rstest::rstest;
use symfony_property_access::PropertyAccess;
use symfony_property_info::extractor::ReflectionExtractor;
use symfony_type_info::class_table;
use symfony_type_info::type_resolver::TypeResolver;
use symfony_ux_live_component::attribute::LiveComponentClass;
use symfony_ux_live_component::attribute::live_prop::{LiveProp, LivePropArgs};
use symfony_ux_live_component::live_component_hydrator::LiveComponentHydrator;
use symfony_ux_live_component::metadata::live_component_metadata::LiveComponentMetadata;
use symfony_ux_live_component::metadata::live_component_metadata_factory::{
    ComponentMetadataProvider, LiveComponentMetadataFactory, register_live_component_class,
};
use symfony_ux_map::info_window::InfoWindow;
use symfony_ux_map::live::component_with_map_trait::{
    ComponentWithMapTrait, METHODS, PROPERTY_TYPE,
};
use symfony_ux_map::marker::Marker;
use symfony_ux_map::php::MapObject;
use symfony_ux_map::polygon::{Points, Polygon};
use symfony_ux_map::{Map, Point};
use symfony_ux_twig_component::component_attributes::ComponentAttributes;
use symfony_ux_twig_component::component_metadata::ComponentMetadata;
use twig::runtime::escaper::EscaperRuntime;

const CLASS: &str = "MapComponent";

/// The recorder's `final class MapComponent { use ComponentWithMapTrait; }`.
static INFO: LazyLock<ClassInfo> = LazyLock::new(|| {
    let mut map = PropertyInfo::new("map")
        .typed(PROPERTY_TYPE)
        .default_value(Value::Null);
    CLASS.clone_into(&mut map.class);
    let mut info = ClassInfo::new(CLASS).property(map);
    info.methods.extend(METHODS.map(MethodInfo::new));
    info
});

#[derive(Debug)]
struct MapComponent(PropertyStore);

impl MapComponent {
    fn new() -> Self {
        Self(PropertyStore::new(&INFO))
    }

    fn object() -> Object {
        new_object(Self::new())
    }
}

impl PhpObject for MapComponent {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        self.0.to_array()
    }

    fn methods(&self) -> Vec<String> {
        METHODS.map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.call_map_method(name, arguments)
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&INFO)
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.0)
    }
}

impl ComponentWithMapTrait for MapComponent {
    fn map_property(&self) -> Value {
        self.0.get("map").unwrap_or_default()
    }

    fn set_map_property(&self, map: Value) -> Result<(), Thrown> {
        self.0.set("map", map);
        Ok(())
    }

    fn instantiate_map(&self) -> Result<Map, Thrown> {
        let paris = Point::new(48.8566, 2.3522)?;
        let lyon = Point::new(45.75, 4.85)?;
        let marseille = Point::new(43.2965, 5.3698)?;
        let mut map = Map::default();
        map.center(paris)
            .zoom(6.5)?
            .add_marker(Marker {
                title: Some("Lyon".into()),
                info_window: Some(InfoWindow {
                    header_content: None,
                    content: Some("<p>é</p>".into()),
                    ..InfoWindow::default()
                }),
                id: Some("lyon".into()),
                ..Marker::new(lyon)
            })
            .add_polygon(Polygon {
                id: Some("area".into()),
                ..Polygon::new(Points::Path(vec![paris, lyon, marseille]))
            })
            .extra(php_array!["foo" => "bar"]);
        Ok(map)
    }
}

/// The component factory, which these tests do not ask.
struct NoComponents;

impl ComponentMetadataProvider for NoComponents {
    fn metadata_for(&self, _name: &[u8]) -> Result<ComponentMetadata, twig::Error> {
        unreachable!("the tests build their metadata")
    }
}

struct Live {
    hydrator: LiveComponentHydrator,
    metadata: LiveComponentMetadata,
}

impl Live {
    fn new() -> Self {
        class_table::declare_class(INFO.clone());
        let live_prop = LiveProp::new(LivePropArgs {
            hydrate_with: Some("hydrateMap".to_owned()),
            dehydrate_with: Some("dehydrateMap".to_owned()),
            ..LivePropArgs::default()
        })
        .unwrap();
        register_live_component_class(
            LiveComponentClass::new(INFO.clone()).live_prop("map", live_prop),
        );
        let factory = Rc::new(LiveComponentMetadataFactory::new(
            Box::new(NoComponents),
            Box::new(ReflectionExtractor::default()),
            TypeResolver::create(None),
            None,
            PhpArray::new(),
        ));
        let metadata = LiveComponentMetadata::new(
            ComponentMetadata::new(php_array!["key" => "map"]),
            factory.create_prop_metadatas(&INFO).unwrap(),
        );
        let hydrator = LiveComponentHydrator::new(
            Vec::new(),
            Box::new(PropertyAccess::create_property_accessor()),
            factory,
            None,
            b"S3CRET",
            EscaperRuntime::new(b"UTF-8"),
        )
        .unwrap();
        Self { hydrator, metadata }
    }

    fn dehydrate(&self, component: &Object) -> PhpArray {
        let attributes = ComponentAttributes::new(PhpArray::new(), EscaperRuntime::new(b"UTF-8"));
        self.hydrator
            .dehydrate(component, &attributes, &self.metadata)
            .unwrap()
            .get_props()
            .clone()
    }
}

fn recorded(name: &str) -> Value {
    let json = include_bytes!("data/live.json");
    let Value::Array(recording) = decode_assoc(json, 512, false).unwrap() else {
        panic!("live.json is an object");
    };
    recording.get(&Key::from(name)).unwrap().clone()
}

fn json(value: &Value) -> String {
    let encoded = encode(value, 0, 512).unwrap();
    encoded.json.unwrap()
}

/// The same JSON: values, types and the order of the keys.
fn assert_recorded(name: &str, actual: impl Into<Value>) {
    assert_eq!(json(&actual.into()), json(&recorded(name)), "{name}");
}

fn call(object: &Object, method: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    object.call_method(method, arguments).unwrap()
}

#[test]
fn the_map_goes_to_the_browser_and_back_as_in_php() {
    let live = Live::new();
    assert_recorded("without_map", live.dehydrate(&MapComponent::object()));

    let component = MapComponent::object();
    let map = call(&component, "getMap", &[]).unwrap();
    assert_recorded("instantiated", live.dehydrate(&component));

    // A change of the object that getMap() gives stays on the component.
    MapObject::of(&map)
        .unwrap()
        .lock()
        .zoom(3.0)
        .unwrap()
        .add_marker(Marker::new(Point::new(1.0, 2.0).unwrap()));
    let props = live.dehydrate(&component);
    assert_recorded("changed", props.clone());

    let hydrated = MapComponent::object();
    let none = PhpArray::new();
    live.hydrator
        .hydrate(&hydrated, props, &none, &live.metadata, PhpArray::new())
        .unwrap();
    let map = call(&hydrated, "getMap", &[]).unwrap();
    let map = MapObject::of(&map).unwrap().lock().to_array().unwrap();
    assert_recorded("hydrated", map);
    assert_recorded("hydrated_again", live.dehydrate(&hydrated));
}

#[test]
fn mounting_takes_the_map_from_the_data() {
    let given = {
        let mut map = Map::default();
        map.fit_bounds_to_markers(true);
        MapObject::value(map)
    };
    let component = MapComponent::object();
    let data = php_array!["map" => given.clone(), "other" => 1];
    let rest = call(&component, "initializeMap", &[data.into()]).unwrap();
    assert_recorded("mount_rest", rest);
    let map = call(&component, "getMap", &[]).unwrap();
    assert!(map.identical(&given));

    let component = MapComponent::new();
    let rest = component.initialize_map(php_array!["map" => Value::Null]);
    assert_recorded("mount_null_rest", rest.unwrap());
    assert!(component.map_property().is_null());
    let rest = component.initialize_map(php_array!["other" => 1]);
    assert_recorded("mount_without", rest.unwrap());
}

#[rstest]
#[case("mount_string", "initializeMap", Some(php_array!["map" => "text"].into()))]
#[case("mount_object", "initializeMap", Some(php_array!["map" => Value::Object(MapComponent::object())].into()))]
#[case("initialize_type", "initializeMap", Some("text".into()))]
#[case("initialize_count", "initializeMap", None)]
#[case("hydrate_type", "hydrateMap", Some(1.into()))]
#[case("dehydrate_type", "dehydrateMap", Some(Value::Null))]
#[case(
    "dehydrate_empty",
    "dehydrateMap",
    Some(MapObject::value(Map::default()))
)]
fn wrong_values_throw_as_in_php(
    #[case] name: &str,
    #[case] method: &str,
    #[case] argument: Option<Value>,
) {
    let Value::Array(errors) = recorded("errors") else {
        panic!("the errors are an object");
    };
    let expected = json(errors.get(&Key::from(name)).unwrap());
    let error = call(&MapComponent::object(), method, argument.as_slice()).unwrap_err();
    let actual = php_array![0 => error.class, 1 => error.message];
    assert_eq!(json(&actual.into()), expected);
}
