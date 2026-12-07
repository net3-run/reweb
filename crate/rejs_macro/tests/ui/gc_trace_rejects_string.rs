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
  name: String,
}

fn main() {
  let _bad = Bad {
    name: String::new(),
  };
}
