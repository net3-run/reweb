use std::sync::Arc;

use rejs_macro::GcTrace;

mod mock_gc {
  pub trait GcTrace {
    fn trace(&self, tracer: &mut Tracer);
  }

  pub struct Tracer;
}

#[derive(GcTrace)]
#[gc(crate = crate::mock_gc)]
struct Bad {
  ptr: Arc<u8>,
}

fn main() {
  let _bad = Bad { ptr: Arc::new(0) };
}
