use rejs_macro::js_object;

type Value = u64;

#[js_object]
#[repr(C)]
struct Bad {
  #[js(slot)]
  slot_li: [Value; 2],
  tag: u32,
}

fn main() {}
