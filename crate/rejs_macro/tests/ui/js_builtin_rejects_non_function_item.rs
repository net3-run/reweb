use rejs_macro::js_builtin;

#[js_builtin]
pub mod bad {
  #[js(name = "value")]
  pub const VALUE: u8 = 1;
}

fn main() {}
