// Port of parts of zsh-syntax-highlighting 0.8.0 main-highlighter.
// See THIRD_PARTY_LICENSES.txt. Zsh supplies (z) tokens and live shell facts.
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use std::{
    fmt::Write as _,
    fs,
    io::{self, BufRead, BufReader, Write},
    os::unix::{fs::PermissionsExt, net::UnixListener},
    path::{Path, PathBuf},
};

fn precommand(s: &str) -> Option<&'static str> {
    Some(match s {
        "sudo" => "Cgprtu:AEHPSbilns:eKkVv",
        "doas" => "aCu:Lns",
        "exec" => "a:cl",
        "command" => ":pvV",
        "env" => "u:i",
        "nice" => "n:",
        "stdbuf" => "ioe:",
        "setsid" => ":wc",
        "ionice" => "cn:t:pPu",
        "strace" => "IbeaosXPpEuOS:ACdfhikqrtTvVxyDc",
        "proxychains" => "f:q",
        "torsocks" | "torify" => "idq:upaP",
        "ssh-agent" => "aEPt:csDd:k",
        "tabbed" => "gnprtTuU:cdfhs:v",
        "chronic" => ":ev",
        "ifne" => ":n",
        "grc" => ":se",
        "cpulimit" => "elp:ivz",
        "ktrace" => "fgpt:aBCcdiT",
        "-" | "builtin" | "noglob" | "pkexec" | "eatmydata" | "catchsegv" | "nohup" => "",
        _ => return None,
    })
}

