use crate::{Config, Module, aliases};
use std::{
    env,
    io::{self, Write},
    process::{Command, Stdio},
};

fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn ls_alias() -> &'static str {
    if Command::new("ls")
        .args(["--color=tty", "-d", "."])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
    {
        "ls --color=tty"
    } else if Command::new("ls")
        .args(["-G", "-d", "."])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
    {
        "ls -G"
    } else {
        "ls"
    }
}

fn alias(out: &mut impl Write, name: &str, value: &str) -> io::Result<()> {
    writeln!(out, "alias -- {}", quote(&format!("{name}={value}")))
}

fn git(out: &mut impl Write) -> io::Result<()> {
    for (func, sub, pass_args) in [
        ("git_current_branch", "current-branch", false),
        ("git_main_branch", "main-branch", false),
        ("git_develop_branch", "develop-branch", false),
        ("work_in_progress", "wip", false),
        ("gbcopy", "copy-branch", false),
        ("grename", "rename", true),
        ("gunwipall", "unwip-all", false),
        ("gbda", "bda", false),
        ("gbds", "bds", false),
        ("gdv", "dv", true),
        ("gdnolock", "dnolock", true),
        ("_git_log_prettily", "log-prettily", true),
        ("ggu", "ggu", true),
        ("ggl", "ggl", true),
        ("ggf", "ggf", true),
        ("ggfl", "ggfl", true),
        ("ggp", "ggp", true),
        ("ggpnp", "ggpnp", true),
    ] {
        if pass_args {
            writeln!(out, "{func}() {{ \"$_rzsh_bin\" git {sub} \"$@\"; }}")?;
        } else {
            writeln!(out, "{func}() {{ \"$_rzsh_bin\" git {sub}; }}")?;
        }
    }
    writeln!(
        out,
        r#"gccd() {{
  setopt localoptions extendedglob
  local repo="${{${{@[(r)(ssh://*|git://*|ftp(s)#://*|http(s)#://*|*@*)(.git/#)#]}}:-$_}}"
  command git clone --recurse-submodules "$@" || return
  [[ -d "$_" ]] && cd "$_" || cd "${{${{repo:t}}%.git/#}}"
}}"#
    )?;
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

fn completion(out: &mut impl Write) -> io::Result<()> {
    writeln!(
        out,
        "unsetopt menu_complete flowcontrol\nsetopt auto_menu complete_in_word always_to_end"
    )?;
    let ps_cmd = if cfg!(target_os = "solaris") {
        "ps -u $USERNAME -o pid,user,comm"
    } else {
        "ps -u $USERNAME -o pid,user,comm -w -w"
    };
    writeln!(
        out,
        r#"() {{
local ZSH_CACHE_DIR="$_rzsh_cache"
zmodload -i zsh/complist
WORDCHARS=''
bindkey -M menuselect '^o' accept-and-infer-next-history
zstyle ':completion:*:*:*:*:*' menu select
if [[ "$CASE_SENSITIVE" = true ]]; then
  zstyle ':completion:*' matcher-list 'r:|=*' 'l:|=* r:|=*'
elif [[ "$HYPHEN_INSENSITIVE" = true ]]; then
  zstyle ':completion:*' matcher-list 'm:{{[:lower:][:upper:]-_}}={{[:upper:][:lower:]_-}}' 'r:|=*' 'l:|=* r:|=*'
else
  zstyle ':completion:*' matcher-list 'm:{{[:lower:][:upper:]}}={{[:upper:][:lower:]}}' 'r:|=*' 'l:|=* r:|=*'
fi
unset CASE_SENSITIVE HYPHEN_INSENSITIVE
zstyle ':completion:*' special-dirs true
zstyle ':completion:*' list-colors ''
zstyle ':completion:*:*:kill:*:processes' list-colors '=(#b) #([0-9]#) ([0-9a-z-]#)*=01;34=0=01'
zstyle ':completion:*:*:*:*:processes' command "{ps_cmd}"
zstyle ':completion:*:cd:*' tag-order local-directories directory-stack path-directories
zstyle ':completion:*' use-cache yes
zstyle ':completion:*' cache-path "$ZSH_CACHE_DIR"
zstyle ':completion:*:*:*:users' ignored-patterns \
  adm amanda apache at avahi avahi-autoipd beaglidx bin cacti canna \
  clamav daemon dbus distcache dnsmasq dovecot fax ftp games gdm \
  gkrellmd gopher hacluster haldaemon halt hsqldb ident junkbust kdm \
  ldap lp mail mailman mailnull man messagebus mldonkey mysql nagios \
  named netdump news nfsnobody nobody nscd ntp nut nx obsrun openvpn \
  operator pcap polkitd postfix postgres privoxy pulse pvm quagga radvd \
  rpc rpcuser rpm rtkit scard shutdown squid sshd statd svn sync tftp \
  usbmux uucp vcsa wwwrun xfs '_*'
zstyle '*' single-ignored show
if [[ ${{COMPLETION_WAITING_DOTS:-false}} != false ]]; then
  expand-or-complete-with-dots() {{
    [[ $COMPLETION_WAITING_DOTS = true ]] && COMPLETION_WAITING_DOTS="%F{{red}}…%f"
    printf '\e[?7l%s\e[?7h' "${{(%)COMPLETION_WAITING_DOTS}}"
    zle expand-or-complete
    zle redisplay
  }}
  zle -N expand-or-complete-with-dots
  bindkey -M emacs "^I" expand-or-complete-with-dots
  bindkey -M viins "^I" expand-or-complete-with-dots
  bindkey -M vicmd "^I" expand-or-complete-with-dots
fi
autoload -U +X bashcompinit && bashcompinit
}}"#
    )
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

