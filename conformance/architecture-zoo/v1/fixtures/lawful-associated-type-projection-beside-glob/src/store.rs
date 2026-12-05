use crate::*;

pub trait Reads {
    type ReadError;
    fn read(&self) -> Result<(), Self::ReadError>;
}

pub fn drain<R: Reads>(source: &R) -> Result<(), R::ReadError> {
    source.read()
}

pub fn identify(_: &LayoutId) {}
