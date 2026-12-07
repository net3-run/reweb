use rejs_macro::js_object;

type Value = u64;

#[js_object]
struct Bad {
  tag: u32,
  slot_li: [Value; 2],
}

fn main() {
  let _ = Value::default();
}
