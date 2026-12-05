pub struct LayoutId;
pub mod g1 { pub use super::g2::*; }
pub mod g2 { pub use super::g3::*; }
pub mod g3 { pub use super::g4::*; }
pub mod g4 { pub use super::g5::*; }
pub mod g5 { pub use super::g6::*; }
pub mod g6 { pub use super::g7::*; }
pub mod g7 { pub use super::g8::*; }
pub mod g8 { pub use super::g9::*; }
pub mod g9 { pub use super::g10::*; }
pub mod g10 { pub use super::g11::*; }
pub mod g11 { pub use super::g12::*; }
pub mod g12 { pub use super::g13::*; }
pub mod g13 { pub use super::g14::*; }
pub mod g14 { pub use super::g15::*; }
pub mod g15 { pub use super::g16::*; }
pub mod g16 { pub use super::g17::*; }
pub mod g17 { pub use crate::adapters::policy::Policy; }
