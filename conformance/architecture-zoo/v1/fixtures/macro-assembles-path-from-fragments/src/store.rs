macro_rules! at_root {
    ($name:ident) => {
        crate::$name
    };
}
fn f(_: at_root!(Policy)) {}
