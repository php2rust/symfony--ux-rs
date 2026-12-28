//! tests/Unit/ComputedPropertiesProxyTest.php: names and assertions are
//! PHPUnit's. The anonymous classes are [`Anonymous`] objects.
//!
//! Upstream: symfony/ux-twig-component tests/Unit/ComputedPropertiesProxyTest.php

use std::sync::Mutex;

use php_value::reflection::{ClassInfo, MethodInfo, ParameterInfo};
use php_value::value::new_object;
use php_value::{Key, Object, PhpArray, PhpObject, Thrown, Value, php_array};
use rstest::rstest;
use symfony_ux_twig_component::computed_properties_proxy::ComputedPropertiesProxy;

/// An anonymous class of the test: a method that counts its calls
/// (`return ++$this->count;`), public properties, an `ArrayAccess`
/// array, and its reflection model when a test needs one.
#[derive(Debug, Default)]
struct Anonymous {
    counter: Option<&'static str>,
    count: Mutex<i64>,
    public: PhpArray,
    array_access: Option<PhpArray>,
    info: Option<ClassInfo>,
}

impl PhpObject for Anonymous {
    fn class(&self) -> &'static str {
        "class@anonymous"
    }

    fn properties(&self) -> PhpArray {
        self.public.clone()
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        self.info.as_ref()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == "ArrayAccess" && self.array_access.is_some()
    }

    fn methods(&self) -> Vec<String> {
        self.counter.map(str::to_owned).into_iter().collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if self.counter.is_some_and(|m| m.eq_ignore_ascii_case(name)) {
            let mut count = self.count.lock().unwrap();
            *count += 1;
            return Some(Ok(Value::Int(*count)));
        }
        if name == "getValue" {
            return Some(Ok(arguments.first().cloned().unwrap_or(Value::Null)));
        }
        None
    }

    fn offset_exists(&self, offset: &Value) -> Option<Result<bool, Thrown>> {
        let array = self.array_access.as_ref()?;
        Some(Ok(Key::from_value(offset).is_some_and(|k| {
            array.get(&k).is_some_and(|v| !v.is_null())
        })))
    }

    fn offset_get(&self, offset: &Value) -> Option<Result<Value, Thrown>> {
        let array = self.array_access.as_ref()?;
        Some(Ok(Key::from_value(offset)
            .and_then(|k| array.get(&k).cloned())
            .unwrap_or(Value::Null)))
    }
}

fn proxy(component: Anonymous) -> ComputedPropertiesProxy {
    ComputedPropertiesProxy::new(new_object(component))
}

fn counter(method: &'static str) -> ComputedPropertiesProxy {
    proxy(Anonymous {
        counter: Some(method),
        ..Anonymous::default()
    })
}

fn call(proxy: &ComputedPropertiesProxy, name: &str) -> Value {
    proxy.call(name, &[]).unwrap()
}

#[rstest]
fn testProxyCachesGetMethodReturns() {
    let proxy = counter("getCount");

    assert_eq!(call(&proxy, "getCount"), Value::Int(1));
    assert_eq!(call(&proxy, "getCount"), Value::Int(1));
    assert_eq!(call(&proxy, "count"), Value::Int(1));
}

#[rstest]
fn testProxyCachesIsMethodReturns() {
    let proxy = counter("isCount");

    assert_eq!(call(&proxy, "isCount"), Value::Int(1));
    assert_eq!(call(&proxy, "isCount"), Value::Int(1));
    assert_eq!(call(&proxy, "count"), Value::Int(1));
}

#[rstest]
fn testProxyCachesHasMethodReturns() {
    let proxy = counter("hasCount");

    assert_eq!(call(&proxy, "hasCount"), Value::Int(1));
    assert_eq!(call(&proxy, "hasCount"), Value::Int(1));
    assert_eq!(call(&proxy, "count"), Value::Int(1));
}

#[rstest]
fn testCanProxyPublicProperties() {
    let mut public = PhpArray::new();
    public.insert("foo", Value::from("bar"));
    let proxy = proxy(Anonymous {
        public,
        ..Anonymous::default()
    });

    assert_eq!(call(&proxy, "foo"), Value::from("bar"));
}

