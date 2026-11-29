//! The map of property names to values used by the ActionScript VM.
//! This allows for dynamically choosing case-sensitivity at runtime,
//! because SWFv6 and below is case-insensitive. This also maintains
//! the insertion order of properties, which is necessary for accurate
//! enumeration order.

use crate::string::{AvmString, WStr, utils as string_utils};
use fnv::FnvBuildHasher;
use gc_arena::Collect;
use indexmap::{Equivalent, IndexMap};
use std::hash::{Hash, Hasher};

type FnvIndexMap<K, V> = IndexMap<K, V, FnvBuildHasher>;

/// Flash Player's slot layout for a property table (resolve-research SPEC 5.2), kept next to
/// the map without storing real holes: a new property is appended, a delete leaves a hole,
/// and appending to a full table drops the holes, then doubles `cap` while live entries fill
/// 75% or more. Only the `_level0` first-miss quirk reads it, through a noted slot
/// ([`PropertyMap::note_resolve_slot`]).
#[derive(Clone, Copy, Debug, Collect)]
#[collect(require_static)]
pub struct SlotLayout {
    /// Live entries plus holes.
    pub slots_used: u32,
    pub cap: u32,
    /// Bumped on every rebuild.
    pub rebuilds: u32,
    /// The slot `__resolve` sits in.
    pub resolve_slot: Option<u32>,
}

/// A slot noted by [`PropertyMap::note_resolve_slot`], with the array it was noted in.
#[derive(Clone, Copy, Debug)]
pub struct SlotRef {
    slot: u32,
    cap: u32,
    rebuilds: u32,
}

/// What a noted slot holds when it's read again.
pub enum SlotNow<T> {
    /// The array wasn't rebuilt: the slot holds what it held.
    Same,
    /// The array was rebuilt in place: whichever entry moved into the slot, if any.
    Moved(Option<T>),
    /// The rebuild moved the entries to a bigger array; the noted slot is in the old one.
    Replaced,
}

impl<T> SlotNow<T> {
    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> SlotNow<U> {
        match self {
            Self::Same => SlotNow::Same,
            Self::Moved(v) => SlotNow::Moved(v.map(f)),
            Self::Replaced => SlotNow::Replaced,
        }
    }
}

impl Default for SlotLayout {
    fn default() -> Self {
        Self {
            slots_used: 0,
            cap: 4,
            rebuilds: 0,
            resolve_slot: None,
        }
    }
}

/// A map from property names to values.
#[derive(Default, Clone, Debug, Collect)]
#[collect(no_drop)]
pub struct PropertyMap<'gc, V>(FnvIndexMap<PropertyName<'gc>, V>, SlotLayout);

fn is_resolve_name(key: &WStr, case_sensitive: bool) -> bool {
    let resolve = WStr::from_units(b"__resolve");
    if case_sensitive {
        key == resolve
    } else {
        key.eq_ignore_case(resolve)
    }
}

/// Appends one slot, rebuilding first if the table is full. `live` is the number of live
/// entries before the append; `index_of_resolve` finds `__resolve`'s position among them.
fn layout_append(
    layout: &mut SlotLayout,
    live: usize,
    index_of_resolve: impl FnOnce() -> Option<usize>,
) -> u32 {
    if layout.slots_used >= layout.cap {
        // Rebuild: holes dropped, so each live entry's slot is its index in the map.
        layout.slots_used = live as u32;
        while layout.slots_used * 4 >= layout.cap * 3 {
            layout.cap *= 2;
        }
        layout.rebuilds = layout.rebuilds.wrapping_add(1);
        layout.resolve_slot = index_of_resolve().map(|i| i as u32);
    }
    layout.slots_used += 1;
    layout.slots_used - 1
}

impl<'gc, V> PropertyMap<'gc, V> {
    pub fn new() -> Self {
        Self(FnvIndexMap::default(), SlotLayout::default())
    }

    pub fn layout(&self) -> SlotLayout {
        self.1
    }

    pub fn layout_mut(&mut self) -> &mut SlotLayout {
        &mut self.1
    }

    /// Notes the slot `__resolve` sits in, to read it again later with [`Self::read_slot`].
    pub fn note_resolve_slot(&self) -> Option<SlotRef> {
        let layout = self.1;
        layout.resolve_slot.map(|slot| SlotRef {
            slot,
            cap: layout.cap,
            rebuilds: layout.rebuilds,
        })
    }

