pub struct LayoutId;
pub fn default_policy() -> impl Sized {
    type Local = crate::adapters::policy::Policy;
    Local {}
}
