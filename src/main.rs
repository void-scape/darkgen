#![feature(trim_prefix_suffix)]
#![allow(clippy::type_complexity)]
#![allow(clippy::too_many_arguments)]

use std::{path::Path, process::ExitCode};

mod args;
mod db;
mod metadata;

fn main() -> ExitCode {
    let db = db::db();

    let mut args = std::env::args();
    let bin = args.next().unwrap();
    let usage = args::usage(&bin);
    let Some(args) = args::parse_args(&mut args) else {
        println!("{usage}");
        return ExitCode::FAILURE;
    };

    if args.usage {
        println!("{usage}");
        return ExitCode::SUCCESS;
    }

    if args.upload.is_some()
        && !args.no_backup
        && let Err(e) = db::backup(&db)
    {
        println!("Failed to backup database: {e}");
        return ExitCode::FAILURE;
    }

    if let Some(upload) = &args.upload
        && let Err(e) = db::upload_files(&args, &db, Path::new(&upload))
    {
        println!("Failed to upload files: {e}");
        return ExitCode::FAILURE;
    }

    let hierarchy = match db::hierarchy(&db) {
        Ok(h) => h,
        Err(e) => {
            println!("Failed to parse database metadata: {e}");
            return ExitCode::FAILURE;
        }
    };

    if args.report && args.lights.is_empty() {
        db::table(&hierarchy);
    }

    if !args.lights.is_empty()
        && let Err(e) = db::match_lights(&hierarchy, &args)
    {
        println!("Failed to match lights: {e}");
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}
