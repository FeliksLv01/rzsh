use std::{env, path::Path};
use std::{
    sync::{Arc, OnceLock, mpsc},
    time::{Duration, Instant},
};

fn visible(text: &str) -> String {
    text.chars()
        .map(|ch| if ch.is_control() { '�' } else { ch })
        .collect::<String>()
        .replace('%', "%%")
}

fn color(s: &str) -> String {
    format!("%{{\x1b[{s}m%}}")
}

pub fn left(ok: bool, pwd: &Path) -> String {
    let home = env::var_os("HOME");
    let dir = if home.as_deref() == Some(pwd.as_os_str()) {
        "~".to_string()
    } else {
        pwd.file_name()
            .unwrap_or(pwd.as_os_str())
            .to_string_lossy()
            .into_owned()
    };
    format!(
        "{}%1{{➜%}}  {}{}{} ",
        color(if ok { "01;32" } else { "01;31" }),
        color("36"),
        visible(&dir),
        color("00")
    )
}

fn suffix(name: &str, dirty: bool) -> String {
    let marker = if dirty {
        format!(" {}%1{{✗%}}", color("33"))
    } else {
        String::new()
    };
    format!(
        "{}git:({}{}{}){}{} ",
        color("01;34"),
        color("31"),
        visible(name),
        color("34"),
        marker,
        color("00")
    )
}

// One discovery and one status walk per refresh. Only the first change matters.
fn scan(
    untracked: bool,
    branch: &OnceLock<(String, Duration)>,
    start: Instant,
) -> Result<bool, Box<dyn std::error::Error>> {
    let repo = gix::discover_with_environment_overrides(".")?;
    let config = repo.config_snapshot();
    if config.boolean("oh-my-zsh.hide-info") == Some(true) {
        return Ok(false);
    }
    let name = if let Some(reference) = repo.head_name()? {
        reference.shorten().to_string()
    } else {
        let commit = repo.head_commit()?;
        commit
            .describe()
            .names(gix::commit::describe::SelectRef::AllTags)
            .max_candidates(0)
            .id_as_fallback(true)
            .format()?
            .to_string()
    };
    let _ = branch.set((name, start.elapsed()));
    if repo.is_bare() || config.boolean("oh-my-zsh.hide-dirty") == Some(true) {
        return Ok(false);
    }
    let mut status = repo
        .status(gix::progress::Discard)?
        .tree_index_track_renames(gix::status::tree_index::TrackRenames::Disabled)
        .index_worktree_rewrites(None)
        .index_worktree_options_mut(|opts| {
            if let Some(walk) = opts.dirwalk_options.as_mut() {
                walk.set_empty_patterns_match_prefix(false);
            }
        });
    if !untracked {
        status = status.untracked_files(gix::status::UntrackedFiles::None);
    }
    let mut changes = status.into_iter(Vec::new())?;
    Ok(changes.next().transpose()?.is_some())
}

pub struct Git {
    pub text: String,
    pub branch_time: Option<Duration>,
    pub elapsed: Duration,
    pub timed_out: bool,
}

// The renderer runs in a short-lived child. A hard deadline bounds even a
// blocked filesystem call; the OS reclaims unfinished work when main returns.
pub fn git(untracked: bool, timeout_ms: u64) -> Git {
    let start = Instant::now();
    let branch = Arc::new(OnceLock::new());
    let worker_branch = branch.clone();
    let (tx, rx) = mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let result = scan(untracked, &worker_branch, start).ok();
        let _ = tx.send(result);
    });
    let remaining = Duration::from_millis(timeout_ms).saturating_sub(start.elapsed());
    let result = rx.recv_timeout(remaining);
    let timed_out = matches!(result, Err(mpsc::RecvTimeoutError::Timeout));
    let dirty = result.ok().flatten();
    let text = match (branch.get(), dirty) {
        (Some((name, _)), Some(flag)) => suffix(name, flag),
        (Some((name, _)), None) => {
            format!("{}{}?{} ", suffix(name, false), color("33"), color("00"))
        }
        _ => String::new(),
    };
    Git {
        text,
        branch_time: branch.get().map(|(_, t)| *t),
        elapsed: start.elapsed(),
        timed_out,
    }
}

#[test]
fn render() {
    assert!(left(false, Path::new("/tmp/test")).contains("01;31"));
    assert!(left(true, Path::new("/tmp/test")).contains("01;32"));
    assert!(suffix("work%f", true).contains("work%%f"));
    assert!(!suffix("main", false).contains('✗'));
    assert_eq!(visible("a\nb\x1b"), "a�b�");
}
