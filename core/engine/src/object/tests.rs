use crate::{JsNativeErrorKind, TestAction, run_test_actions};
use indoc::indoc;

#[test]
fn ordinary_has_instance_nonobject_prototype() {
    run_test_actions([TestAction::assert_native_error(
        indoc! {r#"
            function C() {}
            C.prototype = 1
            String instanceof C
        "#},
        JsNativeErrorKind::Type,
        "function has non-object prototype in instanceof check",
    )]);
}

#[test]
fn object_properties_return_order() {
    run_test_actions([
        TestAction::run_harness(),
        TestAction::run(indoc! {r#"
                var o = {
                    p1: 'v1',
                    p2: 'v2',
                    p3: 'v3',
                };
                o.p4 = 'v4';
                o[2] = 'iv2';
                o[0] = 'iv0';
                o[1] = 'iv1';
                delete o.p1;
                delete o.p3;
                o.p1 = 'v1';
            "#}),
        TestAction::assert(r#"arrayEquals(Object.keys(o), [ "0", "1", "2", "p2", "p4", "p1" ])"#),
        TestAction::assert(
            r#"arrayEquals(Object.values(o), [ "iv0", "iv1", "iv2", "v2", "v4", "v1" ])"#,
        ),
    ]);
}

#[test]
fn computed_properties() {
    use crate::{
        Context, JsData, JsObject, JsResult, JsValue, Source, js_string,
        object::ComputedProperties,
        property::{Attribute, PropertyDescriptor, PropertyKey},
    };
    use boa_gc::{Finalize, Trace};
    use std::collections::BTreeMap;

    #[derive(Debug, Default, Trace, Finalize, JsData)]
    struct Map(BTreeMap<String, JsValue>);

    fn name(key: &PropertyKey) -> Option<String> {
        match key {
            PropertyKey::String(name) => Some(name.to_std_string_escaped()),
            _ => None,
        }
    }

    impl ComputedProperties for Map {
        fn get(
            object: &JsObject,
            key: &PropertyKey,
            _: &mut Context,
        ) -> JsResult<Option<PropertyDescriptor>> {
            let map = object.downcast_ref::<Self>().expect("it's a map");
            let value = name(key).and_then(|name| map.0.get(&name).cloned());
            Ok(value.map(|value| {
                PropertyDescriptor::builder()
                    .value(value)
                    .writable(true)
                    .enumerable(true)
                    .configurable(true)
                    .build()
            }))
        }

        fn set(
            object: &JsObject,
            key: &PropertyKey,
            value: &JsValue,
            _: &mut Context,
        ) -> JsResult<Option<bool>> {
            let Some(name) = name(key) else {
                return Ok(None);
            };
            let mut map = object.downcast_mut::<Self>().expect("it's a map");
            map.0.insert(name, value.clone());
            Ok(Some(true))
        }

        fn delete(object: &JsObject, key: &PropertyKey, _: &mut Context) -> JsResult<Option<bool>> {
            let mut map = object.downcast_mut::<Self>().expect("it's a map");
            let removed = name(key).and_then(|name| map.0.remove(&name));
            Ok(removed.map(|_| true))
        }

        fn keys(object: &JsObject, _: &mut Context) -> JsResult<Vec<PropertyKey>> {
            let map = object.downcast_ref::<Self>().expect("it's a map");
            Ok(map
                .0
                .keys()
                .map(|name| js_string!(name.as_str()).into())
                .collect())
        }
    }

    let context = &mut Context::default();
    let prototype = context.intrinsics().constructors().object().prototype();
    let map = JsObject::from_proto_and_computed_data(prototype, Map::default());
    context
        .register_global_property(js_string!("map"), map.clone(), Attribute::all())
        .expect("the global is new");
    for (source, expected) in [
        (
            "map.b = 1; map['a'] = 2; map[0] = 3; map.b + map.a + map[0]",
            "6",
        ),
        ("Object.keys(map).join()", "a,b,0"),
        (
            "function get() { return map.c }; get(); map.c = 5; get()",
            "5",
        ),
        ("map.c = 7; get()", "7"),
        (
            "delete map.c; String([get(), 'c' in map, 'a' in map])",
            ",false,true",
        ),
        ("Object.defineProperty(map, 'd', { value: 9 }); map.d", "9"),
        (
            "map.hasOwnProperty('d') && JSON.stringify(map)",
            r#"{"a":2,"b":1,"d":9,"0":3}"#,
        ),
    ] {
        let value = context.eval(Source::from_bytes(source)).expect(source);
        let value = value.to_string(context).expect(source);
        assert_eq!(value.to_std_string_escaped(), expected, "{source}");
    }
    let map = map.downcast_ref::<Map>().expect("it's a map");
    assert_eq!(map.0.keys().collect::<Vec<_>>(), ["a", "b", "d"]);
}

#[test]
fn objects_that_stand_for_others() {
    use crate::{
        Context, JsData, JsObject, JsResult, Source, js_string, object::StandsFor,
        property::Attribute,
    };
    use boa_gc::{Finalize, Trace};

    #[derive(Debug, Trace, Finalize, JsData)]
    struct Stand(JsObject);

    impl StandsFor for Stand {
        fn target(object: &JsObject, _: &mut Context) -> JsResult<JsObject> {
            Ok(object.downcast_ref::<Self>().expect("it's one").0.clone())
        }
    }

    let context = &mut Context::default();
    let prototype = context.intrinsics().constructors().object().prototype();
    let (first, second) = (
        JsObject::from_proto_and_data(prototype.clone(), ()),
        JsObject::from_proto_and_data(prototype, ()),
    );
    let stand = JsObject::from_standing_data(Stand(first.clone()));
    for (name, object) in [("first", &first), ("second", &second), ("stand", &stand)] {
        context
            .register_global_property(js_string!(name), object.clone(), Attribute::all())
            .expect("the global is new");
    }
    let mut check = |all: &[(&str, &str)]| {
        for (source, expected) in all {
            let value = context.eval(Source::from_bytes(source)).expect(source);
            let value = value.to_string(context).expect(source);
            assert_eq!(value.to_std_string_escaped(), *expected, "{source}");
        }
    };
    check(&[
        ("function get() { return stand.a }; stand.a = 1; get(); get() + first.a", "2"),
        ("function set(to) { stand.s = to }; set(1); set(2); first.s", "2"),
        (
            "Object.defineProperty(stand, 'own', { get() { return this === stand }, configurable: true });
             stand.own",
            "true",
        ),
        ("first.own", "false"),
        ("Object.keys(stand).join()", "a,s"),
        ("'a' in stand && delete stand.a && !('a' in first)", "true"),
        ("Object.getPrototypeOf(stand) === Object.prototype", "true"),
        ("stand === first", "false"),
        ("first.a = 5; second.b = 6; get()", "5"),
    ]);
    stand.downcast_mut::<Stand>().expect("it's one").0 = second;
    check(&[
        ("String(get())", "undefined"),
        ("second.x = second.a = 7; get()", "7"),
        ("set(8); [first.s, second.s].join()", "2,8"),
        ("Object.keys(stand).join()", "b,a,x,s"),
    ]);
}
