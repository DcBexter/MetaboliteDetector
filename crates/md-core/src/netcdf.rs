//! Reads NetCDF-3 files (classic `CDF\x01` and 64-bit offset `CDF\x02`) held in memory. `netcdf3` only
//! writes: its reader seeks for every value of a record variable, allocates what a header claims, and
//! parses a long header again for every KiB. Here every count and offset is untrusted: nothing is
//! allocated before the bytes it stands for are known to be in the file.

use std::cell::Cell;

use crate::andi::AndiError;

const CUT_OFF: AndiError = AndiError::Damaged("the file is cut off");
const OVERLAP: AndiError = AndiError::Damaged("its variables overlap");
const BAD_HEADER: AndiError = AndiError::Damaged("invalid header");
/// List tags of the header; an absent list is tag 0 and count 0.
const DIMENSIONS: u32 = 10;
const VARIABLES: u32 = 11;
const ATTRIBUTES: u32 = 12;
/// Number of records of a file whose writer did not know it: it follows from the file size.
const STREAMING: u32 = u32::MAX;

struct Var<'a> {
    name: &'a [u8],
    /// NetCDF type: 1 byte, 2 char, 3 short, 4 int, 5 float, 6 double.
    kind: u32,
    /// First number of the attribute `scale_factor`, 1 without one.
    scale: f64,
    begin: usize,
    /// Bytes without padding: of one record for a record variable, else of all values.
    bytes: usize,
    is_record: bool,
}

pub(crate) struct File<'a> {
    data: &'a [u8],
    vars: Vec<Var<'a>>,
    records: usize,
    /// Distance between two records.
    record_bytes: usize,
    /// Bytes of the file no variable was read from yet.
    unread: Cell<usize>,
}

fn type_size(kind: u32) -> Result<usize, AndiError> {
    match kind {
        1 | 2 => Ok(1),
        3 => Ok(2),
        4 | 5 => Ok(4),
        6 => Ok(8),
        _ => Err(BAD_HEADER),
    }
}

/// Header fields: big endian, names and attribute values padded to 4 bytes.
struct Header<'a>(&'a [u8]);

impl<'a> Header<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], AndiError> {
        let (head, rest) = self.0.split_at_checked(n).ok_or(CUT_OFF)?;
        self.0 = rest;
        Ok(head)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], AndiError> {
        let (head, rest) = self.0.split_first_chunk().ok_or(CUT_OFF)?;
        self.0 = rest;
        Ok(*head)
    }

    fn u32(&mut self) -> Result<u32, AndiError> {
        self.array().map(u32::from_be_bytes)
    }

    /// `count` values of `size` bytes, without their padding.
    fn padded(&mut self, count: u32, size: usize) -> Result<&'a [u8], AndiError> {
        let bytes = (count as usize).checked_mul(size).ok_or(CUT_OFF)?;
        let padded = bytes.checked_next_multiple_of(4).ok_or(CUT_OFF)?;
        Ok(&self.take(padded)?[..bytes])
    }

    fn name(&mut self) -> Result<&'a [u8], AndiError> {
        let n = self.u32()?;
        self.padded(n, 1)
    }

    /// Number of entries of the list `tag`. Each entry takes bytes, so a wrong number ends at the
    /// end of the data.
    fn list(&mut self, tag: u32) -> Result<u32, AndiError> {
        match (self.u32()?, self.u32()?) {
            (0, 0) => Ok(0),
            (t, n) if t == tag => Ok(n),
            _ => Err(BAD_HEADER),
        }
    }

    /// Skips a list of attributes; the first number of `scale_factor`, else 1.
    fn scale_factor(&mut self) -> Result<f64, AndiError> {
        let mut scale = None;
        for _ in 0..self.list(ATTRIBUTES)? {
            let name = self.name()?;
            let kind = self.u32()?;
            let n = self.u32()?;
            let v = self.padded(n, type_size(kind)?)?;
            if name == b"scale_factor" && scale.is_none() {
                scale = match kind {
                    3 => v.first_chunk().map(|b| f64::from(i16::from_be_bytes(*b))),
                    4 => v.first_chunk().map(|b| f64::from(i32::from_be_bytes(*b))),
                    5 => v.first_chunk().map(|b| f64::from(f32::from_be_bytes(*b))),
                    6 => v.first_chunk().map(|b| f64::from_be_bytes(*b)),
                    _ => None,
                };
            }
        }
        Ok(scale.unwrap_or(1.0))
    }

    /// One entry of the variable list; `dims` are the dimension sizes, 0 for the record dimension.
    fn var(&mut self, dims: &[usize], wide: bool) -> Result<Var<'a>, AndiError> {
        let name = self.name()?;
        let n = self.u32()?;
        let ids = self.padded(n, 4)?.as_chunks().0;
        let shape = (ids.iter())
            .map(|id| dims.get(u32::from_be_bytes(*id) as usize).copied())
            .collect::<Option<Vec<usize>>>()
            .ok_or(BAD_HEADER)?;
        let scale = self.scale_factor()?;
        let kind = self.u32()?;
        // The stored size is not used: it follows from the dimensions, and it overflows for large ones.
        self.u32()?;
        let begin = match wide {
            true => u64::from_be_bytes(self.array()?),
            false => u64::from(self.u32()?),
        };
        let is_record = shape.first() == Some(&0);
        let mut bytes = type_size(kind)?;
        for size in &shape[usize::from(is_record)..] {
            if *size == 0 {
                return Err(BAD_HEADER);
            }
            bytes = bytes.checked_mul(*size).ok_or(CUT_OFF)?;
        }
        Ok(Var {
            name,
            kind,
            scale,
            begin: usize::try_from(begin).map_err(|_| CUT_OFF)?,
            bytes,
            is_record,
        })
    }
}

