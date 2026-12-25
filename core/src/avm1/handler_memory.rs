//! PROTOTYPE, not for merging: which event handlers an AVM1 clip or button has.

use crate::avm1::{Error, Object, Value};
use crate::context::UpdateContext;
use crate::display_object::{DisplayObject, TDisplayObject};
use crate::string::WStr;
use ruffle_macros::istr;

const HANDLERS: [&str; 18] = [
    // The first seven put a clip in button mode.
    "onPress",
    "onRelease",
    "onReleaseOutside",
    "onRollOver",
    "onRollOut",
    "onDragOver",
    "onDragOut",
    "onLoad",
    "onUnload",
    "onEnterFrame",
    "onMouseMove",
    "onMouseDown",
    "onMouseUp",
    "onKeyDown",
    "onKeyUp",
    "onData",
    "onConstruct",
    "onInitialize",
];

/// The handlers that put a clip in button mode.
pub const BUTTON_HANDLERS: u32 = 0x7F;

/// How many objects a handler check searches, the clip included, before it fails with a
/// "Stack overflow". Reading a property allows one more.
const LOOKUP_LIMIT: usize = 256;

/// The handler with this name. It must start with a lowercase "on"; the case of the rest doesn't
/// matter.
fn handler_bit(name: &WStr) -> Option<u32> {
    if name.len() < 6 || name.at(0) != u16::from(b'o') || name.at(1) != u16::from(b'n') {
        return None;
    }
    HANDLERS
        .iter()
        .position(|h| name.eq_ignore_case(WStr::from_units(h.as_bytes())))
        .map(|i| 1 << i)
}

pub fn is_handler(name: &WStr) -> bool {
    handler_bit(name).is_some()
}

/// The handlers among an object's own properties.
fn own_handlers(object: Object<'_>) -> u32 {
    object.own_handler_names(|name| {
        HANDLERS
            .iter()
            .position(|h| name.eq_ignore_case(WStr::from_units(h.as_bytes())))
            .map_or(0, |i| 1 << i)
    })
}

fn next_in_chain<'gc>(context: &UpdateContext<'gc>, object: Object<'gc>) -> Option<Object<'gc>> {
    match object.own_data(istr!(context, "__proto__")) {
        Some(Value::Object(proto)) => Some(proto),
        _ => None,
    }
}

/// The handlers that a clip or button has now, its own or inherited.
///
/// Like any other lookup, this ends all scripts if the chain is too long.
pub fn handlers<'gc>(context: &mut UpdateContext<'gc>, dobj: DisplayObject<'gc>) -> u32 {
    let mut handlers = 0;
    let mut next = dobj.object1();
    for _ in 0..LOOKUP_LIMIT {
        let Some(object) = next else {
            return handlers;
        };
        handlers |= own_handlers(object);
        next = next_in_chain(context, object);
    }
    if next.is_some() && !context.avm1.is_halted() {
        tracing::error!("{}", Error::PrototypeRecursionLimit);
        context.avm1.halt();
    }
    handlers
}

/// Whether a clip or button's handler should be called for an event.
pub fn should_call<'gc>(
    context: &mut UpdateContext<'gc>,
    dobj: DisplayObject<'gc>,
    object: Object<'gc>,
    name: &WStr,
) -> bool {
    // Others, like LoadVars objects, look their handlers up each time.
    if (dobj.as_movie_clip().is_none() && dobj.as_avm1_button().is_none())
        || !dobj.object1().is_some_and(|o| Object::ptr_eq(o, object))
    {
        return true;
    }
    // The main movie's `_root.onLoad` is always looked up: in SWF 6 even `OnLoad` is called.
    if name == istr!(context, "onLoad")
        && let Some(root) = context.stage.root_clip()
        && DisplayObject::ptr_eq(root, dobj)
    {
        return true;
    }
    handler_bit(name).is_none_or(|bit| handlers(context, dobj) & bit != 0)
}
