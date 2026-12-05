pub struct LayoutId;
#[macro_export]
macro_rules! adapter_policy {
    () => {
        $crate::adapters::policy::Policy
    };
}
