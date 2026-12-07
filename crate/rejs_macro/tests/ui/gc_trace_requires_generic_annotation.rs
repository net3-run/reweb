use rejs_macro::GcTrace;

mod mock_gc {
  pub trait GcTrace {
    fn trace(&self, tracer: &mut Tracer);
  }

  pub struct Tracer;
}

#[derive(GcTrace)]
#[gc(crate = crate::mock_gc)]
struct Holder<T> {
  value: T,
}

fn main() {
  let holder = Holder { value: 1_u32 };
  let _ = holder.value;
}
