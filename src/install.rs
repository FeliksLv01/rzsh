use std::{
    env, fs,
    io::Write,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};
use tempfile::NamedTempFile;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const ENTRY: &str = r#"# >>> rzsh >>>
[[ :$PATH: == *":$HOME/.local/bin:"* ]] || path=("$HOME/.local/bin" $path)
source "$HOME/.local/share/rzsh/loader.zsh"
# <<< rzsh <<<
"#;
const LEGACY: &str = "# rzsh\nsource \"$HOME/.local/share/rzsh/loader.zsh\"\n";

fn zsh_bin() -> &'static str {
    for candidate in ["/bin/zsh", "/usr/bin/zsh"] {
        if Path::new(candidate).is_file() {
            return candidate;
        }
    }
    "zsh"
}

fn stage(path: &Path, data: &[u8], mode: u32) -> Result<NamedTempFile> {
    let dir = path.parent().ok_or("invalid path")?;
    fs::create_dir_all(dir)?;
    let mut file = NamedTempFile::new_in(dir)?;
    file.write_all(data)?;
    file.as_file()
        .set_permissions(fs::Permissions::from_mode(mode))?;
    Ok(file)
}
fn remove(path: &Path) -> Result<()> {
    if path.try_exists()? {
        fs::remove_file(path)?;
    }
    Ok(())
}
fn base(var: &str, default: PathBuf) -> Result<PathBuf> {
    let dir = env::var_os(var)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or(default);
    if !dir.is_absolute() {
        return Err(format!("{var} must be absolute").into());
    }
    Ok(dir)
}
pub fn run(args: &[String]) -> Result<()> {
    let home = base("HOME", PathBuf::new())?;
    if home == Path::new("/") {
        return Err("invalid HOME".into());
    }
    let uninstall = args[0] == "uninstall";
    let option = args.get(1).map(String::as_str);
    let preset = match (uninstall, option) {
        (false, None | Some("default")) => include_str!("../examples/default.toml"),
        (false, Some("minimal")) => include_str!("../examples/minimal.toml"),
        (false, Some("full")) => include_str!("../examples/full.toml"),
        (true, None | Some("--purge")) => "",
        _ => return Err("invalid option, try rzsh --help".into()),
    };
    let bin = home.join(".local/bin/rzsh");
    let loader = home.join(".local/share/rzsh/loader.zsh");
    let config = base("XDG_CONFIG_HOME", home.join(".config"))?.join("rzsh.toml");
    let cache = base("XDG_CACHE_HOME", home.join(".cache"))?.join("rzsh");
    let mut rc = base("ZDOTDIR", home.clone())?.join(".zshrc");
    if rc.is_symlink() {
        rc = rc.canonicalize()?;
    }
    for (path, marker) in [
        (&bin, "# Only Zsh owns the line editor"),
        (&loader, "# Source this file from .zshrc."),
    ] {
        if path.is_symlink()
            || (path.try_exists()?
                && !fs::read(path)?
                    .windows(marker.len())
                    .any(|b| b == marker.as_bytes()))
        {
            return Err(format!("unmanaged file {}", path.display()).into());
        }
    }
    let old = if rc.try_exists()? {
        fs::read_to_string(&rc)?
    } else {
        String::new()
    };
    let stripped = old.replacen(ENTRY, "", 1).replacen(LEGACY, "", 1);
    if ["# >>> rzsh >>>", "# <<< rzsh <<<", "/rzsh/loader.zsh"]
        .iter()
        .any(|m| stripped.contains(m))
    {
        return Err("customized rzsh entry, preserve it and resolve manually".into());
    }
    if !uninstall
        && stripped.lines().map(str::trim).any(|l| {
            !l.starts_with('#')
                && (l.contains("oh-my-zsh.sh")
                    || l.contains("starship init")
                    || l.contains("rzsh init zsh"))
        })
    {
        return Err("disable the existing prompt in .zshrc first".into());
    }
    let new = if uninstall {
        stripped
    } else if old.contains(ENTRY) || old.contains(LEGACY) {
        old.clone()
    } else {
        format!("{ENTRY}{old}")
    };
    let edit = if old != new {
        let mode = rc
            .metadata()
            .map(|m| m.permissions().mode() & 0o777)
            .unwrap_or(0o600);
        let file = stage(&rc, new.as_bytes(), mode)?;
        if !Command::new(zsh_bin())
            .arg("-dfn")
            .arg(file.path())
            .status()?
            .success()
        {
            return Err("invalid .zshrc".into());
        }
        if rc.exists() {
            let (_, backup) = stage(&rc, old.as_bytes(), 0o600)?.keep()?;
            let named = backup.with_file_name(format!(
                ".zshrc.before-rzsh-{}",
                backup.file_name().unwrap().to_string_lossy()
            ));
            fs::rename(backup, &named)?;
            println!("Backup {}", named.display());
        }
        Some(file)
    } else {
        None
    };
    if !uninstall {
        if config.try_exists()? {
            let _: crate::Config = toml::from_str(&fs::read_to_string(&config)?)?;
        } else {
            stage(&config, preset.as_bytes(), 0o600)?.persist_noclobber(&config)?;
        }
        let binary = stage(&bin, &fs::read(env::current_exe()?)?, 0o755)?;
        let script = stage(&loader, include_bytes!("loader.zsh"), 0o600)?;
        binary.persist(&bin)?;
        script.persist(&loader)?;
    }
    if let Some(edit) = edit {
        edit.persist(&rc)?;
    }
    if uninstall {
        remove(&loader)?;
        remove(&bin)?;
        if cache.is_dir() && !cache.is_symlink() {
            for entry in fs::read_dir(&cache)? {
                let path = entry?.path();
                let name = path.file_name().unwrap().to_string_lossy();
                if path.is_file()
                    && (matches!(&*name, "git-version" | "init.lock")
                        || (name.starts_with("start-")
                            && (name.ends_with(".zsh") || name.ends_with(".zsh.zwc")))
                        || name.starts_with("completions-")
                        || (name.starts_with("completion-v2-") && name.ends_with(".zwc")))
                {
                    remove(&path)?;
                }
            }
            let _ = fs::remove_dir(cache);
        }
        if option == Some("--purge") {
            remove(&config)?;
        }
        println!("Removed rzsh. Open a new terminal.");
    } else {
        println!("Installed {}. Open a new terminal.", bin.display());
    }
    Ok(())
}
