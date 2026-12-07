use rejs_macro::js_object;

type Value = u64;

#[js_object]
#[repr(C)]
struct Bad {
  #[js(slot)]
  first: [Value; 2],
  #[js(slot)]
  second: [Value; 2],
}

fn main() {}
