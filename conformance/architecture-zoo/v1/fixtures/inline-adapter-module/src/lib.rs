mod adapters {
    #[cfg(any())]
    mod dormant;
    pub struct Policy;
}
mod authenticated_read;
mod layout;
mod pipeline;
mod reference;
mod store;
