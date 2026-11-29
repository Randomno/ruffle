//! Object trait to expose objects to AVM

use crate::avm1::function::{ExecutionName, ExecutionReason, FunctionObject};
use crate::avm1::globals::bevel_filter::BevelFilter;
use crate::avm1::globals::blur_filter::BlurFilter;
use crate::avm1::globals::color_matrix_filter::ColorMatrixFilter;
use crate::avm1::globals::color_transform::ColorTransformObject;
use crate::avm1::globals::convolution_filter::ConvolutionFilter;
use crate::avm1::globals::date::Date;
use crate::avm1::globals::displacement_map_filter::DisplacementMapFilter;
use crate::avm1::globals::drop_shadow_filter::DropShadowFilter;
use crate::avm1::globals::file_reference::FileReferenceObject;
use crate::avm1::globals::glow_filter::GlowFilter;
use crate::avm1::globals::gradient_filter::GradientFilter;
use crate::avm1::globals::local_connection::LocalConnection;
use crate::avm1::globals::netconnection::NetConnection;
use crate::avm1::globals::shared_object::SharedObject;
use crate::avm1::globals::sound::Sound;
use crate::avm1::globals::style_sheet::StyleSheetObject;
use crate::avm1::globals::text_snapshot::TextSnapshotObject;
use crate::avm1::globals::transform::TransformObject;
use crate::avm1::globals::xml::Xml;
use crate::avm1::globals::xml_socket::XmlSocket;
use crate::avm1::object::super_object::SuperObject;
use crate::avm1::property_map::{SlotNow, SlotRef};
use crate::avm1::xml::XmlNode;
use crate::avm1::{Activation, Attribute, Error, Value};
use crate::bitmap::bitmap_data::BitmapData;
use crate::display_object::{
    Avm1Button, DisplayObject, EditText, MovieClip, TDisplayObject as _, Video,
};
use crate::html::TextFormat;
use crate::streams::NetStream;
use crate::string::{AvmString, WStr};
use gc_arena::{Collect, Gc, Mutation};
use ruffle_macros::istr;
use std::cell::{Cell, RefCell};
use std::marker::PhantomData;

mod script_object;
pub mod stage_object;
pub mod super_object;

pub use script_object::{Object, ObjectHandle, ObjectWeak};

/// Parse a canonical nonnegative AVM1 array index.
pub(crate) fn parse_canonical_array_index(name: &WStr) -> Option<i32> {
    let Ok(index) = name.parse::<i32>() else {
        return None;
    };

    // A canonical nonnegative decimal index has no sign or leading zero.
    let is_canonical = match index {
        0 => name.len() == 1,
        1.. => name
            .get(0)
            .is_some_and(|first| (b'1' as u16..=b'9' as u16).contains(&first)),
        _ => false,
    };

    debug_assert_eq!(
        is_canonical,
        index >= 0 && name == index.to_string().as_bytes()
    );

    is_canonical.then_some(index)
}

