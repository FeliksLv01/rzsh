use crate::{Config, Module, aliases};
use std::{
    env,
    io::{self, Write},
    process::Command,
};

fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn alias(out: &mut impl Write, name: &str, value: &str) -> io::Result<()> {
    writeln!(out, "alias -- {}", quote(&format!("{name}={value}")))
}

fn git(out: &mut impl Write) -> io::Result<()> {
    writeln!(out, "{}", include_str!("zsh/git.zsh"))?;
    let version = Command::new("git")
        .arg("--version")
        .output()
        .ok()
        .and_then(|output| {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let mut parts = stdout.split_whitespace().nth(2)?.split('.');
            Some((
                parts.next()?.parse::<u32>().ok()?,
                parts.next()?.parse::<u32>().ok()?,
            ))
        })
        .unwrap_or_default();
    for &(name, command) in aliases::GIT {
        let command = match name {
            "gfa" if version < (2, 8) => "git fetch --all --tags --prune",
            "gsta" if version < (2, 13) => "git stash save",
            "gpf" | "gpsupf" if version < (2, 30) => {
                command.trim_end_matches(" --force-if-includes")
            }
            _ => command,
        };
        alias(out, name, command)?;
    }
    Ok(())
}

fn directories(out: &mut impl Write) -> io::Result<()> {
    writeln!(
        out,
        "setopt auto_cd auto_pushd pushd_ignore_dups pushdminus"
    )?;
    for depth in 2..=5 {
        writeln!(
            out,
            "alias -g {}={}",
            ".".repeat(depth + 1),
            vec![".."; depth].join("/")
        )?;
    }
    for index in 1..=9 {
        alias(out, &index.to_string(), &format!("cd -{index}"))?;
    }
    for (key, cmd) in [
        ("-", "cd -"),
        ("md", "mkdir -p"),
        ("rd", "rmdir"),
        ("l", "ls -lah"),
        ("lsa", "ls -lah"),
        ("ll", "ls -lh"),
        ("la", "ls -lAh"),
    ] {
        alias(out, key, cmd)?;
    }
    writeln!(
        out,
        r#"d() {{ if (( $# )); then dirs "$@"; else dirs -v | head -n 10; fi }}"#
    )
}

fn keys(out: &mut impl Write) -> io::Result<()> {
    writeln!(out, "{}\nbindkey -e", include_str!("zsh/keys.zsh"))?;
    for widget in [
        "up-line-or-beginning-search",
        "down-line-or-beginning-search",
        "edit-command-line",
    ] {
        writeln!(out, "autoload -Uz {widget}\nzle -N {widget}")?;
    }
    for map in ["emacs", "viins", "vicmd"] {
        for (code, action) in [
            ("kpp", "up-line-or-history"),
            ("knp", "down-line-or-history"),
            ("kcuu1", "up-line-or-beginning-search"),
            ("kcud1", "down-line-or-beginning-search"),
            ("khome", "beginning-of-line"),
            ("kend", "end-of-line"),
            ("kcbt", "reverse-menu-complete"),
            ("kdch1", "delete-char"),
        ] {
            writeln!(
                out,
                r#"[[ -z "$terminfo[{code}]" ]] || bindkey -M {map} "$terminfo[{code}]" {action}"#
            )?;
        }
        for (code, action) in [
            ("^[[A", "up-line-or-beginning-search"),
            ("^[[B", "down-line-or-beginning-search"),
            ("^?", "backward-delete-char"),
            ("^[[3;5~", "kill-word"),
            ("^[[1;5C", "forward-word"),
            ("^[[1;5D", "backward-word"),
        ] {
            writeln!(out, "bindkey -M {map} '{code}' {action}")?;
        }
        writeln!(
            out,
            r#"[[ -n "$terminfo[kdch1]" ]] || bindkey -M {map} '^[[3~' delete-char '^[3;5~' delete-char"#
        )?;
    }
    for (code, action) in [
        (r"\ew", "kill-region"),
        ("^r", "history-incremental-search-backward"),
        (" ", "magic-space"),
        (r"\C-x\C-e", "edit-command-line"),
        ("^[m", "copy-prev-shell-word"),
    ] {
        writeln!(out, "bindkey '{code}' {action}")?;
    }
    writeln!(out, r"bindkey -s '\el' '^q ls\n'")
}

pub fn init(c: &Config) -> io::Result<()> {
    use Module::*;
    let mut out = io::BufWriter::new(io::stdout().lock());
    let bin = quote(&env::current_exe()?.to_string_lossy());
    writeln!(
        out,
        "typeset -g _rzsh_bin={bin} _rzsh_git={} _rzsh_untracked={} _rzsh_timeout={}",
        c.git_status, c.untracked, c.git_timeout_ms
    )?;
    writeln!(out, "{}", include_str!("init.zsh"))?;
    let has = |m| c.modules.contains(&m);
    if has(Highlighting) {
        writeln!(out, "{}", include_str!("zsh/highlight-start.zsh"))?;
    }
    if has(Completion) || has(Git) || has(Directories) {
        writeln!(
            out,
            "typeset -g _rzsh_parallel={}\n_rzsh_register_modules() {{\n  :",
            c.parallel_completion
        )?;
        if has(Directories) {
            writeln!(out, "  compdef _dirs d")?;
        }
        if has(Git) {
            for (cmd, service) in aliases::SERVICES {
                writeln!(out, "  compdef _git {cmd}={service}")?;
            }
        }
        writeln!(out, "}}\n{}", include_str!("zsh/compinit.zsh"))?;
    }
    if has(Completion) {
        writeln!(
            out,
            "unsetopt menu_complete flowcontrol\nsetopt auto_menu complete_in_word always_to_end"
        )?;
        writeln!(
            out,
            "() {{\nlocal ZSH_CACHE_DIR=\"$_rzsh_cache\"\n{}\n}}",
            include_str!("zsh/completion.zsh")
        )?;
    }
    if has(Directories) {
        directories(&mut out)?;
    }
    if has(History) {
        writeln!(out, "{}", include_str!("zsh/history.zsh"))?;
        writeln!(
            out,
            "setopt extended_history hist_expire_dups_first hist_ignore_dups hist_ignore_space hist_verify share_history"
        )?;
    }
    if has(KeyBindings) {
        keys(&mut out)?;
    }
    if has(Shell) {
        writeln!(
            out,
            "setopt interactivecomments longlistjobs multios\n{}",
            include_str!("zsh/shell.zsh")
        )?;
        for (name, cmd) in [
            ("_", "sudo "),
            ("ls", "ls -G"),
            ("egrep", "grep -E"),
            ("fgrep", "grep -F"),
            (
                "grep",
                "grep --color=auto --exclude-dir={.bzr,CVS,.git,.hg,.svn,.idea,.tox,.venv,venv}",
            ),
        ] {
            alias(&mut out, name, cmd)?;
        }
    }
    if has(Git) {
        git(&mut out)?;
    }
    if has(Highlighting) {
        writeln!(out, "{}", include_str!("zsh/highlight.zsh"))?;
    }
    out.flush()
}
