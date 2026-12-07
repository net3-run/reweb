use rejs_macro::js_builtin;

#[js_builtin]
pub mod bad {
  #[cfg(feature = "extra")]
  #[js(name = "extra")]
  pub fn extra(value: u8, _arg_li: &[u8]) -> u8 {
    value
  }
}

fn main() {}
