//! Objects that stand for another one, which can change.

use super::{
    JsObject, JsPrototype, NativeObject, Object,
    datatypes::ObjectData,
    internal_methods::{
        InternalMethodPropertyContext, InternalObjectMethods, ORDINARY_INTERNAL_METHODS,
    },
};
use crate::{
    Context, JsResult, JsValue,
    property::{PropertyDescriptor, PropertyKey},
};
use thin_vec::ThinVec;

/// Native data of an object that stands for another one. Whatever is done with
/// the object is done with that one.
///
/// This is what a host needs for the [`WindowProxy`][spec] of HTML, which stays
/// the same while the global object it stands for is replaced.
///
/// Create the object with [`JsObject::from_standing_data`]. It can't be called.
///
/// [spec]: https://html.spec.whatwg.org/#the-windowproxy-exotic-object
pub trait StandsFor: NativeObject + Sized {
    /// Gets the object that `object` stands for right now. That can't be
    /// `object` itself.
    ///
    /// # Errors
    ///
    /// Any error is thrown to the running code.
    fn target(object: &JsObject, context: &mut Context) -> JsResult<JsObject>;
}

struct Methods<T>(std::marker::PhantomData<T>);

impl<T: StandsFor> Methods<T> {
    const METHODS: &'static InternalObjectMethods = &InternalObjectMethods {
        __get_prototype_of__: get_prototype_of::<T>,
        __set_prototype_of__: set_prototype_of::<T>,
        __is_extensible__: is_extensible::<T>,
        __prevent_extensions__: prevent_extensions::<T>,
        __get_own_property__: get_own_property::<T>,
        __define_own_property__: define_own_property::<T>,
        __has_property__: has_property::<T>,
        __get__: get::<T>,
        __try_get__: try_get::<T>,
        __set__: set::<T>,
        __delete__: delete::<T>,
        __own_property_keys__: own_property_keys::<T>,
        ..ORDINARY_INTERNAL_METHODS
    };
}

impl JsObject {
    /// Creates an object that stands for another one, which the data's type
    /// says.
    pub fn from_standing_data<T: StandsFor>(data: T) -> Self {
        Self::from_object_and_vtable(
            Object {
                data: ObjectData::new(data),
                properties: super::PropertyMap::from_prototype_unique_shape(None),
                extensible: true,
                private_elements: ThinVec::new(),
            },
            Methods::<T>::METHODS,
        )
    }
}

// The context for a property notes where it was found, for the next time it's
// looked up in the same place. That's not in this object, so what it stands for
// gets a context of its own.

fn get_prototype_of<T: StandsFor>(
    object: &JsObject,
    context: &mut Context,
) -> JsResult<JsPrototype> {
    T::target(object, context)?.__get_prototype_of__(context)
}

fn set_prototype_of<T: StandsFor>(
    object: &JsObject,
    prototype: JsPrototype,
    context: &mut Context,
) -> JsResult<bool> {
    T::target(object, context)?.__set_prototype_of__(prototype, context)
}

fn is_extensible<T: StandsFor>(object: &JsObject, context: &mut Context) -> JsResult<bool> {
    T::target(object, context)?.__is_extensible__(context)
}

fn prevent_extensions<T: StandsFor>(object: &JsObject, context: &mut Context) -> JsResult<bool> {
    T::target(object, context)?.__prevent_extensions__(context)
}

fn get_own_property<T: StandsFor>(
    object: &JsObject,
    key: &PropertyKey,
    context: &mut InternalMethodPropertyContext<'_>,
) -> JsResult<Option<PropertyDescriptor>> {
    let context: &mut Context = context;
    T::target(object, context)?.__get_own_property__(key, &mut context.into())
}

fn define_own_property<T: StandsFor>(
    object: &JsObject,
    key: &PropertyKey,
    descriptor: PropertyDescriptor,
    context: &mut InternalMethodPropertyContext<'_>,
) -> JsResult<bool> {
    let context: &mut Context = context;
    T::target(object, context)?.__define_own_property__(key, descriptor, &mut context.into())
}

fn has_property<T: StandsFor>(
    object: &JsObject,
    key: &PropertyKey,
    context: &mut InternalMethodPropertyContext<'_>,
) -> JsResult<bool> {
    let context: &mut Context = context;
    T::target(object, context)?.__has_property__(key, &mut context.into())
}

fn get<T: StandsFor>(
    object: &JsObject,
    key: &PropertyKey,
    receiver: JsValue,
    context: &mut InternalMethodPropertyContext<'_>,
) -> JsResult<JsValue> {
    let context: &mut Context = context;
    T::target(object, context)?.__get__(key, receiver, &mut context.into())
}

fn try_get<T: StandsFor>(
    object: &JsObject,
    key: &PropertyKey,
    receiver: JsValue,
    context: &mut InternalMethodPropertyContext<'_>,
) -> JsResult<Option<JsValue>> {
    let context: &mut Context = context;
    T::target(object, context)?.__try_get__(key, receiver, &mut context.into())
}

fn set<T: StandsFor>(
    object: &JsObject,
    key: PropertyKey,
    value: JsValue,
    receiver: JsValue,
    context: &mut InternalMethodPropertyContext<'_>,
) -> JsResult<bool> {
    let context: &mut Context = context;
    T::target(object, context)?.__set__(key, value, receiver, &mut context.into())
}

fn delete<T: StandsFor>(
    object: &JsObject,
    key: &PropertyKey,
    context: &mut InternalMethodPropertyContext<'_>,
) -> JsResult<bool> {
    let context: &mut Context = context;
    T::target(object, context)?.__delete__(key, &mut context.into())
}

fn own_property_keys<T: StandsFor>(
    object: &JsObject,
    context: &mut Context,
) -> JsResult<Vec<PropertyKey>> {
    T::target(object, context)?.__own_property_keys__(context)
}
