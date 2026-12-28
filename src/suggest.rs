use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

fn unmetafy(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == 0x83 && i + 1 < bytes.len() {
            out.push(bytes[i + 1] ^ 0x20);
            i += 2;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    out
}

fn strip_extended_prefix(line: &str) -> &str {
    // Zsh EXTENDED_HISTORY format: ": <timestamp>:<duration>;<command>"
    if let Some(rest) = line.strip_prefix(": ")
        && let Some((meta, cmd)) = rest.split_once(';')
        && meta.contains(':')
        && meta
            .bytes()
            .all(|b| b.is_ascii_digit() || b == b':' || b == b' ')
    {
        return cmd;
    }
    line
}

fn parse_history(raw: &[u8]) -> Vec<String> {
    let decoded = unmetafy(raw);
    let text = String::from_utf8_lossy(&decoded);
    let mut entries = Vec::new();
    let mut current = String::new();
    let mut continuing = false;
    for line in text.lines() {
        if continuing {
            current.push('\n');
            if let Some(stripped) = line.strip_suffix('\\') {
                current.push_str(stripped);
            } else {
                current.push_str(line);
                entries.push(std::mem::take(&mut current));
                continuing = false;
            }
            continue;
        }
        let cmd = strip_extended_prefix(line);
        if let Some(stripped) = cmd.strip_suffix('\\') {
            current.clear();
            current.push_str(stripped);
            continuing = true;
        } else if !cmd.is_empty() {
            entries.push(cmd.to_string());
        }
    }
    if continuing && !current.is_empty() {
        entries.push(current);
    }
    entries
}

#[derive(Default)]
pub struct History {
    path: Option<PathBuf>,
    mtime: Option<SystemTime>,
    len: u64,
    file_entries: Vec<String>,
    session_entries: Vec<String>,
}

impl History {
    pub fn clear(&mut self) {
        self.file_entries.clear();
        self.session_entries.clear();
        self.mtime = None;
        self.len = 0;
    }

    fn refresh(&mut self, path: &Path) {
        let switched = self.path.as_deref() != Some(path);
        if switched {
            self.clear();
            self.path = Some(path.to_path_buf());
        }
        let Ok(meta) = fs::metadata(path) else {
            self.clear();
            return;
        };
        let mtime = meta.modified().ok();
        let len = meta.len();
        if !switched && self.mtime == mtime && self.len == len {
            return;
        }
        if len < self.len || (len == 0 && self.mtime != mtime) {
            self.session_entries.clear();
        }
        if let Ok(raw) = fs::read(path) {
            self.file_entries = parse_history(&raw);
            self.mtime = mtime;
            self.len = len;
        } else {
            self.clear();
        }
    }

    pub fn push(&mut self, cmd: &str) {
        let trimmed = cmd.trim_end_matches(['\r', '\n']);
        if !trimmed.is_empty() && !trimmed.starts_with(' ') {
            self.session_entries.push(trimmed.to_string());
        }
    }

    pub fn suggest<'a>(&'a mut self, histfile: &Path, prefix: &str) -> Option<&'a str> {
        if prefix.is_empty() || prefix.contains('\n') {
            return None;
        }
        self.refresh(histfile);
        for entry in self
            .session_entries
            .iter()
            .rev()
            .chain(self.file_entries.iter().rev())
        {
            if let Some(suffix) = entry.strip_prefix(prefix)
                && !suffix.is_empty()
                && !suffix.contains('\n')
            {
                return Some(suffix);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_extended_and_metafied_history() {
        // Metafied UTF-8 for "中" (0xE4 0xB8 0xAD -> 0x83 0xC4 0x83 0x98 0x83 0x8D)
        let mut raw = b": 1700000000:0;git status\n: 1700000001:0;echo ".to_vec();
        raw.extend_from_slice(&[
            0x83,
            0xE4 ^ 0x20,
            0x83,
            0xB8 ^ 0x20,
            0x83,
            0xAD ^ 0x20,
            b'\n',
        ]);
        let entries = parse_history(&raw);
        assert_eq!(entries, vec!["git status", "echo 中"]);
    }

    #[test]
    fn suggests_most_recent_match_and_session_override() {
        let dir = tempfile::tempdir().unwrap();
        let hist = dir.path().join("zsh_history");
        fs::write(&hist, ": 1:0;git checkout main\n: 2:0;git commit -m hi\n").unwrap();
        let mut h = History::default();
        assert_eq!(h.suggest(&hist, "git c"), Some("ommit -m hi"));
        assert_eq!(h.suggest(&hist, "git commit -m hi"), None);
        h.push("git checkout dev");
        assert_eq!(h.suggest(&hist, "git c"), Some("heckout dev"));

        // Truncating history (e.g. history -c) clears both file and session suggestions.
        fs::write(&hist, "").unwrap();
        assert_eq!(h.suggest(&hist, "git c"), None);

        // Switching HISTFILE isolates suggestions to the new file.
        let hist2 = dir.path().join("zsh_history_2");
        fs::write(&hist2, ": 1:0;cargo test\n").unwrap();
        h.push("git push");
        assert_eq!(h.suggest(&hist2, "git "), None);
        assert_eq!(h.suggest(&hist2, "cargo "), Some("test"));

        // Removing HISTFILE clears cached entries.
        fs::remove_file(&hist2).unwrap();
        assert_eq!(h.suggest(&hist2, "cargo "), None);
    }
}