fn style(key: &str) -> &'static str {
    match key.trim_end_matches("-unclosed") {
        "unknown-token" => "fg=red,bold",
        "reserved-word"
        | "redirection"
        | "single-quoted-argument"
        | "double-quoted-argument"
        | "dollar-quoted-argument" => "fg=yellow",
        "precommand" | "suffix-alias" | "autodirectory" => "fg=green,underline",
        "command" | "alias" | "function" | "builtin" | "hashed-command" => "fg=green",
        "rc-quote"
        | "global-alias"
        | "dollar-double-quoted-argument"
        | "back-double-quoted-argument"
        | "back-dollar-quoted-argument" => "fg=cyan",
        "globbing" | "history-expansion" => "fg=blue",
        "path" | "path_prefix" => "underline",
        "comment" => "fg=black,bold",
        "command-substitution-delimiter"
        | "process-substitution-delimiter"
        | "back-quoted-argument-delimiter"
        | "command-substitution-delimiter-unquoted"
        | "command-substitution-delimiter-quoted" => "fg=magenta",
        "bracket-error" => "fg=red,bold",
        "bracket-level-1" => "fg=blue,bold",
        "bracket-level-2" => "fg=green,bold",
        "bracket-level-3" => "fg=magenta,bold",
        "bracket-level-4" => "fg=yellow,bold",
        "bracket-level-5" => "fg=cyan,bold",
        "cursor-matchingbracket" => "standout",
        _ => "none",
    }
}
#[derive(Default)]
struct Regions(String, bool);
impl Regions {
    fn add(&mut self, a: usize, b: usize, k: &str) {
        if a < b {
            write!(self.0, "{a} {b} {k} {} ", style(k)).unwrap();
        }
    }
    fn substitution(
        &mut self,
        a: usize,
        w: &[char],
        start: usize,
        quoted: bool,
        arithmetic: bool,
    ) -> usize {
        let mut level = 1;
        let mut i = start + 2;
        let mut quote = None;
        while i < w.len() {
            let c = w[i];
            i += 1;
            if c == '\\' && i < w.len() {
                i += 1;
                continue;
            }
            if quote == Some(c) {
                quote = None;
                continue;
            }
            if quote.is_some() {
                continue;
            }
            match c {
                '\'' | '"' | '`' => quote = Some(c),
                '(' => level += 1,
                ')' => {
                    level -= 1;
                    if level == 0 {
                        break;
                    }
                }
                _ => {}
            }
        }
        if w[start] == '$'
            && !w[start..i].contains(&';')
            && w.get(start + 2) == Some(&'(')
            && (level > 0 || w.get(i - 2) == Some(&')'))
        {
            self.add(a + start, a + i, "arithmetic-expansion");
            let mut k = start + 3;
            while k + 1 < i {
                if w[k] == '!' && w[k + 1] == '!' {
                    self.add(a + k, a + k + 1, "history-expansion");
                    k += 1;
                }
                if w[k] == '\'' {
                    self.add(a + k, a + k + 1, "unknown-token");
                }
                if w[k] == '$' && w[k + 1] == '(' {
                    self.add(a + k, a + i.saturating_sub(2), "arithmetic-inner");
                    break;
                }
                k += 1;
            }
            return i;
        }
        let (key, delim) = if w[start] != '$' {
            ("process-substitution", "process-substitution-delimiter")
        } else if quoted {
            (
                "command-substitution-quoted",
                "command-substitution-delimiter-quoted",
            )
        } else {
            (
                "command-substitution-unquoted",
                "command-substitution-delimiter-unquoted",
            )
        };
        self.add(a + start, a + i, key);
        self.add(a + start, a + start + 2, delim);
        self.add(a + start + 2, a + i - usize::from(level == 0), "recurse");
        if level == 0 {
            self.add(
                a + i - 1,
                a + i,
                if arithmetic {
                    "command-substitution-delimiter"
                } else {
                    delim
                },
            );
        }
        i
    }
    fn argument(&mut self, a: usize, w: &[char], base: &str, glob: bool) {
        self.add(a, a + w.len(), base);
        let mut i = 0;
        while i < w.len() {
            let dollar = w[i] == '$' && w.get(i + 1) == Some(&'\'');
            let start = i;
            if (matches!(w[i], '$' | '<' | '>') || i == 0 && w[i] == '=')
                && w.get(i + 1) == Some(&'(')
            {
                i = self.substitution(a, w, i, false, false);
                continue;
            }
            if glob && w[i] == '<' {
                let mut j = i + 1;
                while j < w.len() && (w[j].is_ascii_digit() || w[j] == '-') {
                    j += 1;
                }
                if w.get(j) == Some(&'>') && w[i..j].contains(&'-') {
                    self.add(a + i, a + j + 1, "globbing");
                    i = j + 1;
                    continue;
                }
            }
            if dollar {
                i += 1;
            }
            let q = w[i];
            i += 1;
            match q {
                '\\' => i += 1,
                '*' | '?'
                    if glob
                        && !(start == 1 && w[0] == '%')
                        && !(start > 0 && w[start - 1] == '$') =>
                {
                    self.add(a + start, a + i, "globbing")
                }
                '"' | '\'' | '`' => {
                    let mut inner = Regions::default();
                    let mut parts = vec![];
                    let mut segment = start;
                    let key = match q {
                        '"' => "double-quoted-argument",
                        '`' => "back-quoted-argument",
                        _ if dollar => "dollar-quoted-argument",
                        _ => "single-quoted-argument",
                    };
                    if q == '`' {
                        inner.add(a + start, a + i, "back-quoted-argument-delimiter");
                    }
                    while i < w.len() {
                        if w[i] == q {
                            if self.1 && q == '\'' && !dollar && w.get(i + 1) == Some(&q) {
                                inner.add(a + i, a + i + 2, "rc-quote");
                                i += 2;
                                continue;
                            }
                            break;
                        }
                        let j = i;
                        i += 1;
                        if q == '"' && w[j] == '`' {
                            let start_tick = j;
                            while i < w.len() && w[i] != '`' {
                                if w[i] == '\\' && i + 1 < w.len() {
                                    i += 1;
                                }
                                i += 1;
                            }
                            let closed = i < w.len();
                            inner.add(
                                a + start_tick,
                                a + i + usize::from(closed),
                                if closed {
                                    "back-quoted-argument"
                                } else {
                                    "back-quoted-argument-unclosed"
                                },
                            );
                            inner.add(
                                a + start_tick,
                                a + start_tick + 1,
                                "back-quoted-argument-delimiter",
                            );
                            inner.add(a + start_tick + 1, a + i, "backtick-inner");
                            if closed {
                                inner.add(a + i, a + i + 1, "back-quoted-argument-delimiter");
                                i += 1;
                            }
                            continue;
                        }
                        if w[j] == '\\' && i < w.len() && (q != '\'' || dollar) {
                            if dollar && matches!(w[i], 'x' | 'u' | 'U' | '0'..='7') {
                                let (radix, n) = match w[i] {
                                    'x' => (16, 2),
                                    'u' => (16, 4),
                                    'U' => (16, 8),
                                    _ => (8, 3),
                                };
                                if radix == 16 {
                                    i += 1;
                                }
                                let first = i;
                                while i < w.len() && i - first < n && w[i].is_digit(radix) {
                                    i += 1;
                                }
                                inner.add(
                                    a + j,
                                    a + i,
                                    if first == i {
                                        "unknown-token"
                                    } else {
                                        "back-dollar-quoted-argument"
                                    },
                                );
                                continue;
                            }
                            if dollar || (q == '"' && "!$`\"\\".contains(w[i])) {
                                inner.add(
                                    a + j,
                                    a + i + 1,
                                    if dollar {
                                        "back-dollar-quoted-argument"
                                    } else {
                                        "back-double-quoted-argument"
                                    },
                                );
                            }
                            i += 1;
                        } else if q == '"'
                            && w[j] == '!'
                            && i < w.len()
                            && !w[i].is_whitespace()
                            && w.get(j - 1) != Some(&'!')
                            && !matches!(w[i], '=' | '{')
                        {
                            inner.add(a + j, a + i, "history-expansion");
                        } else if q == '"' && w[j] == '$' && i < w.len() {
                            if w[i] == '(' {
                                let next = inner.substitution(a, w, j, true, false);
                                if w.get(i + 1) != Some(&'(') {
                                    parts.push((segment, j));
                                    segment = next;
                                }
                                i = next;
                                continue;
                            }
                            if w[i] == '{' {
                                while i < w.len() && w[i] != '}' {
                                    i += 1;
                                }
                                if i < w.len() {
                                    i += 1;
                                }
                            } else if w[i].is_ascii_digit() {
                                while i < w.len() && w[i].is_ascii_digit() {
                                    i += 1;
                                }
                            } else if "@*#?$!-".contains(w[i]) {
                                i += 1;
                            } else {
                                while i < w.len() && (w[i].is_alphanumeric() || w[i] == '_') {
                                    i += 1;
                                }
                            }
                            if i > j + 1 {
                                inner.add(a + j, a + i, "dollar-double-quoted-argument");
                            }
                        }
                    }
                    if q == '`' {
                        inner.add(a + start + 1, a + i, "backtick-inner");
                    }
                    if i < w.len() {
                        i += 1;
                        parts.push((segment, i));
                        for (x, y) in parts {
                            self.add(a + x, a + y, key);
                        }
                        if q == '`' {
                            inner.add(a + i - 1, a + i, "back-quoted-argument-delimiter");
                        }
                    } else {
                        parts.push((segment, i));
                        for (x, y) in parts {
                            self.add(a + x, a + y, &format!("{key}-unclosed"));
                        }
                    }
                    self.0.push_str(&inner.0);
                }
                _ => {}
            }
        }
    }
}
fn resolve_path<'a>(
    cwd: &Path,
    name: &str,
    mut kind: &'a str,
    auto_cd: bool,
    allow_prefix: bool,
) -> (&'a str, &'static str) {
    let mut file = "-";
    if name.is_empty() {
        return (kind, file);
    }
    let full: PathBuf = if Path::new(name).is_absolute() {
        PathBuf::from(name)
    } else {
        cwd.join(name)
    };
    if fs::symlink_metadata(&full).is_ok() {
        file = "path";
        if kind == "unknown-token"
            && let Ok(meta) = fs::metadata(&full)
            && (meta.permissions().mode() & 0o111) != 0
        {
            if meta.is_dir() && auto_cd {
                kind = "autodirectory";
            } else if !meta.is_dir() && name.contains('/') {
                kind = "command";
            }
        }
    }
    if allow_prefix && (file == "-" || kind == "unknown-token") {
        let (dir, prefix) = match name.rfind('/') {
            Some(slash) => {
                let d = &name[..=slash];
                let dir_path = if Path::new(d).is_absolute() {
                    PathBuf::from(d)
                } else {
                    cwd.join(d)
                };
                (dir_path, &name[slash + 1..])
            }
            None => (cwd.to_path_buf(), name),
        };
        let allow_dot = prefix.starts_with('.');
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let fname = entry.file_name();
                let Some(s) = fname.to_str() else { continue };
                if (!allow_dot && s.starts_with('.')) || !s.starts_with(prefix) {
                    continue;
                }
                if file == "-" {
                    file = "path_prefix";
                }
                if kind == "unknown-token"
                    && let Ok(meta) = fs::metadata(entry.path())
                    && (meta.is_dir() || (meta.permissions().mode() & 0o111) != 0)
                {
                    kind = "path_prefix";
                }
                if file != "-" && kind != "unknown-token" {
                    break;
                }
            }
        }
    }
    (kind, file)
}

