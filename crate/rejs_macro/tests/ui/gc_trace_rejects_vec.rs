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
  item_li: Vec<u8>,
}

fn main() {
  let _bad = Bad {
    item_li: Vec::new(),
  };
}
