use std::fmt;
use std::io;

#[derive(Debug)]
pub enum Error {
    InvalidConfig(String),
    InvalidStatus(String),
    Sidecar(String),
    Io(io::Error),
    Timeout,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::InvalidConfig(m) => write!(f, "configuração da tailnet inválida: {m}"),
            Error::InvalidStatus(m) => write!(f, "status da tailnet ilegível: {m}"),
            Error::Sidecar(m) => write!(f, "sidecar da tailnet: {m}"),
            Error::Io(e) => write!(f, "erro de entrada e saída na tailnet: {e}"),
            Error::Timeout => write!(f, "tempo esgotado esperando a tailnet"),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;