fn paint(buf: &str, fields: &[&str], comments: bool, flags: &str, cwd: &Path) -> String {
    let mut out = Regions(String::new(), flags.contains("rcquotes"));
    let mut pos = 0;
    let mut command = true;
    let mut redirect = None;
    let mut pre: Option<&str> = None;
    let mut stack = vec![];
    let mut array = false;
    let mut after_block = false;
    let mut pipeline = false;
    let mut assigned = false;
    let mut redirected = false;
    let mut skip = false;
    let glob = flags.contains("glob");
    let auto_cd = flags.contains("autocd");
    let finish = flags.contains("finish");
    let nested = flags.contains("nested");
    let mut globbing = glob;
    let mut repeat_count = false;
    let mut repeat_body = false;
    let mut conditional = 0usize;
    let mut options = true;
    let chars: Vec<_> = buf.chars().collect();
    let chunks = fields.as_chunks::<3>().0;
    for (idx, token) in chunks.iter().enumerate() {
        let s = token[0];
        let (kind, path) = if let Some(raw_name) = token[2].strip_prefix('?') {
            let allow_prefix = idx + 1 == chunks.len()
                && buf.ends_with(s)
                && !finish
                && (raw_name.contains('/') || nested);
            resolve_path(cwd, raw_name, token[1], auto_cd, allow_prefix)
        } else {
            (token[1], token[2])
        };
        while pos < chars.len() {
            if chars[pos..].starts_with(&['\\', '\n']) {
                pos += 2;
            } else if chars[pos].is_whitespace() && !(s == ";" && chars[pos] == '\n') {
                pos += 1;
            } else {
                break;
            }
        }
        let a = pos;
        for ch in s.chars() {
            if ch != '\\'
                && chars
                    .get(pos..)
                    .is_some_and(|c| c.starts_with(&['\\', '\n']))
            {
                pos += 2;
            }
            pos += 1;
        }
        if pos > chars.len() {
            break;
        }
        let w = &chars[a..pos];
        if w.is_empty() {
            continue;
        }
        if s == "}" && !command && flags.contains("literal") {
            out.add(a, pos, "default");
            continue;
        }
        if s == "()" || (s == "always" && after_block) {
            out.add(a, pos, "reserved-word");
            command = true;
            continue;
        }
        after_block = false;
        if command && s.starts_with("((") && s.ends_with("))") {
            if assigned {
                out.add(a, pos, "unknown-token");
                command = false;
                continue;
            }
            out.add(a, a + 2, "reserved-word");
            out.add(pos - 2, pos, "reserved-word");
            command = false;
            continue;
        }
        if s == ")" && array {
            array = false;
            command = true;
            out.add(a, pos, "assign");
            out.add(a, pos, "reserved-word");
            continue;
        }
        if s == ")" || s == "}" || (matches!(s, "]" | "]]") && stack.last() == Some(&s)) {
            let matched = stack.last() == Some(&s) && !(s == "}" && command && assigned);
            if matched {
                stack.pop();
            }
            out.add(
                a,
                pos,
                if !matched {
                    "unknown-token"
                } else if s == "]" {
                    "builtin"
                } else {
                    "reserved-word"
                },
            );
            command = false;
            after_block = s == "}";
            globbing = glob;
            continue;
        }
        if stack.last() == Some(&"]]") && matches!(s, "&&" | "||") {
            out.add(a, pos, "default");
            continue;
        }
        if command {
            match s {
                "(" if !assigned => stack.push(")"),
                "{" => stack.push("}"),
                "[" => stack.push("]"),
                "[[" => stack.push("]]"),
                "do" => stack.push("done"),
                "done" if stack.last() == Some(&"done") => {
                    stack.pop();
                }
                _ => {}
            }
        }
        if s.starts_with('{') && s.ends_with('}') && matches!(chars.get(pos), Some('>' | '<')) {
            out.add(a, pos, "named-fd");
            continue;
        }
        let op = s.trim_start_matches(|c: char| c.is_ascii_digit());
        if comments && s.starts_with('#') {
            out.add(a, pos, if skip { "unknown-token" } else { "comment" });
            continue;
        }
        if matches!(
            s,
            ";" | "|" | "|&" | "&" | "&&" | "||" | "&!" | "&|" | "(" | ")" | ";;"
        ) {
            out.add(
                a,
                pos,
                if s == "(" {
                    if assigned {
                        "unknown-token"
                    } else {
                        "reserved-word"
                    }
                } else if w[0] != '\n'
                    && (array
                        || (command && s == ";" && !assigned && !redirected && !repeat_body)
                        || stack.last() == Some(&"]]"))
                {
                    if stack.last() == Some(&"]]") {
                        stack.pop();
                    }
                    "unknown-token"
                } else {
                    "commandseparator"
                },
            );
            repeat_body = false;
            assigned = false;
            redirected = false;
            if s == "|" {
                array = false;
            }
            pipeline = matches!(s, "|" | "|&");
            command = !array || s == "|";
            options = true;
            globbing = glob;
            pre = None;
            skip = false;
            redirect = None;
            continue;
        }
        if matches!(
            op,
            ">" | ">>"
                | "<"
                | "<<"
                | "<<<"
                | "<>"
                | ">&"
                | "<&"
                | ">|"
                | ">!"
                | "&>"
                | "&>>"
                | ">>&"
                | ">>&!"
                | ">&!"
                | ">>!"
                | ">>|"
                | ">&|"
                | ">>&|"
                | "<<-"
        ) {
            out.add(
                a,
                pos,
                if redirect.is_some() {
                    "unknown-token"
                } else {
                    "redirection"
                },
            );
            redirected = true;
            redirect = Some(op);
            continue;
        }
        let target = redirect.take();
        if matches!(target, Some(">&" | "<&")) && s.bytes().all(|b| b.is_ascii_digit()) {
            out.add(a, pos, "numeric-fd");
            continue;
        }
        if matches!(target, Some(">&" | "<&")) && matches!(s, "p" | "-") {
            out.add(a, pos, "redirection");
            continue;
        }
        let mut base = "default";
        if target.is_none() && !skip && command {
            if matches!(kind, "elided" | "invalid-expansion") {
                out.add(
                    a,
                    pos,
                    if kind == "elided" {
                        "comment"
                    } else {
                        "unknown-token"
                    },
                );
                continue;
            }
            if kind == "alias-invalid" {
                out.add(a, pos, "unknown-token");
                command = false;
                continue;
            }
            if let Some(expansion) = kind
                .strip_prefix("alias:")
                .or_else(|| kind.strip_prefix("modifier:"))
            {
                out.add(
                    a,
                    pos,
                    if kind.starts_with("modifier:") {
                        "precommand"
                    } else {
                        "alias"
                    },
                );
                command = false;
                let mut words = expansion.split_whitespace();
                let head = words.next().unwrap_or("");
                if head.is_empty() {
                    command = true;
                } else if matches!(expansion.split_whitespace().last(), Some(">" | "<")) {
                    redirect = Some(">");
                    command = true;
                } else if let Some(spec) = precommand(head) {
                    pre = Some(spec);
                    command = true;
                    if head == "noglob" {
                        globbing = false;
                    }
                    for option in words {
                        if skip {
                            skip = false;
                            continue;
                        }
                        if !option.starts_with('-') {
                            command = false;
                            break;
                        }
                        skip = option
                            .chars()
                            .last()
                            .is_some_and(|c| spec.split(':').next().unwrap_or("").contains(c));
                    }
                }
                continue;
            }
            if let Some((lhs, _)) = s.split_once('=')
                && !lhs.is_empty()
                && lhs
                    .trim_end_matches('+')
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '_')
            {
                assigned = true;
                out.add(a, pos, "assign");
                let n = lhs.chars().count() + 1;
                if w[n..] == ['('] {
                    array = true;
                    command = false;
                    out.add(a + n, pos, "reserved-word");
                } else {
                    out.argument(
                        a + n,
                        &w[n..],
                        if path == "path" { "path" } else { "default" },
                        globbing,
                    );
                }
                continue;
            }
            if let Some(spec) = pre
                && s.starts_with('-')
            {
                let mut parts = spec.split(':');
                let takes = parts.next().unwrap_or("");
                let solo = parts.nth(1).unwrap_or("");
                if let Some(flag) = s.chars().last() {
                    skip = takes.contains(flag);
                    if solo.contains(flag) {
                        command = false;
                    }
                }
            } else if let Some(spec) = precommand(s)
                && kind != "unknown-token"
            {
                pre = Some(spec);
                if s == "noglob" {
                    globbing = false;
                }
                out.add(a, pos, "precommand");
                continue;
            } else {
                pre = None;
                command = matches!(
                    s,
                    "if" | "then"
                        | "elif"
                        | "else"
                        | "while"
                        | "until"
                        | "do"
                        | "!"
                        | "time"
                        | "nocorrect"
                        | "{"
                        | "coproc"
                );
                let invalid = match s {
                    "if" => {
                        conditional += 1;
                        false
                    }
                    "then" | "elif" | "else" => conditional == 0,
                    "fi" => {
                        let missing = conditional == 0;
                        conditional = conditional.saturating_sub(1);
                        missing
                    }
                    "end" => stack.last() == Some(&"done"),
                    "repeat" => {
                        repeat_count = true;
                        false
                    }
                    _ => false,
                };
                let kind =
                    if invalid || (pipeline && s == "!") || (assigned && kind == "reserved-word") {
                        "unknown-token"
                    } else if (s.starts_with('!') || s.starts_with('^')) && w.len() > 1 {
                        "history-expansion"
                    } else {
                        kind
                    };
                out.add(a, pos, kind);
                continue;
            }
        } else if target.is_none() {
            skip = false;
        }
        if kind == "global-alias" {
            base = kind;
        } else if target.is_none() && options && s.starts_with('-') {
            base = if s.starts_with("--") {
                "double-hyphen-option"
            } else {
                "single-hyphen-option"
            };
            if s == "--" {
                options = false;
            }
        } else if s.starts_with('!') && s.len() > 1 {
            base = "history-expansion";
        } else if path != "-" && !(globbing && s.contains(['*', '?']) && !s.contains('\\')) {
            base = path;
        }
        let allow_glob = globbing && (target.is_none() || flags.contains("multi"));
        out.argument(a, w, base, allow_glob);
        if repeat_count {
            repeat_body = true;
            repeat_count = false;
            command = true;
        }
    }
    if flags.contains("brackets") {
        let cursor = flags
            .split(',')
            .find_map(|part| part.strip_prefix("cursor:"))
            .and_then(|n| n.parse::<usize>().ok());
        let levels = flags
            .split(',')
            .find_map(|part| part.strip_prefix("levels:"))
            .and_then(|n| n.parse::<usize>().ok())
            .filter(|&n| n > 0)
            .unwrap_or(5);
        brackets(&chars, comments, cursor, levels, &mut out);
    }
    out.0
}

