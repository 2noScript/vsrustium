//! The extension host transport on Windows, where ipc.net.ts listens on a named pipe.
//! shortcut: no named pipe yet, so the extension host does not start on Windows; port/ledger.md M24 row exthost/src/lib.rs:31.

use std::io::{Error, ErrorKind, Read, Result, Write};
use std::path::Path;

pub enum Listener {}

pub enum Stream {}

impl Listener {
    pub fn bind(_path: &Path) -> Result<Listener> {
        Err(Error::new(ErrorKind::Unsupported, "the extension host does not run on Windows yet"))
    }

    pub fn set_nonblocking(&self, _nonblocking: bool) -> Result<()> {
        match *self {}
    }

    pub fn accept(&self) -> Result<(Stream, ())> {
        match *self {}
    }
}

impl Stream {
    #[cfg(test)]
    pub fn pair() -> Result<(Stream, Stream)> {
        Err(Error::new(ErrorKind::Unsupported, "no named pipe pair on Windows yet"))
    }

    pub fn try_clone(&self) -> Result<Stream> {
        match *self {}
    }

    pub fn set_nonblocking(&self, _nonblocking: bool) -> Result<()> {
        match *self {}
    }
}

impl Read for Stream {
    fn read(&mut self, _buf: &mut [u8]) -> Result<usize> {
        match *self {}
    }
}

impl Write for Stream {
    fn write(&mut self, _buf: &[u8]) -> Result<usize> {
        match *self {}
    }

    fn flush(&mut self) -> Result<()> {
        match *self {}
    }
}