impl<'a> File<'a> {
    pub(crate) fn parse(data: &'a [u8]) -> Result<Self, AndiError> {
        let (wide, rest) = match data {
            [b'C', b'D', b'F', 1, rest @ ..] => (false, rest),
            [b'C', b'D', b'F', 2, rest @ ..] => (true, rest),
            // CDF-5 and NetCDF-4 (an HDF5 file).
            [b'C', b'D', b'F', ..] | [0x89, b'H', b'D', b'F', ..] => {
                return Err(AndiError::Version);
            }
            _ => return Err(AndiError::NotNetcdf),
        };
        let mut h = Header(rest);
        let records = h.u32()?;
        // Size 0 marks the record dimension.
        let mut dims = Vec::new();
        for _ in 0..h.list(DIMENSIONS)? {
            h.name()?;
            dims.push(h.u32()? as usize);
        }
        h.scale_factor()?;
        let mut vars = Vec::new();
        for _ in 0..h.list(VARIABLES)? {
            vars.push(h.var(&dims, wide)?);
        }
        let of_records = || vars.iter().filter(|v| v.is_record);
        let record_bytes = match of_records().count() {
            // The records of a single variable follow each other without padding.
            1 => of_records().map(|v| v.bytes).sum(),
            _ => (of_records())
                .try_fold(0usize, |sum, v| {
                    sum.checked_add(v.bytes.checked_next_multiple_of(4)?)
                })
                .ok_or(CUT_OFF)?,
        };
        let records = match (records, of_records().map(|v| v.begin).min()) {
            (_, None) => 0,
            (STREAMING, Some(begin)) => {
                let all = data.len().checked_sub(begin).ok_or(CUT_OFF)?;
                if all % record_bytes != 0 {
                    return Err(CUT_OFF);
                }
                all / record_bytes
            }
            (n, _) => n as usize,
        };
        Ok(Self {
            data,
            vars,
            records,
            record_bytes,
            unread: Cell::new(data.len()),
        })
    }

