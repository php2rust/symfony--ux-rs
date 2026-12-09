//! Port of `Symfony\UX\TwigComponent\DataCollector\TwigComponentDataCollector`:
//! the profiler panel's data, built from the events that
//! `TwigComponentLoggerListener` logged.
//!
//! `spl_object_id($mountedComponent)` is the order in which each mounted
//! component is first seen (1, 2, ...): Rust objects have no PHP ids.
//! The memory of a render is the logger's (0; see the listener).
//! `resolveTemplatePath()` gives null for any error of the loader, and
//! for an environment without one.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-twig-component src/DataCollector/TwigComponentDataCollector.php

#![expect(
    clippy::disallowed_types,
    reason = "the logger listener is a shared service (Arc); Twig's environment is shared with Rc"
)]

use std::cmp::Reverse;
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use php_value::ops::{to_float, to_int};
use php_value::{Key, PhpArray, PhpString, Value, php_array};
use symfony_framework_bundle::data_collector::AbstractDataCollector;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::{DataCollectorInterface, LateDataCollectorInterface};
use symfony_http_kernel::exception::Throwable;
use symfony_var_dumper::Data;
use symfony_var_dumper::caster::class_stub;
use twig::Environment;

use crate::event::post_render_event::PostRenderEvent;
use crate::event::pre_render_event::PreRenderEvent;
use crate::event_listener::twig_component_logger_listener::{
    LoggedEvent, TwigComponentLoggerListener,
};
use crate::mounted_component::MountedComponent;

/// `TwigComponentDataCollector::class`.
pub const CLASS: &str = "Symfony\\UX\\TwigComponent\\DataCollector\\TwigComponentDataCollector";

/// `TwigComponentDataCollector` (`AbstractDataCollector`,
/// `LateDataCollectorInterface`).
pub struct TwigComponentDataCollector {
    base: AbstractDataCollector,
    logger: Arc<TwigComponentLoggerListener>,
    twig: Rc<Environment>,
    collect_components: bool,
}

impl fmt::Debug for TwigComponentDataCollector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TwigComponentDataCollector")
            .field("base", &self.base)
            .field("collect_components", &self.collect_components)
            .finish_non_exhaustive()
    }
}

impl TwigComponentDataCollector {
    /// `new TwigComponentDataCollector($logger, $twig,
    /// $collectComponents)`.
    pub fn new(
        logger: Arc<TwigComponentLoggerListener>,
        twig: Rc<Environment>,
        collect_components: bool,
    ) -> Self {
        Self {
            base: AbstractDataCollector::new(CLASS),
            logger,
            twig,
            collect_components,
        }
    }

    /// `getData()`: an array, or a `Data` object after `lateCollect()`.
    pub fn get_data(&self) -> Value {
        self.base.data.clone()
    }

    /// `$this->data[$key] ?? null`.
    fn item(&self, key: &str) -> Value {
        let key = Key::from(key);
        match &self.base.data {
            Value::Array(array) => array.get(&key).cloned().unwrap_or(Value::Null),
            value => Data::from_value(value).map_or(Value::Null, |data| data.get(&key)),
        }
    }

    /// `$this->data[$key] ?? $default`.
    fn item_or(&self, key: &str, default: Value) -> Value {
        match self.item(key) {
            Value::Null => default,
            value => value,
        }
    }

    /// `getComponents()`.
    pub fn get_components(&self) -> Value {
        self.item_or("components", Value::Array(PhpArray::new()))
    }

    /// `getComponentCount()`.
    pub fn get_component_count(&self) -> i64 {
        to_int(&self.item_or("component_count", Value::Int(0)))
    }

    /// `getPeakMemoryUsage()`.
    pub fn get_peak_memory_usage(&self) -> i64 {
        to_int(&self.item_or("peak_memory_usage", Value::Int(0)))
    }

    /// `getRenders()`.
    pub fn get_renders(&self) -> Value {
        self.item_or("renders", Value::Array(PhpArray::new()))
    }

    /// `getRenderCount()`.
    pub fn get_render_count(&self) -> i64 {
        to_int(&self.item_or("render_count", Value::Int(0)))
    }

