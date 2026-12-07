use core::mem::transmute;

use rejs_core::{CANONICAL_NAN, HeapTag, Value};

#[test]
fn number_bit_is_preserved() {
  let positive_zero = Value::canonicalize_f64(0.0);
  assert!(positive_zero.is_f64());
  assert_eq!(positive_zero.to_bits(), 0);
  assert_eq!(positive_zero.as_f64_unchecked().to_bits(), 0);

  let negative_zero = Value::from_number(-0.0);
  assert!(negative_zero.is_f64());
  assert_eq!(negative_zero.to_bits(), 0x8000_0000_0000_0000);
  assert_eq!(
    negative_zero.to_number_f64().to_bits(),
    0x8000_0000_0000_0000
  );

  let negative_infinity = Value::canonicalize_f64(f64::NEG_INFINITY);
  assert!(negative_infinity.is_f64());
  assert_eq!(negative_infinity.to_bits(), 0xFFF0_0000_0000_0000);

  let integer = Value::from_number(42.0);
  assert!(integer.is_i32());
  assert_eq!(integer.as_i32(), 42);

  let wide = Value::from_number(1e20);
  assert!(wide.is_f64());
  assert_eq!(wide.to_bits(), 1e20f64.to_bits());

  // The I32 payload is signed and the upper 16 payload bits stay clear.
  assert_eq!(Value::from_i32(i32::MIN).to_bits(), 0xFFF9_0000_8000_0000);
  assert_eq!(Value::from_i32(i32::MAX).to_bits(), 0xFFF9_0000_7FFF_FFFF);
  assert_eq!(Value::from_i32(-1).to_bits(), 0xFFF9_0000_FFFF_FFFF);

  // Exactly representable i32 bounds stay inline, one past them becomes f64.
  assert!(Value::from_number(i32::MIN as f64).is_i32());
  assert!(Value::from_number(i32::MAX as f64).is_i32());
  assert!(Value::from_number(2_147_483_648.0).is_f64());
  assert!(Value::from_number(-2_147_483_649.0).is_f64());
  assert_eq!(
    Value::from_number(f64::INFINITY).to_bits(),
    f64::INFINITY.to_bits()
  );
}

#[test]
fn poison_bit_is_detected() {
  // SAFETY: `Value` is `#[repr(transparent)]` over `u64`; this simulates a JIT
  // or snapshot writer storing an uncanonicalized x86_64 NaN.
  let poison: Value = unsafe { transmute(0xFFF8_0000_0000_0000u64) };
  assert!(poison.is_poison());
  assert!(!poison.is_f64());
  assert!(!poison.is_i32());
  assert!(!poison.is_nullish());
  assert_eq!(poison.heap_tag(), None);
}

#[test]
fn nan_is_canonicalized() {
  let hardware_nan = f64::from_bits(0xFFF8_0000_0000_0000);
  assert!(hardware_nan.is_nan());

  let nan_li = [
    hardware_nan,
    -f64::NAN,
    f64::from_bits(0xFFF0_0000_0000_0001),
    f64::from_bits(0x7FF0_0000_0000_0001),
    f64::NAN,
  ];
  for nan in nan_li {
    let value = Value::canonicalize_f64(nan);
    assert_eq!(value.to_bits(), CANONICAL_NAN);
    assert!(value.is_f64());
    assert!(!value.is_poison());
  }

  assert_eq!(Value::from_number(hardware_nan).to_bits(), CANONICAL_NAN);

  let nan = Value::canonicalize_f64(f64::NAN);
  assert!(nan.same_value(nan));
  assert!(nan.same_value_zero(nan));
  assert!(!nan.strict_eq_primitive(nan));
  assert!(!nan.to_boolean());
}

#[test]
fn small_bigint_edge() {
  let min = Value::from_small_bigint(Value::SMALL_BIGINT_MIN);
  assert_eq!(min.to_bits(), 0xFFFB_8000_0000_0000);
  assert_eq!(min.as_small_bigint(), -(1i64 << 47));
  assert!(min.is_small_bigint());
  assert!(min.is_bigint());
  assert!(!min.is_heap_ptr());

  let max = Value::from_small_bigint(Value::SMALL_BIGINT_MAX);
  assert_eq!(max.to_bits(), 0xFFFB_7FFF_FFFF_FFFF);
  assert_eq!(max.as_small_bigint(), (1i64 << 47) - 1);

  let zero = Value::from_small_bigint(0);
  assert_eq!(zero.to_bits(), 0xFFFB_0000_0000_0000);
  assert!(!zero.to_boolean());
  assert!(Value::from_small_bigint(1).to_boolean());
  assert!(Value::from_small_bigint(-1).to_boolean());

  for value in [-2i64, -1, 0, 1, 2, i32::MIN as i64, i32::MAX as i64] {
    assert_eq!(Value::from_small_bigint(value).as_small_bigint(), value);
  }
}