    /// Every value of the variable `name` through `to`, which also gets its `scale_factor`.
    pub(crate) fn values<T>(
        &self,
        name: &'static str,
        to: impl Fn(f64, f64) -> T,
    ) -> Result<Vec<T>, AndiError> {
        let v = (self.vars.iter())
            .find(|v| v.name == name.as_bytes())
            .ok_or(AndiError::MissingVariable(name))?;
        let s = v.scale;
        match v.kind {
            1 => self.decode(v, |b| to(f64::from(i8::from_be_bytes(b)), s)),
            2 => self.decode(v, |b| to(f64::from(u8::from_be_bytes(b)), s)),
            3 => self.decode(v, |b| to(f64::from(i16::from_be_bytes(b)), s)),
            4 => self.decode(v, |b| to(f64::from(i32::from_be_bytes(b)), s)),
            5 => self.decode(v, |b| to(f64::from(f32::from_be_bytes(b)), s)),
            _ => self.decode(v, |b| to(f64::from_be_bytes(b), s)),
        }
    }

    fn decode<const N: usize, T>(
        &self,
        v: &Var,
        value: impl Fn([u8; N]) -> T,
    ) -> Result<Vec<T>, AndiError> {
        let (records, stride) = match v.is_record {
            true => (self.records, self.record_bytes),
            false => (1, v.bytes),
        };
        let Some(before_last) = records.checked_sub(1) else {
            return Ok(Vec::new());
        };
        // The padding behind the last value may be missing.
        let span = (before_last.checked_mul(stride))
            .and_then(|n| n.checked_add(v.bytes))
            .and_then(|n| self.data.get(v.begin..)?.get(..n))
            .ok_or(CUT_OFF)?;
        // Variables lie side by side in a valid file. If all of them name the same bytes, a small file
        // would take many times its size in memory.
        let unread = (self.unread.get().checked_sub(records * v.bytes)).ok_or(OVERLAP)?;
        self.unread.set(unread);
        if v.bytes == N {
            // One value per record, as in every ANDI-MS file with records.
            let first = |r: &[u8]| std::array::from_fn(|i| r[i]);
            return Ok(span.chunks(stride).map(|r| value(first(r))).collect());
        }
        let mut out = Vec::with_capacity(records * (v.bytes / N));
        for r in span.chunks(stride) {
            out.extend(r[..v.bytes].as_chunks().0.iter().map(|b| value(*b)));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use netcdf3::{DataSet, DataVector, FileReader, FileWriter, Version};

    /// A classic file: dimension sizes, then (name, dimension ids, type, offset in `body`).
    fn cdf(records: u32, dims: &[u32], vars: &[(&str, &[u32], u32, u32)], body: &[u8]) -> Vec<u8> {
        let head = |body_at: u32| {
            let mut b = b"CDF\x01".to_vec();
            let put = |b: &mut Vec<u8>, v: &[u32]| b.extend(v.iter().flat_map(|x| x.to_be_bytes()));
            let name = |b: &mut Vec<u8>, n: &str| {
                put(b, &[n.len() as u32]);
                b.extend(n.bytes());
                b.resize(b.len().next_multiple_of(4), 0);
            };
            put(&mut b, &[records, DIMENSIONS, dims.len() as u32]);
            for size in dims {
                name(&mut b, "d");
                put(&mut b, &[*size]);
            }
            put(&mut b, &[0, 0, VARIABLES, vars.len() as u32]);
            for (n, ids, kind, at) in vars {
                name(&mut b, n);
                put(&mut b, &[ids.len() as u32]);
                put(&mut b, ids);
                put(&mut b, &[0, 0, *kind, 0, body_at + at]);
            }
            b
        };
        let mut b = head(head(0).len() as u32);
        b.extend(body);
        b
    }

    fn all(bytes: &[u8], name: &'static str) -> Result<Vec<f64>, AndiError> {
        File::parse(bytes)?.values(name, |x, scale| x * scale)
    }

    /// Every type as fixed and as record variable, one and several values per record, both file
    /// versions: the same values as the reader of `netcdf3`.
    #[test]
    fn reads_what_netcdf3_reads() {
        const NAMES: [&str; 7] = ["i8", "u8", "i16", "i32", "f32", "f64", "fixed"];
        let mut ds = DataSet::new();
        ds.set_unlimited_dim("record", 3).unwrap();
        ds.add_fixed_dim("three", 3).unwrap();
        ds.add_fixed_dim("two", 2).unwrap();
        ds.add_var_i8("i8", &["record"]).unwrap();
        ds.add_var_u8("u8", &["record", "three"]).unwrap();
        ds.add_var_i16("i16", &["record"]).unwrap();
        ds.add_var_i32("i32", &["record"]).unwrap();
        ds.add_var_f32("f32", &["record", "three"]).unwrap();
        ds.add_var_f64("f64", &["record"]).unwrap();
        ds.add_var_i16("fixed", &["three", "two"]).unwrap();
        ds.add_var_attr_string("i16", "units", "Da").unwrap();
        ds.add_var_attr_f64("i16", "scale_factor", vec![0.05])
            .unwrap();
        ds.add_global_attr_string("title", "a run").unwrap();
        for version in [Version::Classic, Version::Offset64Bit] {
            let path = std::env::temp_dir()
                .join(format!("md-core-nc-{}-{version:?}.cdf", std::process::id()));
            let mut w = FileWriter::create_new(&path).unwrap();
            w.set_def(&ds, version, 0).unwrap();
            w.write_var_i8("i8", &[-1, 2, -3]).unwrap();
            w.write_var_u8("u8", &[1, 2, 3, 4, 5, 6, 7, 8, 255])
                .unwrap();
            w.write_var_i16("i16", &[-1000, 1469, i16::MAX]).unwrap();
            w.write_var_i32("i32", &[i32::MIN, 7, i32::MAX]).unwrap();
            let f = [0.1, -2.5, 1e30, 4.0, 5.0, 6.0, 7.0, 8.0, 9.5];
            w.write_var_f32("f32", &f).unwrap();
            w.write_var_f64("f64", &[1e-300, 2.0, -3.25]).unwrap();
            w.write_var_i16("fixed", &[1, 2, 3, 4, 5, 6]).unwrap();
            w.close().unwrap();
            let mut bytes = std::fs::read(&path).unwrap();
            let mut old = FileReader::open(&path).unwrap();
            let expected: Vec<Vec<f64>> = NAMES
                .iter()
                .map(|name| match old.read_var(name).unwrap() {
                    DataVector::I8(v) => v.into_iter().map(f64::from).collect(),
                    DataVector::U8(v) => v.into_iter().map(f64::from).collect(),
                    DataVector::I16(v) => v.into_iter().map(f64::from).collect(),
                    DataVector::I32(v) => v.into_iter().map(f64::from).collect(),
                    DataVector::F32(v) => v.into_iter().map(f64::from).collect(),
                    DataVector::F64(v) => v,
                })
                .collect();
            drop(old);
            std::fs::remove_file(&path).ok();
            // Once with the number of records in the header, once from the file size.
            for _ in 0..2 {
                let file = File::parse(&bytes).unwrap();
                for (name, want) in NAMES.iter().zip(&expected) {
                    assert_eq!(file.values(name, |x, _| x).unwrap(), *want, "{name}");
                }
                let scaled = file.values("i16", |x, scale| x * scale).unwrap();
                assert_eq!(scaled[1], 1469.0 * 0.05);
                bytes[4..8].copy_from_slice(&STREAMING.to_be_bytes());
            }
        }
    }

    #[test]
    fn a_single_record_variable_has_no_padding() {
        let body = [0, 1, 0, 2, 0, 3];
        let vars: [(&str, &[u32], u32, u32); 1] = [("m", &[0], 3, 0)];
        for records in [3, STREAMING] {
            assert_eq!(
                all(&cdf(records, &[0], &vars, &body), "m").unwrap(),
                [1.0, 2.0, 3.0]
            );
        }
        // A second one: every record takes 2 + 2 + 4 bytes, the last padding may be missing.
        let vars: [(&str, &[u32], u32, u32); 2] = [("i", &[0], 4, 0), ("m", &[0], 3, 4)];
        let body = [0, 0, 0, 9, 0, 1, 0, 0, 0, 0, 0, 8, 0, 2];
        let b = cdf(2, &[0], &vars, &body);
        assert_eq!(all(&b, "i").unwrap(), [9.0, 8.0]);
        assert_eq!(all(&b, "m").unwrap(), [1.0, 2.0]);
    }

    #[test]
    fn damaged_files_are_errors() {
        let vars: [(&str, &[u32], u32, u32); 2] = [("t", &[1], 6, 0), ("m", &[0], 4, 8)];
        let good = cdf(1, &[0, 1], &vars, &[0; 12]);
        assert_eq!(all(&good, "m").unwrap(), [0.0]);
        for len in 0..good.len() {
            assert!(all(&good[..len], "m").is_err(), "cut at {len}");
        }
        let cut = |b: &[u8]| matches!(all(b, "m"), Err(AndiError::Damaged("the file is cut off")));
        // 2^31 - 1 dimensions: `netcdf3` asked for 64 GiB.
        let mut b = b"CDF\x01".to_vec();
        for v in [0, DIMENSIONS, 0x7fff_ffff] {
            b.extend(v.to_be_bytes());
        }
        assert!(cut(&b));
        // An attribute longer than the file: `netcdf3` parsed it again for every KiB.
        b.truncate(8);
        for v in [0, 0, ATTRIBUTES, 1, 0, 2, 0x7fff_fff0] {
            b.extend(u32::to_be_bytes(v));
        }
        b.resize(1 << 20, b'a');
        assert!(cut(&b));
        // Records and sizes that no file can hold, also when their product overflows.
        let many: [(&str, &[u32], u32, u32); 1] = [("m", &[1, 1, 1], 6, 0)];
        assert!(cut(&cdf(0, &[0, u32::MAX], &many, &[])));
        let one: [(&str, &[u32], u32, u32); 1] = [("m", &[0], 4, 0)];
        assert!(cut(&cdf(0x7fff_ffff, &[0], &one, &[0; 8])));
        assert!(cut(&cdf(STREAMING, &[0], &one, &[0; 7])));
        // Unknown dimension, unknown type, record dimension in second place.
        for (dims, kind) in [(&[2][..], 4), (&[1], 9), (&[1, 0], 4)] {
            let b = cdf(0, &[0, 1], &[("m", dims, kind, 0)], &[0; 8]);
            let e = all(&b, "m");
            assert!(matches!(e, Err(AndiError::Damaged("invalid header"))));
        }
    }

    #[test]
    fn variables_on_the_same_bytes_are_refused() {
        let body = [7; 1000];
        let vars: [(&str, &[u32], u32, u32); 2] = [("t", &[0], 1, 0), ("m", &[0], 1, 0)];
        let bytes = cdf(0, &[1000], &vars, &body);
        let file = File::parse(&bytes).unwrap();
        assert_eq!(file.values("t", |x, _| x).unwrap(), [7.0; 1000]);
        let again = file.values("m", |x, _| x).unwrap_err().to_string();
        assert_eq!(again, "damaged NetCDF file: its variables overlap");

        // The same with one value per record: the file holds two such columns, not three.
        let vars: [(&str, &[u32], u32, u32); 2] = [("t", &[0], 6, 0), ("m", &[0], 6, 0)];
        let bytes = cdf(100, &[0], &vars, &[0; 1600]);
        let file = File::parse(&bytes).unwrap();
        for _ in 0..2 {
            assert_eq!(file.values("t", |x, _| x).unwrap(), [0.0; 100]);
        }
        let again = file.values("m", |x, _| x).unwrap_err().to_string();
        assert_eq!(again, "damaged NetCDF file: its variables overlap");
    }

    #[test]
    fn other_formats_are_named() {
        assert!(matches!(all(b"", "m"), Err(AndiError::NotNetcdf)));
        assert!(matches!(all(b"NAME: x", "m"), Err(AndiError::NotNetcdf)));
        for start in [&b"CDF\x05"[..], b"\x89HDF\r\n\x1a\n"] {
            assert!(matches!(all(start, "m"), Err(AndiError::Version)));
        }
        let empty = cdf(0, &[], &[], &[]);
        assert!(matches!(
            all(&empty, "m"),
            Err(AndiError::MissingVariable("m"))
        ));
    }
}
