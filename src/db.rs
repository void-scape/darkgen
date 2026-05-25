use crate::{args::Args, metadata};
use std::{
    collections::HashMap,
    io::{Error, Write},
    path::{Path, PathBuf},
};
use tar::Builder;

pub fn db() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap()).join(".darkgen")
}

pub fn backup(db: &Path) -> std::io::Result<()> {
    if !db.exists() {
        return Ok(());
    }

    let db_name = db
        .file_name()
        .expect("home name")
        .to_string_lossy()
        .to_string();
    let mut dst = PathBuf::from(db);
    dst.pop();
    let dst = dst.join(format!("{db_name}.bak.tar"));

    println!("[INFO] Backing up {db:?} into {dst:?}");
    let file = std::fs::File::create(dst)?;
    let mut a = Builder::new(file);
    a.append_dir_all("", db)?;
    a.finish()?;

    Ok(())
}

pub fn upload_files(args: &Args, db: &Path, upload: &Path) -> std::io::Result<()> {
    println!("[INFO] Uploading from {upload:?} to {db:?}");
    let mut scratch = [0; 4096];
    _ = std::fs::create_dir_all(db);

    fn upload_fits(args: &Args, db: &Path, path: &Path, scratch: &mut [u8]) -> std::io::Result<()> {
        if path.is_file() && path.extension().is_some_and(|ext| ext == "fits") {
            // NOTE: verify metadata before inserting
            let _metadata = metadata::parse_fits_metadata(path, scratch)?;
            let file_name = path
                .file_name()
                .ok_or_else(|| Error::other("invalid file name"))?;
            let mut dst = db.join(file_name);
            if std::fs::exists(&dst)? {
                let f1 = std::fs::read(&dst)?;
                let f2 = std::fs::read(path)?;
                if f1 == f2 {
                    println!("[INFO] Duplicate files, skipping {path:?} {dst:?}");
                    return Ok(());
                } else {
                    dst.pop();
                    dst = dst.join(format!(
                        "{}_{}",
                        file_name.to_string_lossy(),
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap()
                            .as_nanos()
                    ));
                }
            }
            std::fs::copy(path, &dst)?;
            if args.verbose {
                println!("[INFO] ... Copied {path:?} to {dst:?}");
            }
        }
        Ok(())
    }

    if upload.is_dir() {
        for path in std::fs::read_dir(upload)? {
            let path = path?.path();
            upload_fits(args, db, &path, &mut scratch)?;
        }
    } else if upload.is_file() && upload.extension().is_some_and(|ext| ext == "fits") {
        upload_fits(args, db, upload, &mut scratch)?;
    }
    Ok(())
}

pub type Hierarchy = HashMap<String, HashMap<(u64, usize), (f32, HashMap<i32, Vec<PathBuf>>)>>;

pub fn hierarchy(db: &Path) -> std::io::Result<Hierarchy> {
    let mut scratch = [0; 4096];
    let mut metadata = Vec::new();
    for path in std::fs::read_dir(db)? {
        let path = path?.path();
        if path.is_file() && path.extension().is_some_and(|ext| ext == "fits") {
            let meta = metadata::parse_fits_metadata(&path, &mut scratch)?;
            metadata.push((path, meta));
        }
    }

    let mut hierarchy: Hierarchy = HashMap::new();
    for (path, meta) in metadata.into_iter() {
        let exp_iso = hierarchy.entry(meta.camera).or_default();
        let (_, tmp) = exp_iso
            // TODO: Better way to ensure no conflicts... Do conflicts even matter?
            .entry(((meta.exp * 10_000.0).round() as u64, meta.iso))
            .or_insert_with(|| (meta.exp, HashMap::default()));
        let frames = tmp.entry(meta.tmp).or_default();
        frames.push(path);
    }

    Ok(hierarchy)
}

pub fn table(hierarchy: &Hierarchy) {
    for (camera, exp_iso) in hierarchy.iter() {
        let mut tmps = exp_iso
            .values()
            .flat_map(|(_, t)| t.keys().copied())
            .collect::<Vec<_>>();
        tmps.sort();
        tmps.dedup();

        println!("{camera}");
        print!("{:>16}", "");
        for tmp in tmps.iter() {
            print!("{tmp:>7}c");
        }
        println!();

        let mut rows = exp_iso.iter().collect::<Vec<_>>();
        rows.sort_by_key(|v| v.0);

        for ((_, iso), (exp, tmp)) in rows {
            print!("{exp:>7}s{iso:>7}i");
            for t in tmps.iter() {
                let n = tmp
                    .get(t)
                    .map_or(String::from("-"), |v| v.len().to_string());
                print!("{n:>8}");
            }
            println!();
        }
    }
}

