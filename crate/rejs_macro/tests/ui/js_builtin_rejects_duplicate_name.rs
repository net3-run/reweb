use rejs_macro::js_builtin;

#[js_builtin]
pub mod bad {
  #[js(name = "same")]
  pub fn first(value: u8, _arg_li: &[u8]) -> u8 {
    value
  }

  #[js(name = "same")]
  pub fn second(value: u8, _arg_li: &[u8]) -> u8 {
    value
  }
}

fn main() {}