fn brackets(
    chars: &[char],
    comments: bool,
    cursor: Option<usize>,
    max_levels: usize,
    out: &mut Regions,
) {
    let mut stack: Vec<(char, usize)> = Vec::new();
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    let mut dquote_returns: Vec<usize> = Vec::new();
    let mut in_dquote = false;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if in_dquote {
            if c == '\\' {
                i += 2;
                continue;
            }
            if c == '"' {
                in_dquote = false;
                i += 1;
                continue;
            }
            if c == '$' && chars.get(i + 1) == Some(&'(') {
                dquote_returns.push(stack.len());
                stack.push(('(', i + 1));
                in_dquote = false;
                i += 2;
                continue;
            }
            i += 1;
            continue;
        }
        if c == '\\' {
            i += 2;
            continue;
        }
        if comments && c == '#' && (i == 0 || chars[i - 1].is_whitespace()) {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '\'' {
            i += 1;
            while i < chars.len() && chars[i] != '\'' {
                i += 1;
            }
            i += 1;
            continue;
        }
        if c == '$' && chars.get(i + 1) == Some(&'\'') {
            i += 2;
            while i < chars.len() {
                if chars[i] == '\\' {
                    i += 2;
                } else if chars[i] == '\'' {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            continue;
        }
        if c == '"' {
            in_dquote = true;
            i += 1;
            continue;
        }
        match c {
            '(' | '[' | '{' => stack.push((c, i)),
            ')' | ']' | '}' => {
                let want = match c {
                    ')' => '(',
                    ']' => '[',
                    _ => '{',
                };
                if let Some((open, open_pos)) = stack.pop() {
                    if open == want {
                        let level = format!("bracket-level-{}", (stack.len() % max_levels) + 1);
                        out.add(open_pos, open_pos + 1, &level);
                        out.add(i, i + 1, &level);
                        pairs.push((open_pos, i));
                    } else {
                        out.add(open_pos, open_pos + 1, "bracket-error");
                        out.add(i, i + 1, "bracket-error");
                    }
                    if dquote_returns.last() == Some(&stack.len()) {
                        dquote_returns.pop();
                        in_dquote = true;
                    }
                } else {
                    out.add(i, i + 1, "bracket-error");
                }
            }
            _ => {}
        }
        i += 1;
    }
    for (_, open_pos) in stack {
        out.add(open_pos, open_pos + 1, "bracket-error");
    }
    if let Some(cur) = cursor {
        for &(open, close) in &pairs {
            if cur == open {
                out.add(close, close + 1, "cursor-matchingbracket");
            } else if cur == close {
                out.add(open, open + 1, "cursor-matchingbracket");
            }
        }
    }
}

// One private connection per editor. Never pass unexecuted input in argv.
pub fn serve() -> io::Result<()> {
    let dir = tempfile::tempdir_in("/tmp")?;
    let path = dir.path().join("s");
    let listener = UnixListener::bind(&path)?;
    listener.set_nonblocking(true)?;
    writeln!(io::stdout(), "{}", path.display())?;
    io::stdout().flush()?;
    // Wait in the kernel while the shell finishes .zshrc. Abandon the
    // private socket if the editor never gets as far as its first prompt.
    let timeout = Timespec {
        tv_sec: 10,
        tv_nsec: 0,
    };
    let mut ready = [PollFd::new(&listener, PollFlags::IN)];
    if poll(&mut ready, Some(&timeout))? == 0 {
        return Ok(());
    }
    let (stream, _) = listener.accept()?;
    stream.set_nonblocking(false)?;
    drop(listener);
    drop(dir);
    let mut client = BufReader::new(stream);
    let mut history = crate::suggest::History::default();
    let mut data = Vec::new();
    loop {
        data.clear();
        if client.read_until(0, &mut data)? == 0 {
            return Ok(());
        }
        let header = String::from_utf8_lossy(&data);
        let tag = header.trim_end_matches('\0');
        if tag == "S" {
            data.clear();
            for _ in 0..2 {
                if client.read_until(0, &mut data)? == 0 {
                    return Ok(());
                }
            }
            let text = String::from_utf8_lossy(&data);
            let mut parts = text.split('\0');
            let histfile = parts.next().unwrap_or("");
            let prefix = parts.next().unwrap_or("");
            let suggestion = history.suggest(Path::new(histfile), prefix).unwrap_or("");
            writeln!(client.get_mut(), "{suggestion}")?;
            continue;
        }
        if tag == "A" {
            data.clear();
            if client.read_until(0, &mut data)? == 0 {
                return Ok(());
            }
            let cmd = String::from_utf8_lossy(&data);
            history.push(cmd.trim_end_matches('\0'));
            continue;
        }
        if tag == "C" {
            history.clear();
            continue;
        }
        let Ok(n) = tag.parse::<usize>() else {
            return Ok(());
        };
        if n > 1_000_000 {
            return Ok(());
        }
        data.clear();
        for _ in 0..3 * n + 4 {
            if client.read_until(0, &mut data)? == 0 {
                return Ok(());
            }
        }
        let Ok(text) = std::str::from_utf8(&data) else {
            writeln!(client.get_mut())?;
            continue;
        };
        let f: Vec<_> = text.split('\0').collect();
        let line = if f[1] == "arithmetic" && f[0].starts_with("$(") {
            let mut r = Regions::default();
            r.substitution(0, &f[0].chars().collect::<Vec<_>>(), 0, true, true);
            r.0
        } else {
            paint(f[0], &f[4..], f[1] == "on", f[2], Path::new(f[3]))
        };
        writeln!(client.get_mut(), "{line}")?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_brackets(input: &str, comments: bool, cursor: Option<usize>, levels: usize) -> String {
        let chars: Vec<char> = input.chars().collect();
        let mut out = Regions::default();
        brackets(&chars, comments, cursor, levels, &mut out);
        out.0
    }

    #[test]
    fn nested_and_cursor_brackets() {
        let out = run_brackets("echo (a [b {c}])", false, Some(5), 5);
        assert!(out.contains("5 6 bracket-level-1 fg=blue,bold"));
        assert!(out.contains("15 16 bracket-level-1 fg=blue,bold"));
        assert!(out.contains("8 9 bracket-level-2 fg=green,bold"));
        assert!(out.contains("14 15 bracket-level-2 fg=green,bold"));
        assert!(out.contains("11 12 bracket-level-3 fg=magenta,bold"));
        assert!(out.contains("13 14 bracket-level-3 fg=magenta,bold"));
        assert!(out.contains("15 16 cursor-matchingbracket standout"));

        let cycle = run_brackets("((()))", false, None, 2);
        assert!(cycle.contains("2 3 bracket-level-1 fg=blue,bold"));
        assert!(cycle.contains("1 2 bracket-level-2 fg=green,bold"));
        assert!(cycle.contains("0 1 bracket-level-1 fg=blue,bold"));
    }

    #[test]
    fn quotes_escapes_comments_and_errors() {
        assert_eq!(run_brackets(r"echo '(' '[' ']' \(", false, None, 5), "");
        assert_eq!(run_brackets("echo \"(x)\" # (comment", true, None, 5), "");
        let crossed = run_brackets("([)]", false, None, 5);
        assert!(crossed.contains("0 1 bracket-error fg=red,bold"));
        assert!(crossed.contains("1 2 bracket-error fg=red,bold"));
        assert!(crossed.contains("2 3 bracket-error fg=red,bold"));
        assert!(crossed.contains("3 4 bracket-error fg=red,bold"));
        assert!(!crossed.contains("bracket-level-"));

        let err = run_brackets("echo ( [ )", false, None, 5);
        assert!(err.contains("9 10 bracket-error fg=red,bold"));
        assert!(err.contains("5 6 bracket-error fg=red,bold"));
        assert!(err.contains("7 8 bracket-error fg=red,bold"));

        let sub = run_brackets("echo \"$(foo (bar))\"", false, None, 5);
        assert!(sub.contains("7 8 bracket-level-1 fg=blue,bold"));
        assert!(sub.contains("17 18 bracket-level-1 fg=blue,bold"));
        assert!(sub.contains("12 13 bracket-level-2 fg=green,bold"));
        assert!(sub.contains("16 17 bracket-level-2 fg=green,bold"));
    }
}
