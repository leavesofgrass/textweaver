//! The document fingerprint position sync names a book by (the spec's H3).
//!
//! Two ways, as KOReader has them:
//!
//! - [`partial_md5`](crate::fingerprint::partial_md5) (the default,
//!   `content`): one MD5 over up to twelve samples of 1,024 bytes, read
//!   at [`OFFSETS`](crate::fingerprint::OFFSETS), stopping at the end of
//!   the source, a short last sample included. Only the very same file
//!   gives the same fingerprint; a book converted again, or downloaded
//!   elsewhere, is another book to the server.
//! - [`file_name_md5`](crate::fingerprint::file_name_md5) (`file_name`):
//!   the MD5 of the file's name with its extension and no folder.
//!
//! Both give 32 lowercase hex characters, a
//! [`Fingerprint`](crate::fingerprint::Fingerprint). MD5 here is
//! the protocol's requirement, not a security choice.
//!
//! The first offset is 0, not 256: KOReader's loop runs from -1, and
//! LuaJIT masks the negative shift so that `1024 << -2` overflows to 0.
//! The published test values (`tests/data/kosync/vectors.json`, BSD
//! 3-Clause) pin this, and a test proves the wrong variant's digests are
//! never produced.

use std::fmt;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

use md5::{Digest, Md5};

/// The size of one sample, in bytes.
pub const SAMPLE_SIZE: usize = 1024;

/// Where the twelve samples are read, in bytes from the start: 0, then
/// 1,024 times each power of four from 4^0 to 4^10.
pub const OFFSETS: [u64; 12] = [
    0,
    1_024,
    4_096,
    16_384,
    65_536,
    262_144,
    1_048_576,
    4_194_304,
    16_777_216,
    67_108_864,
    268_435_456,
    1_073_741_824,
];

/// A book's name on a position sync server: 32 lowercase hex characters.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Fingerprint([u8; 16]);

impl Fingerprint {
    /// The fingerprint as the protocol writes it, 32 lowercase hex
    /// characters.
    pub fn to_hex(&self) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut out = String::with_capacity(32);
        for b in self.0 {
            out.push(char::from(HEX[usize::from(b >> 4)]));
            out.push(char::from(HEX[usize::from(b & 0x0f)]));
        }
        out
    }

    /// The 16 bytes of the digest.
    pub fn bytes(&self) -> [u8; 16] {
        self.0
    }
}

impl fmt::Display for Fingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl fmt::Debug for Fingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Fingerprint({})", self.to_hex())
    }
}

/// KOReader's partial MD5 of anything that can be read and seeked: one
/// MD5 over the samples at [`OFFSETS`], in order, stopping at the first
/// offset at or past the end; a short last sample is hashed as it is,
/// never padded.
///
/// The source is left wherever the last read ended. An error reading it
/// is returned as it is; the caller says "this book could not be read for
/// its fingerprint" and sends nothing (R6).
pub fn partial_md5<R: Read + Seek + ?Sized>(source: &mut R) -> io::Result<Fingerprint> {
    let mut md5 = Md5::new();
    let mut buf = [0u8; SAMPLE_SIZE];
    for offset in OFFSETS {
        source.seek(SeekFrom::Start(offset))?;
        let n = read_up_to(source, &mut buf)?;
        if n == 0 {
            break;
        }
        md5.update(&buf[..n]);
        if n < SAMPLE_SIZE {
            // The end of the source: every later offset is past it.
            break;
        }
    }
    Ok(Fingerprint(md5.finalize().into()))
}

/// [`partial_md5`] of a file on disk.
pub fn partial_md5_of_file(path: &Path) -> io::Result<Fingerprint> {
    let mut file = File::open(path)?;
    partial_md5(&mut file)
}

/// The MD5 of a file's name with its extension and no folder, as
/// KOReader's `file_name` method has it. `None` when the path has no
/// file name, or one that is not valid Unicode (KOReader hashes the bytes
/// of its own name, so a lossy name could never match).
pub fn file_name_md5(path: &Path) -> Option<Fingerprint> {
    let name = path.file_name()?.to_str()?;
    Some(md5_of(name.as_bytes()))
}