    /// `getRenderTime()`.
    pub fn get_render_time(&self) -> f64 {
        to_float(&self.item_or("render_time", Value::Int(0)))
    }

    /// `collectDataFromLogger()`.
    fn collect_data_from_logger(&mut self) {
        let mut collected = Collected::default();
        for (event, (time, memory)) in self.logger.events() {
            match event {
                LoggedEvent::PreRender(event) => collected.pre_render(self, &event, time),
                LoggedEvent::PostRender(event) => collected.post_render(&event, time, memory),
            }
        }

        let mut data = match &self.base.data {
            Value::Array(array) => array.clone(),
            _ => PhpArray::new(),
        };
        collected.finish(&mut data);
        self.base.data = Value::Array(data);
    }

    /// `resolveTemplatePath($logicalName)`.
    fn resolve_template_path(&self, logical_name: &[u8]) -> Value {
        self.twig
            .loader()
            .and_then(|loader| loader.source_context(logical_name).ok())
            .map_or(Value::Null, |source| {
                Value::from(php_value::PhpString::from(source.path().to_vec()))
            })
    }
}

/// `collectDataFromLogger()`'s local variables.
#[derive(Default)]
struct Collected {
    components: PhpArray,
    renders: PhpArray,
    ongoing_renders: Vec<i64>,
    /// `spl_object_id()`: the mounted components in the order seen.
    ids: Vec<(*const MountedComponent, i64)>,
    class_stubs: PhpArray,
    template_paths: PhpArray,
}

/// A count as a PHP int.
fn int(count: usize) -> Value {
    Value::Int(i64::try_from(count).unwrap_or(i64::MAX))
}

impl Collected {
    fn render_id(&mut self, mounted: *const MountedComponent) -> i64 {
        if let Some((_, id)) = self.ids.iter().find(|(p, _)| *p == mounted) {
            return *id;
        }
        let id = i64::try_from(self.ids.len()).unwrap_or(i64::MAX - 1) + 1;
        self.ids.push((mounted, id));
        id
    }

    /// The `$components[$componentName] ??= [...]` entry.
    fn component(
        &mut self,
        collector: &TwigComponentDataCollector,
        event: &PreRenderEvent,
        component_name: &PhpString,
        component_class: &str,
    ) {
        let name_key = Key::from_bytes(component_name.as_bytes());
        if self.components.get(&name_key).is_some() {
            return;
        }
        let metadata = event.metadata();
        let class_key = Key::from(component_class);
        let class_stub = self
            .class_stubs
            .get(&class_key)
            .cloned()
            .unwrap_or_else(|| class_stub::new(component_class).to_value());
        self.class_stubs.insert(class_key, class_stub.clone());
        let template = metadata.template().unwrap_or_default();
        let template_key = Key::from_bytes(template.as_bytes());
        let template_path = self
            .template_paths
            .get(&template_key)
            .cloned()
            .unwrap_or_else(|| collector.resolve_template_path(template.as_bytes()));
        self.template_paths
            .insert(template_key, template_path.clone());
        self.components.insert(
            name_key,
            Value::Array(php_array![
                "name" => Value::from(component_name.clone()),
                "class" => component_class,
                "class_stub" => class_stub,
                "template" => Value::from(template),
                "template_path" => template_path,
                "render_count" => 0,
                "render_time" => 0,
            ]),
        );
    }

    fn pre_render(
        &mut self,
        collector: &TwigComponentDataCollector,
        event: &PreRenderEvent,
        time: f64,
    ) {
        let mounted = event.mounted_component();
        let component_name = event.metadata().name().unwrap_or_default();
        let component_class = mounted.component().class().to_owned();
        self.component(collector, event, &component_name, &component_class);

        let id = self.render_id(Arc::as_ptr(mounted));
        let mut render = php_array![
            "name" => Value::from(component_name),
            "class" => component_class.as_str(),
            "is_embed" => event.is_embedded(),
            "input_props" => Value::Array(mounted.input_props().cloned().unwrap_or_default()),
            "attributes" => Value::Array(mounted.attributes().all()),
            "template_index" => event.template_index().map_or(Value::Null, Value::Int),
            "depth" => int(self.ongoing_renders.len()),
            "children" => PhpArray::new(),
            "render_start" => time,
        ];
        if collector.collect_components {
            render.insert("component", Value::Object(mounted.component().clone()));
        }
        self.renders.insert(Key::Int(id), Value::Array(render));

        if let Some(&parent_id) = self.ongoing_renders.last()
            && let Some(Value::Array(parent)) = self.renders.get_mut(&Key::Int(parent_id))
            && let Some(Value::Array(children)) = parent.get_mut(&Key::from("children"))
        {
            let _ = children.push(Value::Int(id));
        }

        self.ongoing_renders.push(id);
    }

