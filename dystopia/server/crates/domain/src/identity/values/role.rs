#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    Guest,
    Cast,
    Other,
}

impl Role {
    pub fn from_code(code: i32) -> Role {
        match code {
            1 => Role::Guest,
            2 => Role::Cast,
            _ => Role::Other,
        }
    }
}