    /// What a noted slot holds now. Only appends may happen in between: a delete would leave
    /// a hole that the map doesn't keep.
    pub fn read_slot(&self, noted: SlotRef) -> SlotNow<&V> {
        let layout = self.1;
        if layout.rebuilds == noted.rebuilds {
            SlotNow::Same
        } else if layout.cap != noted.cap {
            // `cap` only grows, so a new `cap` means a new array.
            SlotNow::Replaced
        } else {
            // Rebuilt in place: no holes since, so each slot is its index in the map, and a
            // slot past the end holds nothing.
            SlotNow::Moved(self.0.get_index(noted.slot as usize).map(|(_, v)| v))
        }
    }

    /// Returns the number of stored properties.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn contains_key<T: AsRef<WStr>>(&self, key: T, case_sensitive: bool) -> bool {
        if case_sensitive {
            self.0.contains_key(&CaseSensitive(key.as_ref()))
        } else {
            self.0.contains_key(&CaseInsensitive(key.as_ref()))
        }
    }

    pub fn entry<'a>(&'a mut self, key: AvmString<'gc>, case_sensitive: bool) -> Entry<'gc, 'a, V> {
        if case_sensitive {
            match self.0.get_index_of(&CaseSensitive(key.as_ref())) {
                Some(index) => Entry::Occupied(OccupiedEntry {
                    map: &mut self.0,
                    layout: &mut self.1,
                    index,
                    case_sensitive,
                }),
                None => Entry::Vacant(VacantEntry {
                    map: &mut self.0,
                    layout: &mut self.1,
                    key,
                    case_sensitive,
                }),
            }
        } else {
            match self.0.get_index_of(&CaseInsensitive(key.as_ref())) {
                Some(index) => Entry::Occupied(OccupiedEntry {
                    map: &mut self.0,
                    layout: &mut self.1,
                    index,
                    case_sensitive,
                }),
                None => Entry::Vacant(VacantEntry {
                    map: &mut self.0,
                    layout: &mut self.1,
                    key,
                    case_sensitive,
                }),
            }
        }
    }

    /// Gets the value for the specified property.
    pub fn get<T: AsRef<WStr>>(&self, key: T, case_sensitive: bool) -> Option<&V> {
        if case_sensitive {
            self.0.get(&CaseSensitive(key.as_ref()))
        } else {
            self.0.get(&CaseInsensitive(key.as_ref()))
        }
    }

    /// Gets a mutable reference to the value for the specified property.
    pub fn get_mut<T: AsRef<WStr>>(&mut self, key: T, case_sensitive: bool) -> Option<&mut V> {
        if case_sensitive {
            self.0.get_mut(&CaseSensitive(key.as_ref()))
        } else {
            self.0.get_mut(&CaseInsensitive(key.as_ref()))
        }
    }

    /// Gets a value by index, based on insertion order.
    pub fn get_index(&self, index: usize) -> Option<&V> {
        self.0.get_index(index).map(|(_, v)| v)
    }

    pub fn insert(&mut self, key: AvmString<'gc>, value: V, case_sensitive: bool) -> Option<V> {
        match self.entry(key, case_sensitive) {
            Entry::Occupied(entry) => Some(entry.insert(value)),
            Entry::Vacant(entry) => {
                entry.insert(value);
                None
            }
        }
    }

    /// Returns the value tuples in Flash's iteration order (most recently added first).
    pub fn iter(&self) -> impl Iterator<Item = (AvmString<'gc>, &V)> {
        self.0.iter().rev().map(|(k, v)| (k.0, v))
    }

    /// Returns the key-value tuples in insertion order (oldest first).
    pub fn iter_insertion_order(&self) -> impl Iterator<Item = (AvmString<'gc>, &V)> {
        self.0.iter().map(|(k, v)| (k.0, v))
    }

    /// Returns the key-value tuples in Flash's iteration order (most recently added first).
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (AvmString<'gc>, &mut V)> {
        self.0.iter_mut().rev().map(|(k, v)| (k.0, v))
    }

    pub fn remove<T: AsRef<WStr>>(&mut self, key: T, case_sensitive: bool) -> Option<V> {
        // The slot stays as a hole.
        if is_resolve_name(key.as_ref(), case_sensitive) && self.contains_key(key.as_ref(), case_sensitive) {
            self.1.resolve_slot = None;
        }
        // Note that we must use shift_remove to maintain order in case this object is enumerated.
        if case_sensitive {
            self.0.shift_remove(&CaseSensitive(key.as_ref()))
        } else {
            self.0.shift_remove(&CaseInsensitive(key.as_ref()))
        }
    }
}