    fn post_render(&mut self, event: &PostRenderEvent, time: f64, memory: i64) {
        let mounted = event.mounted_component();
        let component_name = Key::from_bytes(mounted.name());
        let id = self.render_id(Arc::as_ptr(mounted));

        let mut render_time = 0.0;
        if let Some(Value::Array(render)) = self.renders.get_mut(&Key::Int(id)) {
            let start = render.get(&Key::from("render_start")).map_or(0.0, to_float);
            render_time = (time - start) * 1000.0;
            // $renders[$renderId] += [...]
            for (key, value) in [
                ("render_end", Value::Float(time)),
                ("render_time", Value::Float(render_time)),
                ("render_memory", Value::Int(memory)),
            ] {
                if render.get(&Key::from(key)).is_none() {
                    render.insert(key, value);
                }
            }
        }

        if let Some(Value::Array(component)) = self.components.get_mut(&component_name) {
            let count = component.get(&Key::from("render_count")).map_or(0, to_int);
            component.insert("render_count", Value::Int(count + 1));
            let total = component
                .get(&Key::from("render_time"))
                .map_or(0.0, to_float);
            component.insert("render_time", Value::Float(total + render_time));
        }

        self.ongoing_renders.retain(|&r| r != id);
    }

    /// The entries of `$this->data`.
    fn finish(self, data: &mut PhpArray) {
        // Sort by render count DESC
        let mut sorted: Vec<(Key, Value)> = self
            .components
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        sorted.sort_by_key(|(_, component)| Reverse(render_count(component)));
        let components: PhpArray = sorted.into_iter().collect();

        let field = |render: &Value, key: &str| match render {
            Value::Array(r) => r.get(&Key::from(key)).cloned(),
            _ => None,
        };
        let render_time: f64 = self
            .renders
            .iter()
            .filter(|(_, r)| field(r, "depth").is_some_and(|d| to_int(&d) == 0))
            .filter_map(|(_, r)| field(r, "render_time"))
            .map(|t| to_float(&t))
            .sum();
        let peak_memory_usage = self
            .renders
            .iter()
            .filter_map(|(_, r)| field(r, "render_memory"))
            .map(|m| to_int(&m))
            .fold(0, i64::max);

        data.insert("components", Value::Array(components.clone()));
        data.insert("component_count", int(components.len()));
        data.insert("render_count", int(self.renders.len()));
        data.insert("renders", Value::Array(self.renders));
        data.insert("render_time", Value::Float(render_time));
        data.insert("peak_memory_usage", Value::Int(peak_memory_usage));
    }
}

/// `$component['render_count']`.
fn render_count(component: &Value) -> i64 {
    match component {
        Value::Array(c) => c.get(&Key::from("render_count")).map_or(0, to_int),
        _ => 0,
    }
}

impl DataCollectorInterface for TwigComponentDataCollector {
    /// `collect()`: nothing; the data comes in `lateCollect()`.
    fn collect(&mut self, _: &Request, _: &Response, _: Option<&Throwable>) {}

    fn get_name(&self) -> String {
        "twig_component".to_owned()
    }

    /// `reset()`: the logger's events and the data.
    fn reset(&mut self) {
        self.logger.reset();
        self.base.reset();
    }
}

impl LateDataCollectorInterface for TwigComponentDataCollector {
    /// `lateCollect()`: the logged events, cloned as a `Data`.
    fn late_collect(&mut self) {
        self.collect_data_from_logger();
        let data = self.base.data.clone();
        self.base.data = self.base.clone_var(&data).to_value();
    }
}
