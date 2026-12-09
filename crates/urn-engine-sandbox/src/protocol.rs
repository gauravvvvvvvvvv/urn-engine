// SPDX-License-Identifier: MPL-2.0

use std::io::{self, Read, Write};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Message {
    Probe = 1,
    AccessDenied = 2,
    AccessAllowed = 3,
    UnexpectedError = 4,
}

impl Message {
    pub fn read(mut reader: impl Read) -> io::Result<Self> {
        let mut frame = [0u8; 8];
        reader.read_exact(&mut frame)?;
        let mut trailing = [0u8; 1];
        if reader.read(&mut trailing)? != 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "trailing IPC data",
            ));
        }
        match frame {
            [b'U', b'R', b'N', b'P', 1, 1, 0, 0] => Ok(Self::Probe),
            [b'U', b'R', b'N', b'P', 1, 2, 0, 0] => Ok(Self::AccessDenied),
            [b'U', b'R', b'N', b'P', 1, 3, 0, 0] => Ok(Self::AccessAllowed),
            [b'U', b'R', b'N', b'P', 1, 4, 0, 0] => Ok(Self::UnexpectedError),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid IPC message",
            )),
        }
    }

    pub fn write(self, mut writer: impl Write) -> io::Result<()> {
        writer.write_all(&[b'U', b'R', b'N', b'P', 1, self as u8, 0, 0])?;
        writer.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_complete_versioned_frames() {
        let mut frame = Vec::new();
        Message::AccessDenied.write(&mut frame).unwrap();
        assert_eq!(Message::read(&frame[..]).unwrap(), Message::AccessDenied);
        assert!(Message::read(&frame[..7]).is_err());
        let mut invalid = frame.clone();
        invalid[4] = 2;
        assert!(Message::read(&invalid[..]).is_err());
        invalid[4] = 1;
        invalid[5] = 255;
        assert!(Message::read(&invalid[..]).is_err());
        frame.push(0);
        assert!(Message::read(&frame[..]).is_err());
    }
}
