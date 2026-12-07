use rejs_macro::js_object;

#[js_object]
#[repr(C)]
struct Bad<T> {
  tag: u32,
  slot_li: [T; 2],
}

// A concrete instantiation is required to evaluate the per-monomorphisation
// guard; a module-level constant is evaluated even without code generation.
const _SIZE: usize = Bad::<()>::INLINE_SLOT_SIZE;

fn main() {}