pub fn match_lights(hierarchy: &Hierarchy, args: &Args) -> std::io::Result<()> {
    let mut scratch = [0; 4096];

    let mut camera = None;
    let mut exp = None;
    let mut iso = None;
    let mut min_tmp = i32::MAX;
    let mut max_tmp = i32::MIN;

    let mut handle_meta = |path: &Path| -> std::io::Result<()> {
        if args.verbose {
            println!("... {path:?}");
        }
        let meta = metadata::parse_fits_metadata(path, &mut scratch)?;
        match &camera {
            Some(camera) => {
                if camera != &meta.camera {
                    return Err(Error::other("conflicting camera"));
                }
            }
            None => camera = Some(meta.camera),
        }
        match exp {
            Some(exp) => {
                if exp != meta.exp {
                    return Err(Error::other("conflicting exposure"));
                }
            }
            None => exp = Some(meta.exp),
        }
        match iso {
            Some(iso) => {
                if iso != meta.iso {
                    return Err(Error::other("conflicting ISO"));
                }
            }
            None => iso = Some(meta.iso),
        }
        min_tmp = min_tmp.min(meta.tmp);
        max_tmp = max_tmp.max(meta.tmp);
        Ok(())
    };

    for light in args.lights.iter() {
        let path = Path::new(&light);
        if path.is_dir() {
            for path in std::fs::read_dir(path)? {
                let path = path?.path();
                handle_meta(&path)?;
            }
        } else {
            handle_meta(path)?;
        }
    }

    let camera = camera.unwrap();
    let exp = exp.unwrap();
    let iso = iso.unwrap();
    println!("[INFO] LIGHT: Camera={camera:?} {exp}exp {iso}iso {min_tmp}c..{max_tmp}c");
    table(hierarchy);

    let darks = query_match(
        hierarchy,
        &camera,
        exp,
        iso,
        min_tmp,
        max_tmp,
        "DARK",
        match_darks,
    )?;
    let biases = query_match(
        hierarchy,
        &camera,
        exp,
        iso,
        min_tmp,
        max_tmp,
        "BIAS",
        match_biases,
    )?;

    let cwd = std::env::current_dir()?;
    let out = cwd.join(format!(
        "calibration_{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let dark_dst = out.join("darks");
    let bias_dst = out.join("biases");
    _ = std::fs::create_dir_all(&dark_dst);
    _ = std::fs::create_dir_all(&bias_dst);

    for path in darks.iter() {
        let dst = dark_dst.join(path.file_name().unwrap());
        std::fs::copy(path, &dst)?;
        if args.verbose {
            println!("[INFO] ... Copied {path:?} to {dst:?}");
        }
    }
    for path in biases.iter() {
        let dst = bias_dst.join(path.file_name().unwrap());
        std::fs::copy(path, &dst)?;
        if args.verbose {
            println!("[INFO] ... Copied {path:?} to {dst:?}");
        }
    }

    Ok(())
}

fn query_match(
    hierarchy: &Hierarchy,
    camera: &str,
    exp: f32,
    iso: usize,
    mut min_tmp: i32,
    mut max_tmp: i32,
    kind: &str,
    matcher: fn(&Hierarchy, &str, f32, usize, i32, i32) -> std::io::Result<Vec<PathBuf>>,
) -> std::io::Result<Vec<PathBuf>> {
    loop {
        let frames = matcher(hierarchy, camera, exp, iso, min_tmp, max_tmp)?;
        println!(
            "[INFO] {kind}: Matched {} in {min_tmp}c..{max_tmp}c",
            frames.len()
        );
        print!("Expand temperature range by 3c? [y/N]: ");
        std::io::stdout().flush()?;

        let mut line = String::new();
        std::io::stdin().read_line(&mut line)?;
        match line.trim() {
            "y" | "Y" => {
                min_tmp -= 3;
                max_tmp += 3;
            }
            _ => return Ok(frames),
        }
    }
}

fn match_darks(
    hierarchy: &Hierarchy,
    camera: &str,
    exp: f32,
    iso: usize,
    min_tmp: i32,
    max_tmp: i32,
) -> std::io::Result<Vec<PathBuf>> {
    let mut darks = Vec::new();
    let exp_iso = hierarchy
        .get(camera)
        .ok_or_else(|| Error::other("No matching camera"))?;
    let (true_exp, tmps) = exp_iso
        .get(&((exp * 10_000.0).round() as u64, iso))
        .ok_or_else(|| Error::other("No matching exposure and ISO"))?;
    assert!((exp - true_exp).abs() < f32::EPSILON);
    for (tmp, frames) in tmps.iter() {
        if *tmp <= max_tmp && *tmp >= min_tmp {
            darks.extend(frames.iter().cloned());
        }
    }
    Ok(darks)
}

fn match_biases(
    hierarchy: &Hierarchy,
    camera: &str,
    _exp: f32,
    iso: usize,
    min_tmp: i32,
    max_tmp: i32,
) -> std::io::Result<Vec<PathBuf>> {
    let mut biases = Vec::new();
    let exp_iso = hierarchy
        .get(camera)
        .ok_or_else(|| Error::other("No matching camera"))?;
    let mut matching_iso = false;
    for ((_, biso), (true_exp, tmps)) in exp_iso.iter() {
        if *true_exp <= 0.1 && iso == *biso {
            matching_iso = true;
            for (tmp, frames) in tmps.iter() {
                if *tmp <= max_tmp && *tmp >= min_tmp {
                    biases.extend(frames.iter().cloned());
                }
            }
        }
    }
    if !matching_iso {
        return Err(Error::other("No matching bias ISO"));
    }
    Ok(biases)
}