/// The MD5 of some bytes, as a [`Fingerprint`].
pub(crate) fn md5_of(bytes: &[u8]) -> Fingerprint {
    Fingerprint(Md5::digest(bytes).into())
}

/// Reads until `buf` is full or the source ends, retrying an interrupted
/// read; the count read.
fn read_up_to<R: Read + ?Sized>(source: &mut R, buf: &mut [u8]) -> io::Result<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        match source.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(filled)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    use std::io::Cursor;

    /// The published test values, copied from the conformance project
    /// with their license (BSD 3-Clause) beside them.
    const VECTORS: &str = include_str!("../tests/data/kosync/vectors.json");

    fn vectors() -> Value {
        serde_json::from_str(VECTORS).expect("vectors.json is JSON")
    }

    /// The file's own formula: byte i is (i * 31 + (i >> 8)) mod 256.
    fn pattern(size: usize) -> Vec<u8> {
        (0..size)
            .map(|i| ((i.wrapping_mul(31) + (i >> 8)) % 256) as u8)
            .collect()
    }

    /// A made-up source of `len` bytes, zero except a 16-byte marker at
    /// each of the twelve offsets: the offset in decimal, zero-padded.
    /// Nothing is held but the position, so the 1 GiB case needs no file.
    struct Sparse {
        len: u64,
        pos: u64,
    }

    impl Sparse {
        fn byte_at(&self, at: u64) -> u8 {
            for offset in OFFSETS {
                if at >= offset && at < offset + 16 {
                    let marker = format!("{offset:016}");
                    return marker.as_bytes()[(at - offset) as usize];
                }
            }
            0
        }
    }

    impl Read for Sparse {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let left = self.len.saturating_sub(self.pos);
            let n = buf.len().min(usize::try_from(left).unwrap_or(usize::MAX));
            for (i, b) in buf[..n].iter_mut().enumerate() {
                *b = self.byte_at(self.pos + i as u64);
            }
            self.pos += n as u64;
            Ok(n)
        }
    }

    impl Seek for Sparse {
        fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
            match to {
                SeekFrom::Start(p) => self.pos = p,
                _ => return Err(io::Error::other("only seeks from the start")),
            }
            Ok(self.pos)
        }
    }

    /// The wrong variant, kept only to prove it is never what textweaver
    /// computes: the first offset read as 256.
    fn wrong_variant(data: &[u8]) -> String {
        let mut md5 = Md5::new();
        let mut offsets = OFFSETS;
        offsets[0] = 256;
        for offset in offsets {
            let at = usize::try_from(offset).unwrap();
            if at >= data.len() {
                break;
            }
            md5.update(&data[at..data.len().min(at + SAMPLE_SIZE)]);
        }
        Fingerprint(md5.finalize().into()).to_hex()
    }

    #[test]
    fn the_offsets_are_the_published_ones() {
        let v = vectors();
        let published: Vec<u64> = v["algorithm"]["offsets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| o.as_u64().unwrap())
            .collect();
        assert_eq!(published, OFFSETS);
        assert_eq!(
            v["algorithm"]["sampleSize"].as_u64(),
            Some(SAMPLE_SIZE as u64)
        );
    }

    #[test]
    fn generated_data_gives_the_published_digests() {
        let v = vectors();
        let cases = v["synthetic"].as_array().unwrap();
        assert_eq!(cases.len(), 7);
        for case in cases {
            let size = usize::try_from(case["size"].as_u64().unwrap()).unwrap();
            let want = case["digest"].as_str().unwrap();
            let got = partial_md5(&mut Cursor::new(pattern(size))).unwrap();
            assert_eq!(got.to_hex(), want, "size {size}");
        }
    }

    #[test]
    fn the_sparse_gibibyte_gives_its_published_digest() {
        let v = vectors();
        let len = v["sparse"]["size"].as_u64().unwrap();
        assert_eq!(len, 1_073_742_848);
        let mut source = Sparse { len, pos: 0 };
        let got = partial_md5(&mut source).unwrap();
        assert_eq!(got.to_hex(), v["sparse"]["digest"].as_str().unwrap());
    }

    #[test]
    fn the_wrong_variant_is_never_produced() {
        let v = vectors();
        let variant = &v["arithmeticVariant"];
        let wrong: Vec<&str> = variant
            .as_object()
            .unwrap()
            .iter()
            .filter(|(k, _)| !k.starts_with('_'))
            .map(|(_, d)| d.as_str().unwrap())
            .collect();
        assert_eq!(wrong.len(), 3);
        // The test's own copy of the wrong method does give the file's
        // wrong digest, so the comparison below means something.
        let p = pattern(200_000);
        assert_eq!(wrong_variant(&p), variant["P(200000)"].as_str().unwrap());
        // textweaver's fingerprint of every published case is none of them.
        let mut ours = Vec::new();
        for case in v["synthetic"].as_array().unwrap() {
            let size = usize::try_from(case["size"].as_u64().unwrap()).unwrap();
            ours.push(
                partial_md5(&mut Cursor::new(pattern(size)))
                    .unwrap()
                    .to_hex(),
            );
        }
        let len = v["sparse"]["size"].as_u64().unwrap();
        ours.push(partial_md5(&mut Sparse { len, pos: 0 }).unwrap().to_hex());
        for digest in &ours {
            assert!(!wrong.contains(&digest.as_str()), "{digest}");
        }
    }

    #[test]
    fn an_empty_source_is_the_md5_of_nothing() {
        let got = partial_md5(&mut Cursor::new(Vec::new())).unwrap();
        assert_eq!(got.to_hex(), "d41d8cd98f00b204e9800998ecf8427e");
    }

    #[test]
    fn a_read_that_fails_is_an_error_not_a_fingerprint() {
        struct Broken;
        impl Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::other("unreadable"))
            }
        }
        impl Seek for Broken {
            fn seek(&mut self, _: SeekFrom) -> io::Result<u64> {
                Ok(0)
            }
        }
        assert!(partial_md5(&mut Broken).is_err());

        // A source that fails from its third sample on: an error, never a
        // digest of the samples before it.
        struct FailsLater(Cursor<Vec<u8>>);
        impl Read for FailsLater {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                if self.0.position() >= OFFSETS[2] {
                    return Err(io::Error::other("unreadable"));
                }
                self.0.read(buf)
            }
        }
        impl Seek for FailsLater {
            fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
                self.0.seek(to)
            }
        }
        assert!(partial_md5(&mut FailsLater(Cursor::new(pattern(200_000)))).is_err());
    }

    #[test]
    fn every_size_differs_from_the_wrong_variant() {
        let v = vectors();
        for case in v["synthetic"].as_array().unwrap() {
            let size = usize::try_from(case["size"].as_u64().unwrap()).unwrap();
            let data = pattern(size);
            let ours = partial_md5(&mut Cursor::new(data.clone()))
                .unwrap()
                .to_hex();
            assert_ne!(ours, wrong_variant(&data), "size {size}");
        }
    }

    #[test]
    fn short_reads_are_filled_before_hashing() {
        // A source that hands out three bytes at a time gives the same
        // fingerprint as one that hands out all it can.
        struct Trickle(Cursor<Vec<u8>>);
        impl Read for Trickle {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                let n = buf.len().min(3);
                self.0.read(&mut buf[..n])
            }
        }
        impl Seek for Trickle {
            fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
                self.0.seek(to)
            }
        }
        let data = pattern(200_000);
        let whole = partial_md5(&mut Cursor::new(data.clone())).unwrap();
        let trickled = partial_md5(&mut Trickle(Cursor::new(data))).unwrap();
        assert_eq!(whole, trickled);
    }

    #[test]
    fn the_file_name_method_hashes_the_name_with_its_extension() {
        let got = file_name_md5(Path::new("books/moby-dick.epub")).unwrap();
        assert_eq!(got, md5_of(b"moby-dick.epub"));
        assert_eq!(got.to_hex().len(), 32);
        assert!(
            got.to_hex()
                .chars()
                .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
        );
        assert_eq!(file_name_md5(Path::new("")), None);
    }

    #[test]
    fn a_fingerprint_is_lowercase_hex_everywhere() {
        let f = md5_of(b"abc");
        assert_eq!(f.to_hex(), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(f.to_string(), f.to_hex());
        assert_eq!(format!("{f:?}"), format!("Fingerprint({})", f.to_hex()));
    }
}