fn history(out: &mut impl Write) -> io::Result<()> {
    writeln!(
        out,
        r#"omz_history() {{
  local clear list stamp REPLY
  zparseopts -E -D c=clear l=list f=stamp E=stamp i=stamp t:=stamp
  if [[ -n "$clear" ]]; then
    print -nu2 "This action will irreversibly delete your command history. Are you sure? [y/N] "
    builtin read -E
    [[ "$REPLY" = [yY] ]] || return 0
    print -nu2 >| "$HISTFILE"
    fc -p "$HISTFILE"
    [[ -n ${{_rzsh_socket-}} ]] && print -rN -u $_rzsh_socket -- C 2>/dev/null || true
    print -u2 History file deleted.
  elif (( $# == 0 )); then
    builtin fc "${{stamp[@]}}" -l 1
  else
    builtin fc "${{stamp[@]}}" -l "$@"
  fi
}}
case ${{HIST_STAMPS-}} in
  "mm/dd/yyyy") alias history='omz_history -f' ;;
  "dd.mm.yyyy") alias history='omz_history -E' ;;
  "yyyy-mm-dd") alias history='omz_history -i' ;;
  "") alias history='omz_history' ;;
  *) alias history="omz_history -t '$HIST_STAMPS'" ;;
esac
[ -z "$HISTFILE" ] && HISTFILE="$HOME/.zsh_history"
[ "$HISTSIZE" -lt 50000 ] && HISTSIZE=50000
[ "$SAVEHIST" -lt 10000 ] && SAVEHIST=10000
setopt extended_history hist_expire_dups_first hist_ignore_dups hist_ignore_space hist_verify share_history"#
    )
}

fn keys(out: &mut impl Write) -> io::Result<()> {
    writeln!(
        out,
        r#"if (( ${{+terminfo[smkx]}} )) && (( ${{+terminfo[rmkx]}} )); then
  zle-line-init() {{ echoti smkx }}
  zle-line-finish() {{ echoti rmkx }}
  zle -N zle-line-init
  zle -N zle-line-finish
fi
bindkey -e"#
    )?;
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

fn shell_opts(out: &mut impl Write) -> io::Result<()> {
    writeln!(
        out,
        r#"setopt interactivecomments longlistjobs multios
export PAGER=${{PAGER:-less}} LESS=${{LESS:--R}}
autoload -Uz url-quote-magic bracketed-paste-magic
zle -N self-insert url-quote-magic
zle -N bracketed-paste bracketed-paste-magic
mkcd() {{ command mkdir -p -- "$1" && builtin cd -- "$1"; }}
export LSCOLORS="Gxfxcxdxbxegedabagacad""#
    )?;
    for (name, cmd) in [
        ("_", "sudo "),
        ("ls", ls_alias()),
        ("egrep", "grep -E"),
        ("fgrep", "grep -F"),
        (
            "grep",
            "grep --color=auto --exclude-dir={.bzr,CVS,.git,.hg,.svn,.idea,.tox,.venv,venv}",
        ),
    ] {
        alias(out, name, cmd)?;
    }
    Ok(())
}

pub fn init(c: &Config) -> io::Result<()> {
    use Module::*;
    let mut out = io::BufWriter::new(io::stdout().lock());
    let bin = quote(&env::current_exe()?.to_string_lossy());
    let has = |m| c.modules.contains(&m);
    writeln!(
        out,
        "typeset -g _rzsh_bin={bin} _rzsh_git={} _rzsh_untracked={} _rzsh_timeout={} _rzsh_highlight_on={} _rzsh_highlight_brackets={} _rzsh_highlight_max_len={} _rzsh_suggest_on={} _rzsh_suggest_style={}",
        c.git_status,
        c.untracked,
        c.git_timeout_ms,
        has(Highlighting),
        c.highlight_brackets,
        c.highlight_max_len,
        has(Autosuggestions),
        quote(&c.autosuggest_style)
    )?;
    writeln!(out, "{}", include_str!("init.zsh"))?;
    // Install line-finish before add-zle-hook-widget wraps it.
    if has(KeyBindings) {
        keys(&mut out)?;
    }
    if has(Highlighting) || has(Autosuggestions) {
        writeln!(out, "{}", include_str!("zsh/highlight.zsh"))?;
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
        completion(&mut out)?;
    }
    if has(Directories) {
        directories(&mut out)?;
    }
    if has(History) {
        history(&mut out)?;
    }
    if has(Shell) {
        shell_opts(&mut out)?;
    }
    if has(Git) {
        git(&mut out)?;
    }
    out.flush()
}
