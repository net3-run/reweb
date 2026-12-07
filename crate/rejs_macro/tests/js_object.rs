//! Layout tests for the `js_object` attribute macro.

use core::mem::{offset_of, size_of};

use rejs_macro::js_object;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Value(pub u64);

#[js_object]
#[repr(C)]
pub struct SlotObj {
  pub tag: u32,
  pub len: u32,
  pub slot_li: [Value; 4],
}

#[js_object]
#[repr(C)]
pub struct TailObj<const N: usize> {
  pub tag: u64,
  pub slot_li: [Value; N],
}

#[js_object]
#[repr(C)]
pub struct GenericObj<T> {
  pub tag: u32,
  pub slot_li: [T; 2],
}

#[js_object]
#[repr(C)]
pub struct TupleObj(pub u32, pub [Value; 2]);

#[js_object]
#[repr(C)]
pub struct MarkedObj {
  pub tag: u32,
  #[js(slot)]
  pub inline: [Value; 2],
}

#[test]
fn named_slot_offset_matches_layout() {
  assert_eq!(SlotObj::INLINE_SLOT_START, offset_of!(SlotObj, slot_li));
  assert_eq!(SlotObj::INLINE_SLOT_SIZE, size_of::<Value>());
  assert_eq!(SlotObj::INLINE_SLOT_COUNT, 4);
  assert_eq!(
    SlotObj::INLINE_SLOT_END,
    SlotObj::INLINE_SLOT_START + 4 * size_of::<Value>()
  );
  assert_eq!(SlotObj::SIZE, size_of::<SlotObj>());
  assert_eq!(SlotObj::INLINE_SLOT_END, SlotObj::SIZE);
}

#[test]
fn slot_accessor_is_zero_cost_view() {
  let mut obj = SlotObj {
    tag: 1,
    len: 2,
    slot_li: [Value(10), Value(20), Value(30), Value(40)],
  };
  assert_eq!(
    obj.inline_slot_li(),
    &[Value(10), Value(20), Value(30), Value(40)][..]
  );
  assert_eq!(obj.inline_slot_at(2), Some(&Value(30)));
  assert_eq!(obj.inline_slot_at(4), None);
  if let Some(slot) = obj.inline_slot_at_mut(1) {
    slot.0 = 99;
  }
  assert_eq!(obj.inline_slot_li_mut()[1], Value(99));
  assert_eq!(
    SlotObj::inline_slot_offset(0),
    Some(SlotObj::INLINE_SLOT_START)
  );
  assert_eq!(
    SlotObj::inline_slot_offset(3),
    Some(SlotObj::INLINE_SLOT_START + 3 * SlotObj::INLINE_SLOT_SIZE)
  );
  assert_eq!(SlotObj::inline_slot_offset(4), None);
  assert!(SlotObj::is_inline_slot_offset(SlotObj::INLINE_SLOT_START));
  assert!(!SlotObj::is_inline_slot_offset(SlotObj::INLINE_SLOT_END));
  assert!(!SlotObj::is_inline_slot_offset(0));
}

#[test]
fn const_generic_slot_count_tracks_parameter() {
  assert_eq!(TailObj::<3>::INLINE_SLOT_COUNT, 3);
  assert_eq!(
    TailObj::<3>::INLINE_SLOT_START,
    offset_of!(TailObj<3>, slot_li)
  );
  assert_eq!(
    TailObj::<3>::INLINE_SLOT_END,
    TailObj::<3>::INLINE_SLOT_START + 3 * size_of::<Value>()
  );
  assert_eq!(TailObj::<3>::SIZE, size_of::<TailObj<3>>());
  assert_eq!(TailObj::<0>::INLINE_SLOT_COUNT, 0);
  assert_eq!(TailObj::<0>::SIZE, TailObj::<0>::INLINE_SLOT_START);
  assert_eq!(
    TailObj::<3>::inline_slot_offset(2),
    Some(TailObj::<3>::INLINE_SLOT_START + 2 * TailObj::<3>::INLINE_SLOT_SIZE)
  );

  let mut obj = TailObj::<3> {
    tag: 5,
    slot_li: [Value(1), Value(2), Value(3)],
  };
  assert_eq!(obj.inline_slot_li(), &[Value(1), Value(2), Value(3)][..]);
  assert_eq!(obj.inline_slot_at(1), Some(&Value(2)));
  assert_eq!(obj.inline_slot_at(3), None);
  if let Some(slot) = obj.inline_slot_at_mut(0) {
    slot.0 = 7;
  }
  assert_eq!(obj.inline_slot_li_mut()[0], Value(7));
  assert!(TailObj::<3>::is_inline_slot_offset(
    TailObj::<3>::INLINE_SLOT_START
  ));
}

