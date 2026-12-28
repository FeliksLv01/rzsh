use crate::{Config, prompt};
use std::{
    env, fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn base(var: &str, default: PathBuf) -> PathBuf {
    env::var_os(var)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or(default)
}

fn find_zsh() -> &'static str {
    for candidate in ["/bin/zsh", "/usr/bin/zsh"] {
        if Path::new(candidate).is_file() {
            return candidate;
        }
    }
    "zsh"
}

pub fn run() -> Result<()> {
    let home = base("HOME", PathBuf::new());
    let exe = env::current_exe()?;
    let zsh = find_zsh();
    let zsh_ver = Command::new(zsh)
        .arg("--version")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|| "unknown".to_string());

    println!(
        "rzsh {} ({}/{})",
        env!("CARGO_PKG_VERSION"),
        env::consts::OS,
        env::consts::ARCH
    );
    println!("binary: {}", exe.display());
    println!("zsh:    {zsh} ({zsh_ver})");

    let cfg_path = match env::var_os("RZSH_CONFIG") {
        Some(p) => PathBuf::from(p),
        None => base("XDG_CONFIG_HOME", home.join(".config")).join("rzsh.toml"),
    };
    let mut cfg = Config::default();
    match fs::read_to_string(&cfg_path) {
        Ok(text) => match toml::from_str::<Config>(&text) {
            Ok(parsed) => {
                println!(
                    "config: {} (ok, {} modules)",
                    cfg_path.display(),
                    parsed.modules.len()
                );
                cfg = parsed;
            }
            Err(err) => println!("config: {} (ERROR: {err})", cfg_path.display()),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            println!("config: {} (not found, using defaults)", cfg_path.display());
        }
        Err(err) => println!("config: {} (ERROR: {err})", cfg_path.display()),
    }

    let rc = base("ZDOTDIR", home.clone()).join(".zshrc");
    match fs::read_to_string(&rc) {
        Ok(text) => {
            let has_rzsh = text.contains("/rzsh/loader.zsh") || text.contains("rzsh init zsh");
            let mut conflicts = Vec::new();
            for line in text.lines().map(str::trim) {
                if line.starts_with('#') || line.is_empty() {
                    continue;
                }
                for (needle, label) in [
                    ("oh-my-zsh.sh", "oh-my-zsh"),
                    ("starship init", "starship"),
                    (
                        "zsh-syntax-highlighting",
                        "external zsh-syntax-highlighting",
                    ),
                    ("zsh-autosuggestions", "external zsh-autosuggestions"),
                ] {
                    if line.contains(needle) && !conflicts.contains(&label) {
                        conflicts.push(label);
                    }
                }
            }
            if has_rzsh && conflicts.is_empty() {
                println!("zshrc:  {} (ok)", rc.display());
            } else {
                println!(
                    "zshrc:  {} (rzsh={}, conflicts={})",
                    rc.display(),
                    if has_rzsh { "enabled" } else { "missing" },
                    if conflicts.is_empty() {
                        "none".to_string()
                    } else {
                        conflicts.join(", ")
                    }
                );
            }
        }
        Err(_) => println!("zshrc:  {} (not found)", rc.display()),
    }

    let cache = base("XDG_CACHE_HOME", home.join(".cache")).join("rzsh");
    match fs::metadata(&cache) {
        Ok(meta) => {
            let mode = meta.permissions().mode() & 0o777;
            let count = fs::read_dir(&cache).map(|it| it.count()).unwrap_or(0);
            let perm_ok = (mode & 0o022) == 0;
            println!(
                "cache:  {} ({} files, mode {:03o}{})",
                cache.display(),
                count,
                mode,
                if perm_ok {
                    ""
                } else {
                    ", WARN: group/other writable"
                }
            );
        }
        Err(_) => println!("cache:  {} (not initialized yet)", cache.display()),
    }

    if cfg.git_status {
        let git = prompt::git(cfg.untracked, cfg.git_timeout_ms.into());
        println!(
            "git:    {:.2} ms{}",
            git.elapsed.as_secs_f64() * 1000.0,
            if git.timed_out { " (timeout)" } else { "" }
        );
    } else {
        println!("git:    disabled");
    }
    Ok(())
}