#[derive(Copy, Clone, Collect)]
#[collect(no_drop)]
pub enum NativeObject<'gc> {
    None,

    /// A `super` object, used to call superclass methods.
    ///
    /// `super` objects should never have any properties (including `__proto__`); instead,
    /// relevant operations are forwarded to the `SuperObject`'s target.
    Super(SuperObject<'gc>),
    /// A boxed boolean.
    Bool(bool),
    /// A boxed number.
    Number(BoxedF64<'gc>),
    /// A boxed string.
    String(AvmString<'gc>),
    /// Marker indicating that this object should behave like an array.
    ///
    /// This stores no data; all array properties are stored on the object's main `PropertyMap`.
    /// TODO(moulins): that doesn't seem entirely correct; in Flash Player, it is possible in
    /// certain circumstances (e.g. in a subclass constructor, before calling `super()`) to
    /// 'desynchronize' the "property view" and the "array view" (used by, e.g., `toString()`).
    Array(()),
    Function(Gc<'gc, FunctionObject<'gc>>),

    MovieClip(MovieClip<'gc>),
    Button(Avm1Button<'gc>),
    EditText(EditText<'gc>),
    Video(Video<'gc>),

    Date(Gc<'gc, Cell<Date>>),
    BlurFilter(BlurFilter<'gc>),
    BevelFilter(BevelFilter<'gc>),
    GlowFilter(GlowFilter<'gc>),
    DropShadowFilter(DropShadowFilter<'gc>),
    ColorMatrixFilter(ColorMatrixFilter<'gc>),
    DisplacementMapFilter(DisplacementMapFilter<'gc>),
    ConvolutionFilter(ConvolutionFilter<'gc>),
    GradientBevelFilter(GradientFilter<'gc>),
    GradientGlowFilter(GradientFilter<'gc>),
    ColorTransform(Gc<'gc, ColorTransformObject>),
    Transform(TransformObject<'gc>),
    TextFormat(Gc<'gc, RefCell<TextFormat>>),
    NetStream(NetStream<'gc>),
    BitmapData(BitmapData<'gc>),
    Xml(Xml<'gc>),
    XmlNode(XmlNode<'gc>),
    SharedObject(Gc<'gc, RefCell<SharedObject>>),
    XmlSocket(XmlSocket<'gc>),
    FileReference(FileReferenceObject<'gc>),
    NetConnection(NetConnection<'gc>),
    LocalConnection(LocalConnection<'gc>),
    Sound(Sound<'gc>),
    StyleSheet(StyleSheetObject<'gc>),
    TextSnapshot(TextSnapshotObject<'gc>),
}

const _: () = assert!(size_of::<NativeObject<'_>>() <= size_of::<[usize; 2]>());

/// Small wrapper struct to keep boxed f64s word-sized on every architecture.
#[derive(Copy, Clone, Collect)]
#[collect(no_drop)]
pub struct BoxedF64<'gc> {
    #[cfg(target_pointer_width = "64")]
    value: f64,
    #[cfg(not(target_pointer_width = "64"))]
    value: Gc<'gc, f64>,
    _marker: PhantomData<Gc<'gc, ()>>,
}

impl<'gc> BoxedF64<'gc> {
    #[inline]
    pub fn new(#[allow(unused)] mc: &Mutation<'gc>, value: f64) -> Self {
        Self {
            #[cfg(target_pointer_width = "64")]
            value,
            #[cfg(not(target_pointer_width = "64"))]
            value: Gc::new(mc, value),
            _marker: PhantomData,
        }
    }

    #[inline]
    pub fn value(self) -> f64 {
        #[cfg(target_pointer_width = "64")]
        return self.value;
        #[cfg(not(target_pointer_width = "64"))]
        return *self.value;
    }
}

impl<'gc> NativeObject<'gc> {
    pub fn as_display_object(self) -> Option<DisplayObject<'gc>> {
        match self {
            Self::MovieClip(dobj) => Some(DisplayObject::MovieClip(dobj)),
            Self::Button(dobj) => Some(DisplayObject::Avm1Button(dobj)),
            Self::EditText(dobj) => Some(DisplayObject::EditText(dobj)),
            Self::Video(dobj) => Some(DisplayObject::Video(dobj)),
            _ => None,
        }
    }
}

impl<'gc> Object<'gc> {
    /// Retrieve a named property from the object, or its prototype.
    /// Returns `None` if the property couldn't be found.
    pub fn get_opt(
        self,
        name: impl Into<AvmString<'gc>>,
        activation: &mut Activation<'_, 'gc>,
        call_resolve_fn: bool,
    ) -> Result<Option<Value<'gc>>, Error<'gc>> {
        // This duplicates logic already present in `SuperObject::proto` and so doesn't seem necessary.
        // But removing it would make `SuperObject`s go through an extra iteration in `search_prototype`,
        // which impacts the maximum possible depth before `Error::PrototypeRecursionLimit`.
        // TODO(moulins): Test this limit and figure out what is correct.
        let (this, proto) = if let Some(super_object) = self.as_super_object() {
            (super_object.this(), super_object.proto(activation))
        } else {
            (self, Value::Object(self))
        };

        let result = search_prototype(proto, name.into(), activation, this, call_resolve_fn)?;
        Ok(result.map(|(value, _depth)| value))
    }

    /// Retrieve a named property from the object, or its prototype.
    /// If the property couldn't be found, try to find and call a `__resolve` handler.
    pub fn get(
        self,
        name: impl Into<AvmString<'gc>>,
        activation: &mut Activation<'_, 'gc>,
    ) -> Result<Value<'gc>, Error<'gc>> {
        self.get_opt(name, activation, true)
            .map(|v| v.unwrap_or(Value::Undefined))
    }

    /// Retrieve a non-virtual property from the object, or its prototype.
    pub fn get_stored(
        self,
        name: AvmString<'gc>,
        activation: &mut Activation<'_, 'gc>,
    ) -> Result<Value<'gc>, Error<'gc>> {
        let mut depth = 0;
        let mut proto = Value::Object(self);

        while let Value::Object(p) = proto {
            if depth == 255 {
                return Err(Error::PrototypeRecursionLimit);
            }

            if let Some(value) = p.get_local_stored(name, activation) {
                return Ok(value);
            }

            proto = p.lookup_proto(activation);
            depth += 1;
        }

        Ok(Value::Undefined)
    }

    /// Set a named property on this object, or its prototype.
    #[inline]
    pub fn set(
        self,
        name: impl Into<AvmString<'gc>>,
        value: impl Into<Value<'gc>>,
        activation: &mut Activation<'_, 'gc>,
    ) -> Result<(), Error<'gc>> {
        self.set_internal(name.into(), value.into(), activation)
    }

    /// Non-generic body of `set`, kept separate to avoid duplicating this large
    /// function across every monomorphization of the outer wrapper.
    #[inline(never)]
    fn set_internal(
        self,
        name: AvmString<'gc>,
        mut value: Value<'gc>,
        activation: &mut Activation<'_, 'gc>,
    ) -> Result<(), Error<'gc>> {
        if name.is_empty() {
            return Ok(());
        }

        let (this, mut proto) = if let Some(super_object) = self.as_super_object() {
            (super_object.this(), super_object.proto(activation))
        } else {
            (self, Value::Object(self))
        };
        let watcher_result = self.call_watcher(activation, name, &mut value, this);

        if !self.has_own_property(activation, name) {
            // Before actually inserting a new property, we need to crawl the
            // prototype chain for virtual setters.
            while let Value::Object(this_proto) = proto {
                if this_proto.has_own_virtual(activation, name) {
                    let result = this_proto.call_setter(name, this.into(), value, activation);
                    match result {
                        Ok(_) => {}
                        Err(Error::PropertyRecursionLimit) => {
                            // Flash ignores it for compatibility with SWF<7.
                        }
                        Err(e) => {
                            return Err(e);
                        }
                    }
                    return Ok(());
                }

                proto = this_proto.proto(activation);
            }
        }

        let result = self.set_local(name, value, activation, this);
        watcher_result.and(result)
    }

    /// Call a method on the object.
    ///
    /// It is highly recommended to use this convenience method to perform
    /// method calls. It is morally equivalent to an AVM1 `ActionCallMethod`
    /// opcode. It will take care of retrieving the method, calculating its
    /// base prototype for `super` calls, and providing it with the correct
    /// `this` parameter.
    pub fn call_method(
        self,
        name: AvmString<'gc>,
        args: &[Value<'gc>],
        activation: &mut Activation<'_, 'gc>,
        reason: ExecutionReason,
    ) -> Result<Value<'gc>, Error<'gc>> {
        match self.native_no_super() {
            NativeObject::Super(zuper) => return zuper.call_method(name, args, activation, reason),
            native => {
                if native
                    .as_display_object()
                    .is_some_and(|dobj| dobj.avm1_removed())
                {
                    return Ok(Value::Undefined);
                }
            }
        }

        // 'special' method calls appear to skip the `__resolve` fallback logic
        let call_resolve_fn = !matches!(reason, ExecutionReason::Special);
        let (method, depth) =
            match search_prototype(Value::Object(self), name, activation, self, call_resolve_fn)? {
                Some((Value::Object(method), depth)) => (method, depth),
                _ => return Ok(Value::Undefined),
            };

        // If the method was found on the object itself, change `depth` as-if
        // the method was found on the object's prototype.
        let depth = depth.max(1);

        match method.as_function() {
            Some(exec) => exec.exec(
                ExecutionName::Dynamic(name),
                activation,
                self.into(),
                depth,
                args,
                reason,
                method,
            ),
            None => method.call(name, activation, self.into(), args),
        }
    }

    /// Determine if this object is an instance of a class.
    ///
    /// The class is provided in the form of its constructor function and the
    /// explicit prototype of that constructor function. It is assumed that
    /// they are already linked.
    ///
    /// Because ActionScript 2.0 added interfaces, this function cannot simply
    /// check the prototype chain and call it a day: each step in the chain has
    /// its own attached 'interface tree' which also needs to be checked.
    pub fn is_instance_of(
        self,
        activation: &mut Activation<'_, 'gc>,
        prototype: Object<'gc>,
    ) -> Result<bool, Error<'gc>> {
        // TODO(moulins): should we guard against infinite loops here?
        // A recursive prototype and/or interface chain will hang Flash Player.

        let mut interface_stack = smallvec::SmallVec::<[_; 4]>::new();
        let mut this = self;

        while let Value::Object(this_proto) = this.proto(activation) {
            interface_stack.push(this_proto);

            while let Some(interface) = interface_stack.pop() {
                if Object::ptr_eq(interface, prototype) {
                    return Ok(true);
                }

                interface_stack.extend(interface.interfaces().iter().cloned());
            }

            this = this_proto;
        }

        Ok(false)
    }

    /// Get the underlying XML node for this object, if it exists.
    pub fn as_xml_node(self) -> Option<XmlNode<'gc>> {
        match self.native() {
            NativeObject::Xml(xml) => Some(xml.root()),
            NativeObject::XmlNode(xml_node) => Some(xml_node),
            _ => None,
        }
    }

    /// Check if this object is in the prototype chain of the specified test object.
    pub fn is_prototype_of(self, activation: &mut Activation<'_, 'gc>, other: Object<'gc>) -> bool {
        // TODO(moulins): should we guard against infinite loops here?
        // A recursive prototype chain will hang Flash Player.

        let mut proto = other.proto(activation);

        while let Value::Object(proto_ob) = proto {
            if std::ptr::eq(self.as_ptr(), proto_ob.as_ptr()) {
                return true;
            }

            proto = proto_ob.proto(activation);
        }

        false
    }

    pub fn ptr_eq(a: Object<'gc>, b: Object<'gc>) -> bool {
        std::ptr::eq(a.as_ptr(), b.as_ptr())
    }

    pub fn get_stored_property(
        self,
        activation: &mut Activation<'_, 'gc>,
        name: AvmString<'gc>,
    ) -> Option<Value<'gc>> {
        let mut current_obj = Some(self);
        while let Some(obj) = current_obj {
            if obj.has_own_property(activation, name) {
                if obj.has_own_virtual(activation, name) {
                    // Ignore getters/setters
                    return None;
                }
                return obj.get_local_stored(name, activation);
            }
            current_obj = match obj.proto(activation) {
                Value::Object(o) => Some(o),
                _ => None,
            };
        }
        None
    }

    /// Checks if a property is virtual (a getter/setter) at the level where
    /// it is defined in the prototype chain.
    pub fn is_property_virtual(
        self,
        activation: &mut Activation<'_, 'gc>,
        name: AvmString<'gc>,
    ) -> bool {
        let mut current_obj = Some(self);
        while let Some(obj) = current_obj {
            if obj.has_own_property(activation, name) {
                return obj.has_own_virtual(activation, name);
            }
            current_obj = match obj.proto(activation) {
                Value::Object(o) => Some(o),
                _ => None,
            };
        }
        false
    }
}

pub enum ObjectPtr {}

/// Perform a prototype lookup of a given object.
///
/// This function returns both the `Value` and the prototype depth from which
/// it was grabbed from. If the property did not resolve, then it returns
/// `Ok(None)`.
///
/// The prototype depth can and should be used to populate the `depth`
/// parameter necessary to make `super` work.
pub fn search_prototype<'gc>(
    mut proto: Value<'gc>,
    name: AvmString<'gc>,
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    call_resolve_fn: bool,
) -> Result<Option<(Value<'gc>, u8)>, Error<'gc>> {
    let mut depth = 0;
    let orig_proto = proto;
    let mut noted = None;

    while let Value::Object(p) = proto {
        if depth == 255 {
            return Err(Error::PrototypeRecursionLimit);
        }

        if let Some(result) = p.call_getter(name, this.into(), activation).transpose() {
            match result {
                Err(Error::PropertyRecursionLimit) => {
                    // Flash falls back to local resolution for compatibility
                    // with SWF<7.
                }
                // TODO Should we propagate all errors here?
                Err(e @ Error::ThrownValue(_)) => return Err(e),
                Err(e @ Error::FunctionRecursionLimit(_)) => return Err(e),
                _ => {
                    let value = result.unwrap_or(Value::Undefined);
                    return Ok(Some((value, depth)));
                }
            };
        }

        if let Some(value) = p.get_local_stored(name, activation) {
            return Ok(Some((value, depth)));
        }

        if depth == 0 && call_resolve_fn {
            // The lookup goes past the object's own properties.
            noted = note_resolve_slot(p);
            lookup_past_own(p, activation);
        }

        proto = p.lookup_proto(activation);
        depth += 1;
    }

    if call_resolve_fn {
        match resolver_after_past_own(orig_proto, noted, activation)? {
            Resolver::Function(resolve) => {
                let result =
                    resolve.call(istr!("__resolve"), activation, this.into(), &[name.into()])?;
                return Ok(Some((result, 0)));
            }
            Resolver::Stop => return Ok(Some((Value::Undefined, 0))),
            Resolver::None => {
                // Ruffle issue 6707 (SPEC 5.6): at SWF 7+ a member miss that found nothing
                // at all gives a clip its missing entries back.
                if let Value::Object(o) = orig_proto {
                    heal_after_failed_miss(o, activation);
                }
            }
        }
    }

    Ok(None)
}

/// What a scope's or object's `__resolve` lookup gives (resolve-research SPEC 2).
pub enum Resolver<'gc> {
    Function(Object<'gc>),
    /// Ends the lookup with `undefined`.
    Stop,
    /// No resolver: the lookup goes on (to the next scope).
    None,
}

/// Before a lookup goes past `obj`'s own properties, notes the slot a sticky `obj`'s own
/// `__resolve` sits in. Flash seems to read that slot again afterwards instead of searching.
/// Nothing usually moves in between, but a clip's deferred entries can rebuild the array
/// (SPEC 5.3): see [`resolver_after_past_own`].
pub fn note_resolve_slot<'gc>(obj: Object<'gc>) -> Option<(Object<'gc>, SlotRef)> {
    if !obj.is_resolve_sticky() {
        return None;
    }
    obj.note_resolve_slot().map(|slot| (obj, slot))
}

/// The resolver for `x` after a lookup went past `x`'s own properties, with the slot
/// [`note_resolve_slot`] noted before that.
pub fn resolver_after_past_own<'gc>(
    x: Value<'gc>,
    noted: Option<(Object<'gc>, SlotRef)>,
    activation: &mut Activation<'_, 'gc>,
) -> Result<Resolver<'gc>, Error<'gc>> {
    if let Some((obj, slot)) = noted {
        match obj.read_slot(slot) {
            // Still `__resolve`, read as usual.
            SlotNow::Same => {}
            // Whatever moved there, read with the sticky rules: the new `__proto__` stops
            // the lookup, and nothing (past the end) means no resolver.
            SlotNow::Moved(v) => return Ok(sticky_resolver(v.unwrap_or(Value::Undefined))),
            // The slot is in the array the rebuild left behind. FP 27+ finds no resolver
            // there, so the lookup goes on (FP 8 to 26 differ, SPEC 5.5).
            SlotNow::Replaced => return Ok(Resolver::None),
        }
    }
    find_resolver(x, activation)
}

fn sticky_resolver<'gc>(v: Value<'gc>) -> Resolver<'gc> {
    match v {
        Value::Object(o) if o.as_function().is_some() => Resolver::Function(o),
        Value::Null | Value::Undefined => Resolver::None,
        _ => Resolver::Stop,
    }
}

/// The resolver for `x` (SPEC 2): the first own `__resolve` entry up the chain that counts.
pub fn find_resolver<'gc>(
    mut y: Value<'gc>,
    activation: &mut Activation<'_, 'gc>,
) -> Result<Resolver<'gc>, Error<'gc>> {
    let mut depth = 0;
    while let Value::Object(p) = y {
        if depth == 255 {
            return Err(Error::PrototypeRecursionLimit);
        }
        if let Some(v) = p.get_local_stored(istr!("__resolve"), activation) {
            if p.is_resolve_sticky() {
                return Ok(sticky_resolver(v));
            }
            match v {
                Value::Object(o) if o.as_function().is_some() => return Ok(Resolver::Function(o)),
                Value::Object(o) if o.as_display_object_no_super().is_none() => {
                    return Ok(Resolver::Stop);
                }
                _ => {} // primitives, null, undefined and clips are passed over
            }
        }
        y = p.lookup_proto(activation);
        depth += 1;
    }
    Ok(Resolver::None)
}

fn is_level0<'gc>(obj: Object<'gc>, activation: &Activation<'_, 'gc>) -> bool {
    activation
        .context
        .stage
        .root_clip()
        .and_then(|r| r.object1())
        .is_some_and(|r| std::ptr::eq(r.as_ptr(), obj.as_ptr()))
}

/// Adds whichever of `constructor` and `__proto__` the clip lacks, `constructor` first.
/// Returns false if it lacked neither.
pub(crate) fn add_missing_entries<'gc>(obj: Object<'gc>, activation: &mut Activation<'_, 'gc>) -> bool {
    let Some(link) = obj.proto_link() else {
        return false;
    };
    // A clip that never had its entries (a fresh `_level0`, a SWF 5 sprite) gets copies of its
    // link. One whose entry was deleted gets `MovieClip.prototype`, whatever the link holds:
    // a later write, a watcher's value or a registered class (`link_clip` 1, 3, 10).
    let proto = if obj.had_proto_entry() {
        match movie_clip_prototype(activation) {
            Some(p) => p,
            None => link,
        }
    } else {
        link
    };
    let lacks_constructor = !obj.has_own_property(activation, istr!("constructor"));
    let lacks_proto = !obj.has_own_property(activation, istr!("__proto__"));
    if !lacks_constructor && !lacks_proto {
        return false;
    }
    let attrs = Attribute::DONT_ENUM | Attribute::DONT_DELETE;
    if lacks_constructor {
        let constructor = match proto {
            Value::Object(p) => p.get_data(istr!("constructor"), activation),
            _ => None,
        }
        .unwrap_or(Value::Undefined);
        obj.define_value(activation.gc(), istr!("constructor"), constructor, attrs);
    }
    if lacks_proto {
        obj.define_value(activation.gc(), istr!("__proto__"), proto, attrs);
    }
    true
}

fn movie_clip_prototype<'gc>(activation: &mut Activation<'_, 'gc>) -> Option<Value<'gc>> {
    let class = activation.resolve_class([istr!("MovieClip")])?;
    class.prototype(activation)
}

/// A lookup on `obj` goes past its own properties (a miss, or a hit up the chain). A clip that
/// lacks `constructor`/`__proto__` adds them here below SWF 7; at SWF 7+ only `_level0`'s
/// first setup happens here, once (SPEC 5.1, 5.6). The inserts can rebuild the array under a
/// slot that [`note_resolve_slot`] noted (SPEC 5.3).
pub fn lookup_past_own<'gc>(obj: Object<'gc>, activation: &mut Activation<'_, 'gc>) {
    let Some(dobj) = obj.as_display_object_no_super() else {
        return;
    };
    // A clip whose link isn't an object (a primitive, `null` or `undefined` was stored, or an
    // accessor named `__proto__` was added) gets `MovieClip.prototype` back, in place
    // (SPEC 5.6, `proto_heal` cb/cn, `link_clip` 5, 7, 8). The point at which Flash does this is
    // untested; here it is the first lookup that goes past the clip's own properties.
    if let Some(link) = obj.proto_link()
        && !matches!(link, Value::Object(_))
        && obj.has_own_property(activation, istr!("__proto__"))
        && let Some(mp) = movie_clip_prototype(activation)
    {
        obj.reset_proto_in_place(activation.gc(), mp);
    }
    // Only a missing `__proto__` starts it: a clip that lost only `constructor` keeps it lost
    // (`proto_heal`, clip ck, at SWF 6 and 15).
    if obj.proto_link().is_none() || obj.has_own_property(activation, istr!("__proto__")) {
        return;
    }
    if deferred_setup_applies(dobj, obj) && add_missing_entries(obj, activation) {
        obj.set_root_setup_pending(activation.gc(), false);
    }
}

/// Whether a clip lacking its entries adds them on a lookup now: below SWF 7 always, at SWF 7+
/// only for `_level0`'s first setup.
pub(crate) fn deferred_setup_applies<'gc>(dobj: DisplayObject<'gc>, obj: Object<'gc>) -> bool {
    dobj.swf_version() < 7 || obj.root_setup_pending()
}

/// Between frame 1 and frame 2 a fresh `_level0` gets its entries, without asking any
/// resolver (SPEC 5.4).
pub fn finish_root_setup<'gc>(obj: Object<'gc>, activation: &mut Activation<'_, 'gc>) {
    if obj.root_setup_pending() && obj.is_fresh_root() {
        add_missing_entries(obj, activation);
        obj.set_root_setup_pending(activation.gc(), false);
    }
}

/// The heal of Ruffle issue 6707 at SWF 7+: a member miss that found nothing at all, with no
/// resolver, adds a clip's missing entries. `_level0`'s don't come back.
fn heal_after_failed_miss<'gc>(obj: Object<'gc>, activation: &mut Activation<'_, 'gc>) {
    let Some(dobj) = obj.as_display_object_no_super() else {
        return;
    };
    if dobj.swf_version() >= 7
        && !is_level0(obj, activation)
        && !obj.has_own_property(activation, istr!("__proto__"))
    {
        add_missing_entries(obj, activation);
    }
}

