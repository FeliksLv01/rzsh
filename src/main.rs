mod aliases;
mod doctor;
mod git;
mod highlight;
mod install;
mod prompt;
mod shell;
mod suggest;
mod upgrade;
use serde::Deserialize;
use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

#[derive(Deserialize, Debug, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "kebab-case")]
enum Module {
    Completion,
    Directories,
    History,
    KeyBindings,
    Shell,
    Git,
    Highlighting,
    Autosuggestions,
}

#[derive(Deserialize, Debug)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Config {
    modules: Vec<Module>,
    parallel_completion: bool,
    git_timeout_ms: u32,
    git_status: bool,
    untracked: bool,
    highlight_brackets: bool,
    highlight_max_len: usize,
    autosuggest_style: String,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            modules: vec![],
            parallel_completion: true,
            git_timeout_ms: 500,
            git_status: true,
            untracked: true,
            highlight_brackets: true,
            highlight_max_len: 4096,
            autosuggest_style: "fg=8".to_string(),
        }
    }
}

fn config() -> Result<Config, Box<dyn std::error::Error>> {
    let explicit = env::var_os("RZSH_CONFIG");
    let path = match &explicit {
        Some(file) => PathBuf::from(file),
        None => env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".config")
            })
            .join("rzsh.toml"),
    };
    match fs::read_to_string(path) {
        Ok(s) => Ok(toml::from_str(&s)?),
        Err(e) if e.kind() == io::ErrorKind::NotFound && explicit.is_none() => {
            Ok(Config::default())
        }
        Err(e) => Err(e.into()),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--version" | "-V") => println!("rzsh {}", env!("CARGO_PKG_VERSION")),
        None | Some("--help" | "-h") => println!(
            "rzsh install [default|minimal|full] | upgrade [--check] | uninstall [--purge] | doctor | init zsh | loader | prompt [STATUS] | timings | licenses"
        ),
        Some("licenses") => print!("{}", include_str!("../THIRD_PARTY_LICENSES.txt")),
        Some("install" | "uninstall") if args.len() <= 2 => install::run(&args)?,
        Some("upgrade") => match args.get(1).map(String::as_str) {
            None => upgrade::run(false)?,
            Some("--check") if args.len() == 2 => upgrade::run(true)?,
            _ => return Err("usage: rzsh upgrade [--check]".into()),
        },
        Some("doctor") => doctor::run()?,
        Some("git") if args.len() >= 2 => {
            let code = git::run(&args[1..])?;
            if code != 0 {
                std::process::exit(code);
            }
        }
        Some("highlight") => highlight::serve()?,
        Some("loader") => print!("{}", include_str!("loader.zsh")),
        Some("init") if args.get(1).map(String::as_str) == Some("zsh") => shell::init(&config()?)?,
        Some("stream") if (5..=6).contains(&args.len()) => {
            println!("{}", prompt::left(args[1] == "0", Path::new(&args[2])));
            io::stdout().flush()?;
            let tail = if args[3] == "true" {
                prompt::git(
                    args[4] == "true",
                    args.get(5).map(|s| s.parse()).transpose()?.unwrap_or(500),
                )
                .text
            } else {
                String::new()
            };
            writeln!(io::stdout().lock(), "{tail}").ok();
        }
        Some("timings") => {
            let c = config()?;
            if c.git_status {
                let git = prompt::git(c.untracked, c.git_timeout_ms.into());
                if let Some(t) = git.branch_time {
                    println!("discovery + HEAD: {:.3} ms", t.as_secs_f64() * 1000.);
                    println!(
                        "status + delivery: {:.3} ms",
                        git.elapsed.saturating_sub(t).as_secs_f64() * 1000.
                    );
                }
                println!(
                    "Git total: {:.3} ms{}",
                    git.elapsed.as_secs_f64() * 1000.,
                    if git.timed_out { " (timeout)" } else { "" }
                );
            } else {
                println!("Git disabled");
            }
        }
        Some("prompt") => {
            let c = config()?;
            print!(
                "{}",
                prompt::left(args.get(1).is_none_or(|s| s == "0"), &env::current_dir()?)
            );
            if c.git_status {
                print!("{}", prompt::git(c.untracked, c.git_timeout_ms.into()).text)
            }
        }
        _ => return Err("invalid arguments, try rzsh --help".into()),
    }
    Ok(())
}

#[test]
fn settings() {
    let config: Config = toml::from_str(
        "modules=['git','key-bindings']\nhighlight_brackets=false\nhighlight_max_len=8192",
    )
    .unwrap();
    assert_eq!(config.modules, vec![Module::Git, Module::KeyBindings]);
    assert!(!config.highlight_brackets);
    assert_eq!(config.highlight_max_len, 8192);
    assert!(toml::from_str::<Config>("modules=['unknown']").is_err());
    assert!(toml::from_str::<Config>("typo=true").is_err());
}
