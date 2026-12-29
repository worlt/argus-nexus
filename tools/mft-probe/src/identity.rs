use crate::Failure;

// A target is an event selector, never evidence of access or a volume mapping.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Disk(u32),
    Volume(u32),
    Drive(u8),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Binding {
    pub volume: u128,
    pub target: Target,
}

pub struct Access {
    pub granted: bool,
    pub observed: Option<Binding>,
}

impl Access {
    pub fn verify(self, expected: Binding) -> Result<(), Failure> {
        if !self.granted {
            return Err(Failure::Denied);
        }
        if self.observed != Some(expected) {
            return Err(Failure::WrongVolume);
        }
        Ok(())
    }
}