#[test]
fn generic_slot_element_tracks_parameter_size() {
  assert_eq!(GenericObj::<u32>::INLINE_SLOT_SIZE, size_of::<u32>());
  assert_eq!(GenericObj::<u32>::INLINE_SLOT_COUNT, 2);
  assert_eq!(
    GenericObj::<u32>::INLINE_SLOT_START,
    offset_of!(GenericObj<u32>, slot_li)
  );
  assert_eq!(
    GenericObj::<u32>::INLINE_SLOT_END,
    GenericObj::<u32>::INLINE_SLOT_START + 2 * size_of::<u32>()
  );

  let obj = GenericObj::<u32> {
    tag: 1,
    slot_li: [3, 4],
  };
  assert_eq!(obj.inline_slot_li(), &[3, 4][..]);
  assert_eq!(obj.inline_slot_at(1), Some(&4));
  assert_eq!(obj.inline_slot_at(2), None);
}

#[test]
fn tuple_struct_uses_indexed_slot_field() {
  assert_eq!(TupleObj::INLINE_SLOT_START, offset_of!(TupleObj, 1));
  assert_eq!(TupleObj::INLINE_SLOT_COUNT, 2);
  assert_eq!(TupleObj::INLINE_SLOT_SIZE, size_of::<Value>());
  assert_eq!(
    TupleObj::INLINE_SLOT_END,
    TupleObj::INLINE_SLOT_START + 2 * size_of::<Value>()
  );
  assert_eq!(TupleObj::SIZE, size_of::<TupleObj>());

  let mut obj = TupleObj(9, [Value(4), Value(5)]);
  assert_eq!(obj.inline_slot_li(), &[Value(4), Value(5)][..]);
  assert_eq!(obj.inline_slot_at(0), Some(&Value(4)));
  assert_eq!(obj.inline_slot_at(2), None);
  if let Some(slot) = obj.inline_slot_at_mut(1) {
    slot.0 = 6;
  }
  assert_eq!(obj.inline_slot_li_mut()[1], Value(6));
  assert_eq!(
    TupleObj::inline_slot_offset(1),
    Some(TupleObj::INLINE_SLOT_START + TupleObj::INLINE_SLOT_SIZE)
  );
  assert_eq!(TupleObj::inline_slot_offset(2), None);
  assert!(TupleObj::is_inline_slot_offset(TupleObj::INLINE_SLOT_START));
}

#[test]
fn marked_slot_field_is_stripped_and_used() {
  assert_eq!(MarkedObj::INLINE_SLOT_START, offset_of!(MarkedObj, inline));
  assert_eq!(MarkedObj::INLINE_SLOT_COUNT, 2);
  assert_eq!(MarkedObj::INLINE_SLOT_SIZE, size_of::<Value>());
  assert_eq!(
    MarkedObj::INLINE_SLOT_END,
    MarkedObj::INLINE_SLOT_START + 2 * size_of::<Value>()
  );
  assert_eq!(MarkedObj::SIZE, size_of::<MarkedObj>());

  let mut obj = MarkedObj {
    tag: 3,
    inline: [Value(8), Value(9)],
  };
  assert_eq!(obj.inline_slot_li(), &[Value(8), Value(9)][..]);
  assert_eq!(obj.inline_slot_at(1), Some(&Value(9)));
  assert_eq!(obj.inline_slot_at(2), None);
  if let Some(slot) = obj.inline_slot_at_mut(0) {
    slot.0 = 10;
  }
  assert_eq!(obj.inline_slot_li_mut()[0], Value(10));
  assert_eq!(
    MarkedObj::inline_slot_offset(1),
    Some(MarkedObj::INLINE_SLOT_START + MarkedObj::INLINE_SLOT_SIZE)
  );
  assert_eq!(MarkedObj::inline_slot_offset(2), None);
  assert!(MarkedObj::is_inline_slot_offset(
    MarkedObj::INLINE_SLOT_START
  ));
}