#[rstest]
fn testCanProxyArrayAccess() {
    let mut array = PhpArray::new();
    array.insert("foo", Value::from("bar"));
    let proxy = proxy(Anonymous {
        array_access: Some(array),
        ..Anonymous::default()
    });

    assert_eq!(call(&proxy, "foo"), Value::from("bar"));
}

#[rstest]
fn testCannotProxyMethodsThatDoNotExist() {
    let proxy = proxy(Anonymous::default());

    let error = proxy.call("getSomething", &[]).unwrap_err();

    assert_eq!(error.class, "InvalidArgumentException");
}

#[rstest]
fn testCannotPassArgumentsToProxiedMethods() {
    let proxy = proxy(Anonymous::default());

    let error = proxy
        .call("getSomething", &[Value::from("foo")])
        .unwrap_err();

    assert_eq!(error.class, "InvalidArgumentException");
}

#[rstest]
fn testCannotProxyMethodsWithRequiredArguments() {
    let mut info = ClassInfo::new("class@anonymous");
    let mut method = MethodInfo::new("getValue");
    method.parameters.push(ParameterInfo::new("value"));
    info.methods.push(method);
    let proxy = proxy(Anonymous {
        info: Some(info),
        ..Anonymous::default()
    });

    let error = proxy.call("getValue", &[]).unwrap_err();

    assert_eq!(error.class, "LogicException");
}

/// A class with one method that gives one value and counts its calls.
#[derive(Debug)]
struct OneMethod {
    method: &'static str,
    value: Value,
    calls: Mutex<i64>,
}

impl PhpObject for OneMethod {
    fn class(&self) -> &'static str {
        "class@anonymous"
    }

    fn properties(&self) -> PhpArray {
        php_array!["calls" => *self.calls.lock().unwrap()]
    }

    fn methods(&self) -> Vec<String> {
        vec![self.method.to_owned()]
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case(self.method).then(|| {
            *self.calls.lock().unwrap() += 1;
            Ok(self.value.clone())
        })
    }
}

fn one_method(method: &'static str, value: Value) -> Object {
    new_object(OneMethod {
        method,
        value,
        calls: Mutex::new(0),
    })
}

#[rstest]
fn testProxyCachesNullReturns() {
    let component = one_method("getValue", Value::Null);
    let proxy = ComputedPropertiesProxy::new(component.clone());

    assert_eq!(Value::Null, call(&proxy, "getValue"));
    assert_eq!(Value::Null, call(&proxy, "getValue"));
    assert_eq!(Value::Null, call(&proxy, "value"));
    assert_eq!(Some(Value::Int(1)), component.property(b"calls"));
}

#[rstest]
fn testResolvesMethodsForEachComponentClass() {
    let getter = ComputedPropertiesProxy::new(one_method("getLabel", Value::from("getter")));
    let isser = ComputedPropertiesProxy::new(one_method("isLabel", Value::from("isser")));

    assert_eq!(Value::from("getter"), call(&getter, "label"));
    assert_eq!(Value::from("isser"), call(&isser, "label"));
}

#[rstest]
fn testCachesReturnsForEachProxy() {
    let first = ComputedPropertiesProxy::new(one_method("getLabel", Value::from("first")));
    let second = ComputedPropertiesProxy::new(one_method("getLabel", Value::from("second")));

    assert_eq!(Value::from("first"), call(&first, "label"));
    assert_eq!(Value::from("second"), call(&second, "label"));
}

#[rstest]
fn testThrowsForMethodsWithRequiredArgumentsOnEveryCall() {
    let proxy = proxy(Anonymous {
        info: Some(ClassInfo::new("class@anonymous").method(
            MethodInfo::new("getValue").parameter(ParameterInfo::new("value").typed("int")),
        )),
        ..Anonymous::default()
    });

    for _ in 0..2 {
        let e = proxy.call("getValue", &[]).unwrap_err();
        assert_eq!("LogicException", e.class);
        assert_eq!(
            "Cannot use computed methods for methods with required parameters.",
            e.message.to_string_lossy()
        );
    }
}
