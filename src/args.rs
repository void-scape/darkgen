use std::collections::{HashMap, HashSet};

pub struct Args {
    pub lights: Vec<String>,
    pub upload: Option<String>,
    pub usage: bool,
    pub verbose: bool,
    pub report: bool,
    pub no_backup: bool,
}

pub fn usage(bin: &str) -> String {
    format!("[USAGE] {bin} [-h] [-v] [-r] [-nb] [-u DARK/BIAS] [LIGHT...]")
}

pub fn parse_args(args: &mut std::env::Args) -> Option<Args> {
    let mut lights = Vec::new();
    let mut upload = None;

    let mut flags = HashMap::new();
    flags.insert("-u", &mut upload);

    let mut switches = HashSet::new();
    switches.insert("-h");
    switches.insert("-v");
    switches.insert("-r");
    switches.insert("-nb");

    let mut usage = false;
    let mut verbose = false;
    let mut report = false;
    let mut no_backup = false;

    let mut started_lights = false;
    while let Some(arg) = args.next() {
        if let Some(target) = flags.get_mut(arg.as_str()) {
            if started_lights {
                println!("[ERROR] Expected light, got {arg}");
                return None;
            }

            let arg = args.next()?;
            if switches.contains(arg.as_str()) {
                println!("[ERROR] Expected argument, got {arg}");
                return None;
            }
            **target = Some(arg);
        } else if switches.contains(arg.as_str()) {
            if started_lights {
                println!("[ERROR] Expected light, got {arg}");
                return None;
            }

            match arg.as_str() {
                "-h" => {
                    usage = true;
                }
                "-v" => {
                    verbose = true;
                }
                "-r" => {
                    report = true;
                }
                "-nb" => {
                    no_backup = true;
                }
                _ => {
                    println!("[ERROR] Invalid switch {arg}");
                    return None;
                }
            }
        } else {
            started_lights = true;
            lights.push(arg);
        }
    }

    Some(Args {
        lights,
        upload,
        usage,
        verbose,
        report,
        no_backup,
    })
}
