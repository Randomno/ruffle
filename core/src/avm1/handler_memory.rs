//! PROTOTYPE, not for merging: a model of how Flash Player 8+ seems to remember event handlers.
//!
//! - Each clip and button remembers which handlers it has, its own or inherited.
//! - One "a handler may have been added" state (`maybe_added`) says whether that may be out of date.
//!   While it's set, a clip also has the handlers that a lookup finds now, but they aren't stored,
//!   and prototype links aren't searched.
//! - The next frame tick rechecks everything and clears it. It starts out set, and the first tick
//!   leaves it set.
//! - While it's clear, each prototype link searches the new chain for a handler name, with no limit.
//! - A recheck only adds. A handler is forgotten when the object's own property is deleted, or when
//!   a movie is loaded into the clip.
//!
//! In Flash Player 7 and older the state is never cleared and nothing is remembered, so only the
//! current properties count.

use crate::avm1::{Activation, Error, Object, Value};
use crate::context::UpdateContext;
use crate::display_object::{DisplayObject, TDisplayObject, TDisplayObjectContainer};
use crate::string::WStr;
use gc_arena::Collect;
use ruffle_macros::istr;
use std::cell::Cell;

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

#[derive(Collect)]
#[collect(require_static)]
pub struct HandlerState {
    maybe_added: Cell<bool>,
    first_tick_done: Cell<bool>,
    /// A link closed a loop that Flash Player would search forever.
    hung: Cell<bool>,
}

impl HandlerState {
    pub fn new() -> Self {
        Self {
            maybe_added: Cell::new(true),
            first_tick_done: Cell::new(false),
            hung: Cell::new(false),
        }
    }

    pub fn take_hang(&self) -> bool {
        self.hung.replace(false)
    }

    /// A property was set on some object. A function's local variables and parameters count too,
    /// unless they're in registers.
    pub fn property_set(&self, name: &WStr) {
        if !self.maybe_added.get() && is_handler(name) {
            tracing::debug!("{name} was set, so clips will be rechecked");
            self.maybe_added.set(true);
        }
    }
}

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

/// An object's own property was deleted.
pub fn property_deleted(object: Object<'_>, name: &WStr) {
    if let Some(memory) = object
        .as_display_object_no_super()
        .and_then(DisplayObject::avm1_handler_memory)
        && let Some(bit) = handler_bit(name)
    {
        memory.set(memory.get() & !bit);
    }
}

/// An object's `__proto__` was set, by a script or on creation. Searches the chain.
pub fn linked<'gc>(activation: &mut Activation<'_, 'gc>, proto: Option<Value<'gc>>) {
    // SWF 5 has no handler properties, and no search.
    if activation.swf_version() >= 6 {
        search(activation.context, proto);
    }
}

fn search<'gc>(context: &UpdateContext<'gc>, proto: Option<Value<'gc>>) {
    let state = context.avm1.handler_state();
    if state.maybe_added.get() {
        return;
    }
    let Some(Value::Object(mut current)) = proto else {
        return;
    };
    // Flash Player has no loop check. This one (Brent's algorithm) only stands in for the hang.
    let mut marker = current;
    let mut steps = 0u64;
    let mut limit = 1u64;
    loop {
        if own_handlers(current) != 0 {
            state.maybe_added.set(true);
            return;
        }
        let Some(proto) = next_in_chain(context, current) else {
            return;
        };
        current = proto;
        if Object::ptr_eq(current, marker) {
            state.hung.set(true);
            return;
        }
        steps += 1;
        if steps == limit {
            marker = current;
            steps = 0;
            limit *= 2;
        }
    }
}

/// The handlers that a clip or button has now, its own or inherited.
///
/// Like any other lookup, this ends all scripts if the chain is too long.
fn current<'gc>(context: &mut UpdateContext<'gc>, dobj: DisplayObject<'gc>) -> u32 {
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

/// The handlers that a clip or button counts as having.
pub fn handlers<'gc>(context: &mut UpdateContext<'gc>, dobj: DisplayObject<'gc>) -> u32 {
    let remembered = dobj.avm1_handler_memory().map_or(0, Cell::get);
    if context.avm1.handler_state().maybe_added.get() {
        remembered | current(context, dobj)
    } else {
        remembered
    }
}

/// Whether a clip or button's handler should be called for an event.
pub fn should_call<'gc>(
    context: &mut UpdateContext<'gc>,
    dobj: DisplayObject<'gc>,
    object: Object<'gc>,
    name: &WStr,
) -> bool {
    // Others, like LoadVars objects, look their handlers up each time.
    if dobj.avm1_handler_memory().is_none()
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

/// A movie was loaded into a clip, or its movie was unloaded.
pub fn movie_replaced<'gc>(context: &UpdateContext<'gc>, dobj: DisplayObject<'gc>) {
    if let Some(memory) = dobj.avm1_handler_memory() {
        memory.set(0);
        search(context, dobj.object1().map(Value::Object));
    }
}

/// The start of a frame tick, before any script runs.
pub fn frame_tick(context: &mut UpdateContext<'_>) {
    fn visit<'gc>(context: &mut UpdateContext<'gc>, dobj: DisplayObject<'gc>) {
        if let Some(memory) = dobj.avm1_handler_memory() {
            memory.set(memory.get() | current(context, dobj));
        }
        if let Some(container) = dobj.as_container() {
            for child in container.iter_render_list() {
                visit(context, child);
            }
        }
    }

    if context.avm1.player_version() < 8 {
        return;
    }

    if !context.avm1.handler_state().first_tick_done.get() {
        // The first tick is the one that runs the root's frame 1.
        let root = context.stage.root_clip().and_then(|r| r.as_movie_clip());
        if root.is_none_or(|root| !root.initialized()) {
            return;
        }
        context.avm1.handler_state().first_tick_done.set(true);
    }

    if context.avm1.handler_state().maybe_added.get() {
        visit(context, context.stage.into());
        context.avm1.handler_state().maybe_added.set(false);
    }
}
