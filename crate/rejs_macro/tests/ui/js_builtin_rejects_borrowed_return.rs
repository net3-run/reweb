use rejs_macro::js_builtin;

#[js_builtin]
pub mod bad {
  #[js(name = "first")]
  pub fn first(left: &[u8], right: &[u8]) -> &[u8] {
    if left.len() > right.len() { left } else { right }
  }
}

fn main() {}
