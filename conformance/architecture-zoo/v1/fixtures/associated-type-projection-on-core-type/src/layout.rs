pub struct LayoutId;
pub trait Port {
    type Out;
}
impl Port for LayoutId {
    type Out = crate::adapters::policy::Policy;
}
