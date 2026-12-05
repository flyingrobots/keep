pub trait Reads {
    type ReadError;
    fn read(&self) -> Result<(), Self::ReadError>;
}

pub struct Local;

impl Reads for Local {
    type ReadError = crate::adapters::read::ReadError;
    fn read(&self) -> Result<(), Self::ReadError> {
        Ok(())
    }
}
