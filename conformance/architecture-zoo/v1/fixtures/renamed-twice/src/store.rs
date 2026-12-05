use crate::adapters::policy::Policy as First;
use self::First as Second;
fn f(_: Second) {}