pub enum Entry<'gc, 'a, V> {
    Occupied(OccupiedEntry<'gc, 'a, V>),
    Vacant(VacantEntry<'gc, 'a, V>),
}

pub struct OccupiedEntry<'gc, 'a, V> {
    map: &'a mut FnvIndexMap<PropertyName<'gc>, V>,
    layout: &'a mut SlotLayout,
    index: usize,
    case_sensitive: bool,
}

impl<'gc, V> OccupiedEntry<'gc, '_, V> {
    pub fn remove_entry(&mut self) -> (AvmString<'gc>, V) {
        let (k, v) = self.map.shift_remove_index(self.index).unwrap();
        // The slot stays as a hole.
        if is_resolve_name(k.0.as_ref(), self.case_sensitive) {
            self.layout.resolve_slot = None;
        }
        (k.0, v)
    }

    pub fn get(&self) -> &V {
        self.map.get_index(self.index).unwrap().1
    }

    pub fn get_mut(&mut self) -> &mut V {
        self.map.get_index_mut(self.index).unwrap().1
    }

    pub fn insert(self, value: V) -> V {
        std::mem::replace(self.map.get_index_mut(self.index).unwrap().1, value)
    }
}

pub struct VacantEntry<'gc, 'a, V> {
    map: &'a mut FnvIndexMap<PropertyName<'gc>, V>,
    layout: &'a mut SlotLayout,
    key: AvmString<'gc>,
    case_sensitive: bool,
}

impl<V> VacantEntry<'_, '_, V> {
    pub fn insert(self, value: V) {
        let map = &*self.map;
        let cs = self.case_sensitive;
        let slot = layout_append(self.layout, map.len(), || {
            map.keys().position(|k| is_resolve_name(k.0.as_ref(), cs))
        });
        if is_resolve_name(self.key.as_ref(), cs) {
            self.layout.resolve_slot = Some(slot);
        }
        self.map.insert(PropertyName(self.key), value);
    }
}

/// Wraps a str-like type, causing the hash map to use a case insensitive hash and equality.
struct CaseInsensitive<T>(T);

impl Hash for CaseInsensitive<&WStr> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        swf_hash_string_ignore_case(self.0, state);
    }
}

impl<'gc> Equivalent<PropertyName<'gc>> for CaseInsensitive<&WStr> {
    fn equivalent(&self, key: &PropertyName<'gc>) -> bool {
        key.0.eq_ignore_case(self.0)
    }
}

/// Wraps an str-like type, causing the property map to use a case insensitive hash lookup,
/// but case sensitive equality.
struct CaseSensitive<T>(T);

impl Hash for CaseSensitive<&WStr> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        swf_hash_string_ignore_case(self.0, state);
    }
}

impl<'gc> Equivalent<PropertyName<'gc>> for CaseSensitive<&WStr> {
    fn equivalent(&self, key: &PropertyName<'gc>) -> bool {
        key.0 == self.0
    }
}

/// The property keys stored in the property map.
/// This uses a case insensitive hash to ensure that properties can be found in
/// SWFv6, which is case insensitive. The equality check is handled by the `Equivalent`
/// impls above, which allow it to be either case-sensitive or insensitive.
/// Note that the property of if key1 == key2 -> hash(key1) == hash(key2) still holds.
#[derive(Debug, Clone, PartialEq, Eq, Collect)]
#[collect(no_drop)]
struct PropertyName<'gc>(AvmString<'gc>);

impl Hash for PropertyName<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        swf_hash_string_ignore_case(self.0.as_ref(), state);
    }
}

fn swf_hash_string_ignore_case<H: Hasher>(s: &WStr, state: &mut H) {
    s.iter()
        .for_each(|c| string_utils::swf_to_lowercase(c).hash(state));
    state.write_u8(0xff);
}
