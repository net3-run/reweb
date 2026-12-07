use rejs_macro::js_object;

#[js_object]
#[repr(C)]
struct Bad {
  tag: u32,
  tail: u64,
}

fn main() {}
