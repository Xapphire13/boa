use crate::{JsObject, JsSymbol, object::shape::slot::SlotAttributes, property::PropertyKey};

use super::{SharedShape, TransitionKey};

#[test]
fn test_prune_property_on_counter_limit() {
    let shape = SharedShape::root();

    for i in 0..255 {
        assert_eq!(
            shape.forward_transitions().property_transitions_count(),
            (i, i as u8)
        );

        shape.insert_property_transition(TransitionKey {
            property_key: PropertyKey::Symbol(JsSymbol::new(None).unwrap()),
            attributes: SlotAttributes::all(),
        });
    }

    assert_eq!(
        shape.forward_transitions().property_transitions_count(),
        (255, 255)
    );

    boa_gc::force_collect();

    {
        shape.insert_property_transition(TransitionKey {
            property_key: PropertyKey::Symbol(JsSymbol::new(None).unwrap()),
            attributes: SlotAttributes::all(),
        });
    }

    assert_eq!(
        shape.forward_transitions().property_transitions_count(),
        (1, 0)
    );

    {
        shape.insert_property_transition(TransitionKey {
            property_key: PropertyKey::Symbol(JsSymbol::new(None).unwrap()),
            attributes: SlotAttributes::all(),
        });
    }

    assert_eq!(
        shape.forward_transitions().property_transitions_count(),
        (2, 1)
    );

    boa_gc::force_collect();

    assert_eq!(
        shape.forward_transitions().property_transitions_count(),
        (2, 1)
    );
}

#[test]
fn test_prune_prototype_on_counter_limit() {
    let shape = SharedShape::root();
    // They're kept, so that none gets the address of one before it.
    let mut prototypes = Vec::new();
    let mut prototype = || {
        let prototype = JsObject::with_null_proto();
        prototypes.push(prototype.clone());
        Some(prototype)
    };

    assert_eq!(
        shape.forward_transitions().prototype_transitions_count(),
        (0, 0)
    );

    for i in 0..255 {
        assert_eq!(
            shape.forward_transitions().prototype_transitions_count(),
            (i, i as u8)
        );

        shape.change_prototype_transition(prototype());
    }

    boa_gc::force_collect();

    assert_eq!(
        shape.forward_transitions().prototype_transitions_count(),
        (255, 255)
    );

    {
        shape.change_prototype_transition(prototype());
    }

    assert_eq!(
        shape.forward_transitions().prototype_transitions_count(),
        (1, 0)
    );

    {
        shape.change_prototype_transition(prototype());
    }

    assert_eq!(
        shape.forward_transitions().prototype_transitions_count(),
        (2, 1)
    );

    boa_gc::force_collect();

    assert_eq!(
        shape.forward_transitions().prototype_transitions_count(),
        (2, 1)
    );
}

#[test]
fn test_prototype_transition_does_not_keep_prototype() {
    let shape = SharedShape::root();

    let prototype = JsObject::with_null_proto();
    let weak = boa_gc::WeakGc::new(prototype.inner());
    let next = shape.change_prototype_transition(Some(prototype.clone()));

    // As long as there's either, it leads to the same shape.
    drop(prototype);
    boa_gc::force_collect();
    let prototype = JsObject::from_inner(weak.upgrade().unwrap());
    let again = shape.change_prototype_transition(Some(prototype.clone()));
    assert_eq!(again.to_addr_usize(), next.to_addr_usize());
    assert_eq!(
        shape.forward_transitions().prototype_transitions_count().0,
        1
    );

    drop((prototype, next, again));
    boa_gc::force_collect();
    assert!(weak.upgrade().is_none());
}
