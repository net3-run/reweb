use rejs_macro::js_object;

type Value = ();

#[js_object]
#[repr(C)]
struct Bad {
  tag: u32,
  slot_li: [Value; 2],
}

fn main() {}
