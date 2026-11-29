//! Browser interop for the panel. DOM handles and server snapshots retain their original
//! browser identity while Rust owns subscriptions, form state and control flow.
use js_sys::{Array, Function, Object, Promise, Reflect};
use std::future::Future;
use std::task::{Context, Poll, Waker};
use wasm_bindgen::{JsCast, JsValue, UnwrapThrowExt, closure::Closure};
use wasm_bindgen_futures::{JsFuture, future_to_promise};

pub(super) type Value = JsValue;
pub(super) const NONE: Value = Value::UNDEFINED;
pub(super) const NULL: Value = Value::NULL;

pub(super) fn v<T: Into<Value>>(value: T) -> Value {
    value.into()
}
pub(super) fn builtin(name: &str) -> Value {
    Reflect::get(&js_sys::global(), &v(name)).unwrap_throw()
}
fn args(items: &[Value]) -> Array {
    items.iter().collect()
}
pub(super) fn list(items: &[Value]) -> Value {
    args(items).into()
}
pub(super) fn object() -> Value {
    Object::new().into()
}
pub(super) fn record<const N: usize>(entries: [(&str, Value); N]) -> Value {
    let result = object();
    for (name, value) in entries {
        result.put(name, value);
    }
    result
}
pub(super) fn items(value: &Value) -> Vec<Value> {
    Array::from(value).to_vec()
}
pub(super) fn text(value: Value) -> String {
    value.as_string().unwrap_or_else(|| {
        builtin("String")
            .call(&[value])
            .as_string()
            .unwrap_or_default()
    })
}
pub(super) fn construct(name: &str, values: &[Value]) -> Value {
    Reflect::construct(builtin(name).unchecked_ref::<Function>(), &args(values)).unwrap_throw()
}

pub(super) trait Web {
    fn prop(&self, key: impl Into<Value>) -> Value;
    fn put(&self, key: impl Into<Value>, value: Value);
    fn invoke(&self, method: &str, values: &[Value]) -> Value;
    fn call(&self, values: &[Value]) -> Value;
    fn alert_on_error(&self) -> Value {
        self.invoke("catch", &[builtin("alert")])
    }
    fn or_value(self, fallback: impl FnOnce() -> Value) -> Value;
    fn and_value(self, next: impl FnOnce() -> Value) -> Value;
    fn coalesce(self, fallback: impl FnOnce() -> Value) -> Value;
    fn default_arg(self, fallback: impl FnOnce() -> Value) -> Value;
    fn extend_props(self, source: Value) -> Value;
    fn with(self, key: impl Into<Value>, value: Value) -> Value;
    fn map_items(&self, f: impl FnMut(Value, Value) -> Value) -> Value;
    fn filter_items(&self, f: impl FnMut(Value, Value) -> Value) -> Value;
    fn find_item(&self, f: impl FnMut(Value, Value) -> Value) -> Value;
    fn each(&self, f: impl FnMut(Value, Value) -> Value);
}
impl Web for Value {
    fn prop(&self, key: impl Into<Value>) -> Value {
        if self.is_null() || self.is_undefined() {
            return NONE;
        }
        let key = key.into();
        if self.is_object() || self.is_function() {
            return Reflect::get(self, &key).unwrap_throw();
        }
        let boxed = builtin("Object").call(std::slice::from_ref(self));
        Reflect::get(&boxed, &key).unwrap_throw()
    }
    fn put(&self, key: impl Into<Value>, value: Value) {
        Reflect::set(self, &key.into(), &value).unwrap_throw();
    }
    fn invoke(&self, method: &str, values: &[Value]) -> Value {
        let function = self.prop(method);
        if function.is_undefined() || function.is_null() {
            return NONE;
        }
        Reflect::apply(function.unchecked_ref::<Function>(), self, &args(values)).unwrap_throw()
    }
    fn call(&self, values: &[Value]) -> Value {
        Reflect::apply(
            self.unchecked_ref::<Function>(),
            &js_sys::global(),
            &args(values),
        )
        .unwrap_throw()
    }
    fn or_value(self, fallback: impl FnOnce() -> Value) -> Value {
        if self.is_truthy() { self } else { fallback() }
    }
    fn and_value(self, next: impl FnOnce() -> Value) -> Value {
        if self.is_truthy() { next() } else { self }
    }
    fn coalesce(self, fallback: impl FnOnce() -> Value) -> Value {
        if self.is_null() || self.is_undefined() {
            fallback()
        } else {
            self
        }
    }
    fn default_arg(self, fallback: impl FnOnce() -> Value) -> Value {
        if self.is_undefined() {
            fallback()
        } else {
            self
        }
    }
    fn extend_props(self, source: Value) -> Value {
        if !source.is_null() && !source.is_undefined() {
            Object::<JsValue>::assign(self.unchecked_ref(), source.unchecked_ref());
        }
        self
    }
    fn with(self, key: impl Into<Value>, value: Value) -> Value {
        self.put(key, value);
        self
    }
    fn map_items(&self, mut f: impl FnMut(Value, Value) -> Value) -> Value {
        items(self)
            .into_iter()
            .enumerate()
            .map(|(i, x)| f(x, v(i as f64)))
            .collect::<Array>()
            .into()
    }
    fn filter_items(&self, mut f: impl FnMut(Value, Value) -> Value) -> Value {
        items(self)
            .into_iter()
            .enumerate()
            .filter_map(|(i, x)| f(x.clone(), v(i as f64)).is_truthy().then_some(x))
            .collect::<Array>()
            .into()
    }
    fn find_item(&self, mut f: impl FnMut(Value, Value) -> Value) -> Value {
        items(self)
            .into_iter()
            .enumerate()
            .find_map(|(i, x)| f(x.clone(), v(i as f64)).is_truthy().then_some(x))
            .unwrap_or(NONE)
    }
    fn each(&self, mut f: impl FnMut(Value, Value) -> Value) {
        if self.is_null() || self.is_undefined() {
            return;
        }
        for (i, x) in items(self).into_iter().enumerate() {
            f(x, v(i as f64));
        }
    }
}
pub(super) fn callback0(f: impl FnMut() -> Value + 'static) -> Value {
    Closure::<dyn FnMut() -> Value>::new(f).into_js_value()
}
pub(super) fn callback1(f: impl FnMut(Value) -> Value + 'static) -> Value {
    Closure::<dyn FnMut(Value) -> Value>::new(f).into_js_value()
}
pub(super) fn callback2(f: impl FnMut(Value, Value) -> Value + 'static) -> Value {
    Closure::<dyn FnMut(Value, Value) -> Value>::new(f).into_js_value()
}

/// Run the synchronous portion before yielding, so form submit handlers can cancel navigation.
pub(super) fn promise(f: impl Future<Output = Result<Value, Value>> + 'static) -> Value {
    let mut f = Box::pin(f);
    match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Pending => future_to_promise(f).into(),
        Poll::Ready(Ok(v)) => Promise::resolve(&v).into(),
        Poll::Ready(Err(e)) => Promise::reject(&e).into(),
    }
}
pub(super) async fn wait(value: Value) -> Result<Value, Value> {
    JsFuture::from(Promise::resolve(&value)).await
}
