//! Objects whose properties are computed by the host.

use super::{
    JsObject, NativeObject, Object,
    datatypes::ObjectData,
    internal_methods::{
        InternalMethodPropertyContext, InternalObjectMethods, ORDINARY_INTERNAL_METHODS,
        ordinary_define_own_property, ordinary_delete, ordinary_get_own_property,
        ordinary_own_property_keys, ordinary_set,
    },
};
use crate::{
    Context, JsResult, JsValue,
    property::{PropertyDescriptor, PropertyKey},
};
use thin_vec::ThinVec;

/// Native data of an object some of whose properties are computed when they are
/// used, rather than stored in the object.
///
/// This is what a host needs for objects like the "legacy platform objects" of
/// [Web IDL][spec], such as `NodeList` or `Storage`.
///
/// Create the object with [`JsObject::from_proto_and_computed_data`]. Every
/// function gets the object itself, whose data can be reached with
/// [`JsObject::downcast_ref`]. Don't keep that borrowed while calling into the
/// context.
///
/// [spec]: https://webidl.spec.whatwg.org/#legacy-platform-object
pub trait ComputedProperties: NativeObject + Sized {
    /// Gets the descriptor of a computed property, or `None` if `key` isn't one.
    ///
    /// The descriptor should be configurable, as the property can go away.
    ///
    /// # Errors
    ///
    /// Any error is thrown to the running code.
    fn get(
        object: &JsObject,
        key: &PropertyKey,
        context: &mut Context,
    ) -> JsResult<Option<PropertyDescriptor>>;

    /// Sets a computed property, and returns whether that succeeded, or `None`
    /// if `key` should be stored in the object like any other property.
    ///
    /// # Errors
    ///
    /// Any error is thrown to the running code.
    fn set(
        object: &JsObject,
        key: &PropertyKey,
        value: &JsValue,
        context: &mut Context,
    ) -> JsResult<Option<bool>>;

    /// Deletes a computed property, and returns whether that succeeded, or
    /// `None` if `key` isn't one.
    ///
    /// # Errors
    ///
    /// Any error is thrown to the running code.
    fn delete(
        object: &JsObject,
        key: &PropertyKey,
        context: &mut Context,
    ) -> JsResult<Option<bool>>;

    /// Lists the keys of all computed properties.
    ///
    /// # Errors
    ///
    /// Any error is thrown to the running code.
    fn keys(object: &JsObject, context: &mut Context) -> JsResult<Vec<PropertyKey>>;
}

struct Methods<T>(std::marker::PhantomData<T>);

impl<T: ComputedProperties> Methods<T> {
    const METHODS: &'static InternalObjectMethods = &InternalObjectMethods {
        __get_own_property__: get_own_property::<T>,
        __define_own_property__: define_own_property::<T>,
        __set__: set::<T>,
        __delete__: delete::<T>,
        __own_property_keys__: own_property_keys::<T>,
        ..ORDINARY_INTERNAL_METHODS
    };
}

impl JsObject {
    /// Creates an object with the given prototype and data, some of whose
    /// properties are computed by the data's type.
    pub fn from_proto_and_computed_data<O: Into<Option<Self>>, T: ComputedProperties>(
        prototype: O,
        data: T,
    ) -> Self {
        Self::from_object_and_vtable(
            Object {
                data: ObjectData::new(data),
                properties: super::PropertyMap::from_prototype_unique_shape(prototype.into()),
                extensible: true,
                private_elements: ThinVec::new(),
            },
            Methods::<T>::METHODS,
        )
    }
}

fn get_own_property<T: ComputedProperties>(
    object: &JsObject,
    key: &PropertyKey,
    context: &mut InternalMethodPropertyContext<'_>,
) -> JsResult<Option<PropertyDescriptor>> {
    if let Some(descriptor) = T::get(object, key, context)? {
        return Ok(Some(descriptor));
    }
    ordinary_get_own_property(object, key, context)
}

fn define_own_property<T: ComputedProperties>(
    object: &JsObject,
    key: &PropertyKey,
    descriptor: PropertyDescriptor,
    context: &mut InternalMethodPropertyContext<'_>,
) -> JsResult<bool> {
    if let Some(value) = descriptor.value()
        && let Some(done) = T::set(object, key, value, context)?
    {
        return Ok(done);
    }
    ordinary_define_own_property(object, key, descriptor, context)
}

fn set<T: ComputedProperties>(
    object: &JsObject,
    key: PropertyKey,
    value: JsValue,
    receiver: JsValue,
    context: &mut InternalMethodPropertyContext<'_>,
) -> JsResult<bool> {
    let is_receiver = receiver
        .as_object()
        .is_some_and(|receiver| JsObject::equals(&receiver, object));
    if is_receiver && let Some(done) = T::set(object, &key, &value, context)? {
        return Ok(done);
    }
    ordinary_set(object, key, value, receiver, context)
}

fn delete<T: ComputedProperties>(
    object: &JsObject,
    key: &PropertyKey,
    context: &mut InternalMethodPropertyContext<'_>,
) -> JsResult<bool> {
    if let Some(done) = T::delete(object, key, context)? {
        return Ok(done);
    }
    ordinary_delete(object, key, context)
}

fn own_property_keys<T: ComputedProperties>(
    object: &JsObject,
    context: &mut Context,
) -> JsResult<Vec<PropertyKey>> {
    let mut keys = T::keys(object, context)?;
    for key in ordinary_own_property_keys(object, context)? {
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    Ok(keys)
}
