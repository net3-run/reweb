use rejs_macro::GcTrace;

mod mock_gc {
  use core::marker::PhantomData;

  pub trait GcTrace {
    fn trace(&self, tracer: &mut Tracer);
  }

  pub struct Tracer;

  pub struct GcPtr<T>(pub usize, pub PhantomData<T>);
}

#[derive(GcTrace)]
#[gc(crate = crate::mock_gc)]
struct Hidden {
  ptr: Option<mock_gc::GcPtr<u8>>,
}

fn main() {
  let _hidden = Hidden { ptr: None };
}
