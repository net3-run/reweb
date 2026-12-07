use core::marker::PhantomData;

use rejs_macro::GcTrace;

mod mock_gc {
  use core::marker::PhantomData;

  pub trait GcTrace {
    fn trace(&self, tracer: &mut Tracer);
  }

  pub struct Tracer;

  pub struct GcPtr<T>(pub PhantomData<T>);
}

#[derive(GcTrace)]
#[gc(crate = crate::mock_gc)]
struct Bad {
  #[gc(trace, skip)]
  ptr: mock_gc::GcPtr<u8>,
}

fn main() {
  let bad = Bad {
    ptr: mock_gc::GcPtr(PhantomData),
  };
  let _ = bad.ptr.0;
}
