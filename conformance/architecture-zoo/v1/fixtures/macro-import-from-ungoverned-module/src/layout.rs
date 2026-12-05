pub struct LayoutId;
#[macro_export]
macro_rules! import_adapter_policy {
    () => {
        use $crate::adapters::policy::Policy;
    };
}