#[test]
fn equality_across_representation() {
  let int_zero = Value::from_i32(0);
  let positive_zero = Value::canonicalize_f64(0.0);
  let negative_zero = Value::canonicalize_f64(-0.0);

  assert!(!int_zero.bits_eq(positive_zero));
  assert!(int_zero.same_value(positive_zero));
  assert!(!int_zero.same_value(negative_zero));
  assert!(int_zero.same_value_zero(negative_zero));
  assert!(int_zero.strict_eq_primitive(negative_zero));

  let int_forty_two = Value::from_i32(42);
  let float_forty_two = Value::canonicalize_f64(42.0);
  assert!(!int_forty_two.bits_eq(float_forty_two));
  assert!(int_forty_two.same_value(float_forty_two));
  assert!(int_forty_two.same_value_zero(float_forty_two));
  assert!(int_forty_two.strict_eq_primitive(float_forty_two));
  assert_eq!(
    int_forty_two.to_number_f64().to_bits(),
    float_forty_two.to_number_f64().to_bits()
  );

  let small_zero = Value::from_small_bigint(0);
  assert!(!int_zero.strict_eq_primitive(small_zero));
  assert!(!int_zero.same_value(small_zero));
  assert!(!int_zero.same_value_zero(small_zero));
  assert!(small_zero.same_value(Value::from_small_bigint(0)));
  assert!(!Value::from_i32(1).same_value(Value::from_small_bigint(1)));

  assert!(!Value::UNDEFINED.same_value(Value::NULL));
  assert!(Value::UNDEFINED.same_value(Value::UNDEFINED));
}

#[test]
fn immediate_and_truthiness() {
  assert_eq!(Value::from_bool(false).to_bits(), 0xFFF8_0000_0000_0004);
  assert_eq!(Value::from_bool(true).to_bits(), 0xFFF8_0000_0000_0005);
  assert!(Value::from_bool(true).is_boolean());
  assert!(Value::from_bool(false).is_boolean());
  assert!(!Value::from_i32(1).is_boolean());

  let falsy_li = [
    Value::UNDEFINED,
    Value::NULL,
    Value::FALSE,
    Value::from_i32(0),
    Value::canonicalize_f64(0.0),
    Value::canonicalize_f64(-0.0),
    Value::canonicalize_f64(f64::NAN),
    Value::from_small_bigint(0),
  ];
  for value in falsy_li {
    assert!(!value.to_boolean(), "bits {:#018x}", value.to_bits());
  }

  let truthy_li = [
    Value::TRUE,
    Value::from_i32(1),
    Value::from_i32(-1),
    Value::canonicalize_f64(0.5),
    Value::canonicalize_f64(f64::NEG_INFINITY),
    Value::from_small_bigint(1),
    Value::from_symbol(0),
  ];
  for value in truthy_li {
    assert!(value.to_boolean(), "bits {:#018x}", value.to_bits());
  }

  assert!(Value::NULL.is_nullish());
  assert!(Value::UNDEFINED.is_nullish());
  assert!(!Value::FALSE.is_nullish());
  assert!(!Value::from_i32(0).is_nullish());
  assert!(Value::NULL.is_null());
  assert!(!Value::NULL.is_undefined());
  assert!(Value::UNDEFINED.is_undefined());
  assert!(Value::EMPTY.is_empty());
  assert!(Value::EXCEPTION.is_exception());
}

#[test]
fn symbol_carries_atom_id() {
  let symbol = Value::from_symbol(0xDEAD_BEEF);
  assert_eq!(symbol.to_bits(), 0xFFFA_0000_DEAD_BEEF);
  assert!(symbol.is_symbol());
  assert!(!symbol.is_heap_ptr());
  assert_eq!(symbol.as_symbol(), 0xDEAD_BEEF);
  assert!(symbol.same_value(Value::from_symbol(0xDEAD_BEEF)));
  assert!(!symbol.same_value(Value::from_symbol(0xDEAD_BEEE)));
}

#[test]
fn heap_pointer_round_trip() {
  let mut slot = 0x0123_4567_89AB_CDEFu64;
  let ptr = &raw mut slot;
  let tag_li = [
    HeapTag::Str,
    HeapTag::Obj,
    HeapTag::HeapBigInt,
    HeapTag::Cell,
  ];

  for tag in tag_li {
    let value = Value::from_heap_ptr(ptr.cast_const(), tag);
    assert!(value.is_heap_ptr());
    assert_eq!(value.heap_tag(), Some(tag));
    // SAFETY: the address was exposed by `from_heap_ptr` above and `slot` is
    // still alive for the duration of the test.
    let decoded = unsafe { value.as_heap_ptr::<u64>(tag) };
    assert_eq!(decoded, ptr);
  }

  let object = Value::from_heap_ptr(ptr.cast_const(), HeapTag::Obj);
  assert!(object.is_obj());
  assert!(!object.is_str());
  assert!(!object.is_cell());
  assert!(object.same_value(Value::from_heap_ptr(ptr.cast_const(), HeapTag::Obj)));

  // SAFETY: `object` carries `Obj` and the address points at the live `slot`.
  unsafe {
    *object.as_heap_ptr::<u64>(HeapTag::Obj) = 0xFEED_FACE_CAFE_BEEF;
  }
  assert_eq!(slot, 0xFEED_FACE_CAFE_BEEF);

  assert!(!Value::canonicalize_f64(f64::NEG_INFINITY).is_heap_ptr());
  assert!(!Value::from_i32(-1).is_heap_ptr());
  assert!(!Value::from_symbol(u32::MAX).is_heap_ptr());
  assert!(!Value::from_small_bigint(-1).is_heap_ptr());
  assert!(!Value::NULL.is_heap_ptr());
}
