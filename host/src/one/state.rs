pub enum Claim { /* nobody had it */ New, /* the process before this one has left it to it, for the next app */ Heir, /* somebody else has it */ Taken, /* the system does not say whether somebody has it, and why */ Unknown(String) }
/// With this code a process ends that is not the one
pub const TAKEN: i32 = 3;
