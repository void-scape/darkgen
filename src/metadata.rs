use std::{io::Read, path::Path};

#[derive(Debug)]
pub struct Metadata {
    pub camera: String,
    pub exp: f32,
    pub iso: usize,
    pub tmp: i32,
}

pub fn parse_fits_metadata<P: AsRef<Path> + std::fmt::Debug>(
    path: P,
    buf: &mut [u8],
) -> std::io::Result<Metadata> {
    parse_fits(path, buf).ok_or_else(|| std::io::Error::other("invalid/partial FITS header"))
}

pub fn parse_fits<P: AsRef<Path> + std::fmt::Debug>(path: P, buf: &mut [u8]) -> Option<Metadata> {
    fn extract_field<'a>(buf: &'a [u8], start: usize, field: &[u8]) -> Option<&'a str> {
        if buf.len() <= start + field.len() {
            return None;
        }
        if &buf[start..start + field.len()] == field {
            let start = start + buf[start..].iter().position(|b| *b == b'=')? + 1;
            let end = buf[start..].iter().position(|b| *b == b'/')?;
            Some(str::from_utf8(&buf[start..start + end]).ok()?.trim())
        } else {
            None
        }
    }

    let mut fits = std::fs::File::open(&path).unwrap();
    let read = fits.read(buf).unwrap();

    let magic = b"SIMPLE  =                    T";
    assert_eq!(&buf[..magic.len()], magic);
    assert!(&buf[..read].windows(3).any(|w| w == b"END"));

    let mut fields = [
        (None, b"INSTRUM"),
        (None, b"ISOSPEE"),
        (None, b"EXPTIME"),
        (None, b"CCD-TEM"),
    ];
    for index in 0..buf.len() {
        for (field, ident) in fields.iter_mut() {
            if field.is_none() {
                *field = extract_field(buf, index, *ident);
                if field.is_some() {
                    break;
                }
            }
        }
    }

    let camera = fields[0].0?;
    let iso = fields[1].0?.parse::<f32>().ok()?;
    let tmp = fields[3].0?.parse::<f32>().ok()?;
    // TODO: this isn't robust
    assert_eq!(iso.fract(), 0.0);
    assert!(iso > 0.0);
    assert_eq!(tmp.fract(), 0.0);
    Some(Metadata {
        camera: camera[1..camera.len() - 1].to_string(),
        exp: fields[2].0?.parse::<f32>().ok()?,
        iso: iso as usize,
        tmp: tmp as i32,
    })
}
