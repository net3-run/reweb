use rejs_macro::GcTrace;

mod mock_gc {
  pub trait GcTrace {
    fn trace(&self, tracer: &mut Tracer);
  }

  pub struct Tracer;
}

#[derive(GcTrace)]
#[gc(crate = crate::mock_gc)]
union Bad {
  number: u32,
  float: f32,
}

fn main() {
  let _bad = Bad { number: 0 };
}
