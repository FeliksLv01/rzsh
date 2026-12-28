use std::{
    env,
    io::{self, Write},
    process::{Command, Stdio},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn open_repo() -> Option<gix::Repository> {
    gix::discover_with_environment_overrides(".").ok()
}

fn current_branch() -> Option<String> {
    let repo = open_repo()?;
    if let Ok(Some(name)) = repo.head_name() {
        return Some(name.shorten().to_string());
    }
    let id = repo.head_id().ok()?;
    Some(
        id.shorten()
            .map(|p| p.to_string())
            .unwrap_or_else(|_| id.to_string()),
    )
}

fn main_branch() -> Option<(String, bool)> {
    let repo = open_repo()?;
    for prefix in ["refs/heads", "refs/remotes/origin", "refs/remotes/upstream"] {
        for branch in ["main", "trunk", "mainline", "default", "stable", "master"] {
            if repo
                .try_find_reference(&format!("{prefix}/{branch}"))
                .ok()
                .flatten()
                .is_some()
            {
                return Some((branch.to_string(), true));
            }
        }
    }
    for remote in ["origin", "upstream"] {
        if let Ok(Some(reference)) = repo.try_find_reference(&format!("refs/remotes/{remote}/HEAD"))
            && let Some(target) = reference.target().try_name()
        {
            let full = target.as_bstr().to_string();
            let prefix = format!("refs/remotes/{remote}/");
            if let Some(branch) = full.strip_prefix(&prefix) {
                return Some((branch.to_string(), true));
            }
        }
    }
    Some(("master".to_string(), false))
}

fn develop_branch() -> Option<(String, bool)> {
    let repo = open_repo()?;
    for branch in ["dev", "devel", "develop", "development"] {
        if repo
            .try_find_reference(&format!("refs/heads/{branch}"))
            .ok()
            .flatten()
            .is_some()
        {
            return Some((branch.to_string(), true));
        }
    }
    Some(("develop".to_string(), false))
}

fn run_git<I, S>(args: I) -> io::Result<i32>
where
    I: IntoIterator<Item = S>,
    S: AsRef<std::ffi::OsStr>,
{
    let status = Command::new("git").args(args).status()?;
    Ok(status.code().unwrap_or(1))
}

fn copy_to_clipboard(text: &str) -> Result<i32> {
    let candidates: &[(&str, &[&str])] = if cfg!(target_os = "macos") {
        &[("pbcopy", &[])]
    } else {
        &[
            ("wl-copy", &[]),
            ("xclip", &["-selection", "clipboard"]),
            ("xsel", &["--clipboard", "--input"]),
            ("pbcopy", &[]),
        ]
    };
    for &(cmd, args) in candidates {
        if let Ok(mut child) = Command::new(cmd).args(args).stdin(Stdio::piped()).spawn() {
            if let Some(mut stdin) = child.stdin.take() {
                stdin.write_all(text.as_bytes())?;
            }
            return Ok(child.wait()?.code().unwrap_or(1));
        }
    }
    Err("no clipboard command found".into())
}

pub fn run(args: &[String]) -> Result<i32> {
    let sub = args.first().map(String::as_str).unwrap_or("");
    let rest = args.get(1..).unwrap_or(&[]);
    match sub {
        "current-branch" => match current_branch() {
            Some(b) => {
                println!("{b}");
                Ok(0)
            }
            None => Ok(1),
        },
        "main-branch" => match main_branch() {
            Some((b, found)) => {
                println!("{b}");
                Ok(if found { 0 } else { 1 })
            }
            None => Ok(0),
        },
        "develop-branch" => match develop_branch() {
            Some((b, found)) => {
                println!("{b}");
                Ok(if found { 0 } else { 1 })
            }
            None => Ok(0),
        },
        "wip" => {
            if let Some(repo) = open_repo()
                && let Ok(commit) = repo.head_commit()
                && let Ok(raw) = commit.message_raw()
                && raw.to_string().contains("--wip--")
            {
                println!("WIP!!");
                return Ok(0);
            }
            Ok(1)
        }
        "copy-branch" => {
            let Some(branch) = current_branch() else {
                return Ok(1);
            };
            copy_to_clipboard(&branch)
        }
        "rename" => {
            let [old, new] = rest else {
                eprintln!("Usage: grename old_branch new_branch");
                return Ok(1);
            };
            let code = run_git(["branch", "-m", old, new])?;
            if code != 0 {
                return Ok(code);
            }
            if run_git(["push", "origin", &format!(":{old}")])? == 0 {
                return Ok(run_git(["push", "--set-upstream", "origin", new])?);
            }
            Ok(0)
        }
        "unwip-all" => {
            let out = Command::new("git")
                .args([
                    "log",
                    "--grep=--wip--",
                    "--invert-grep",
                    "--max-count=1",
                    "--format=format:%H",
                ])
                .output()?;
            let commit = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let head_out = Command::new("git").args(["rev-parse", "HEAD"]).output()?;
            let head = String::from_utf8_lossy(&head_out.stdout).trim().to_string();
            if !commit.is_empty() && commit != head {
                return Ok(run_git(["reset", &commit])?);
            }
            Ok(0)
        }
        "bda" => {
            let main = main_branch().map(|(b, _)| b).unwrap_or_default();
            let dev = develop_branch().map(|(b, _)| b).unwrap_or_default();
            let out = Command::new("git")
                .args(["branch", "--no-color", "--merged"])
                .output()?;
            let mut to_delete = vec!["branch".to_string(), "--delete".to_string()];
            for line in String::from_utf8_lossy(&out.stdout).lines() {
                if line.starts_with('*') || line.starts_with('+') {
                    continue;
                }
                let b = line.trim();
                if !b.is_empty() && b != main && b != dev {
                    to_delete.push(b.to_string());
                }
            }
            if to_delete.len() > 2 {
                let _ = run_git(&to_delete);
            }
            Ok(0)
        }
        "bds" => {
            let default_branch = match main_branch() {
                Some((b, true)) => b,
                _ => match develop_branch() {
                    Some((b, _)) => b,
                    None => return Ok(1),
                },
            };
            let out = Command::new("git")
                .args(["for-each-ref", "refs/heads/", "--format=%(refname:short)"])
                .output()?;
            for branch in String::from_utf8_lossy(&out.stdout).lines() {
                let mb = Command::new("git")
                    .args(["merge-base", &default_branch, branch])
                    .output()?;
                let merge_base = String::from_utf8_lossy(&mb.stdout).trim().to_string();
                if merge_base.is_empty() {
                    continue;
                }
                let ct = Command::new("git")
                    .args([
                        "commit-tree",
                        &format!("{branch}^{{tree}}"),
                        "-p",
                        &merge_base,
                        "-m",
                        "_",
                    ])
                    .output()?;
                let tree_commit = String::from_utf8_lossy(&ct.stdout).trim().to_string();
                if tree_commit.is_empty() {
                    continue;
                }
                let cherry = Command::new("git")
                    .args(["cherry", &default_branch, &tree_commit])
                    .output()?;
                if String::from_utf8_lossy(&cherry.stdout).starts_with('-') {
                    let _ = run_git(["branch", "-D", branch]);
                }
            }
            Ok(0)
        }
        "dv" => {
            let mut diff = Command::new("git")
                .arg("diff")
                .arg("-w")
                .args(rest)
                .stdout(Stdio::piped())
                .spawn()?;
            let stdout = diff.stdout.take().ok_or("no stdout")?;
            let pager = env::var("VIEWER").unwrap_or_else(|_| "view".to_string());
            let mut viewer = Command::new(pager)
                .arg("-")
                .stdin(Stdio::from(stdout))
                .spawn()?;
            let _ = diff.wait()?;
            Ok(viewer.wait()?.code().unwrap_or(1))
        }
        "dnolock" => {
            let mut cmd_args = vec!["diff".to_string()];
            cmd_args.extend(rest.iter().cloned());
            cmd_args.push(":(exclude)package-lock.json".to_string());
            cmd_args.push(":(exclude)*.lock".to_string());
            Ok(run_git(&cmd_args)?)
        }
        "log-prettily" => {
            if let Some(fmt) = rest.first().filter(|s| !s.is_empty()) {
                return Ok(run_git(["log", &format!("--pretty={fmt}")])?);
            }
            Ok(0)
        }
        "ggu" => {
            let target = if rest.len() == 1 {
                rest[0].clone()
            } else {
                current_branch().unwrap_or_default()
            };
            Ok(run_git(["pull", "--rebase", "origin", &target])?)
        }
        "ggl" => {
            if rest.len() > 1 {
                let mut cmd_args = vec!["pull".to_string(), "origin".to_string()];
                cmd_args.extend(rest.iter().cloned());
                Ok(run_git(&cmd_args)?)
            } else {
                let target = rest
                    .first()
                    .cloned()
                    .or_else(current_branch)
                    .unwrap_or_default();
                Ok(run_git(["pull", "origin", &target])?)
            }
        }
        "ggf" => {
            let target = if rest.len() == 1 {
                rest[0].clone()
            } else {
                current_branch().unwrap_or_default()
            };
            Ok(run_git(["push", "--force", "origin", &target])?)
        }
        "ggfl" => {
            let target = if rest.len() == 1 {
                rest[0].clone()
            } else {
                current_branch().unwrap_or_default()
            };
            Ok(run_git(["push", "--force-with-lease", "origin", &target])?)
        }
        "ggp" => {
            if rest.len() > 1 {
                let mut cmd_args = vec!["push".to_string(), "origin".to_string()];
                cmd_args.extend(rest.iter().cloned());
                Ok(run_git(&cmd_args)?)
            } else {
                let target = rest
                    .first()
                    .cloned()
                    .or_else(current_branch)
                    .unwrap_or_default();
                Ok(run_git(["push", "origin", &target])?)
            }
        }
        "ggpnp" => {
            let mut ggl_args = vec!["ggl".to_string()];
            ggl_args.extend(rest.iter().cloned());
            let code = run(&ggl_args)?;
            if code != 0 {
                return Ok(code);
            }
            let mut ggp_args = vec!["ggp".to_string()];
            ggp_args.extend(rest.iter().cloned());
            run(&ggp_args)
        }
        _ => Err(format!("unknown git subcommand: {sub}").into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gix_helpers_on_temp_repo() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        assert!(
            Command::new("git")
                .args(["init", "-q", "-b", "main"])
                .current_dir(p)
                .status()
                .unwrap()
                .success()
        );
        assert!(
            Command::new("git")
                .args(["config", "user.name", "Test"])
                .current_dir(p)
                .status()
                .unwrap()
                .success()
        );
        assert!(
            Command::new("git")
                .args(["config", "user.email", "t@e.org"])
                .current_dir(p)
                .status()
                .unwrap()
                .success()
        );
        std::fs::write(p.join("a"), "hi").unwrap();
        assert!(
            Command::new("git")
                .args(["add", "a"])
                .current_dir(p)
                .status()
                .unwrap()
                .success()
        );
        assert!(
            Command::new("git")
                .args(["commit", "-qm", "--wip-- [skip ci]"])
                .current_dir(p)
                .status()
                .unwrap()
                .success()
        );
        let repo = gix::discover_with_environment_overrides(p).unwrap();
        assert_eq!(
            repo.head_name().unwrap().unwrap().shorten().to_string(),
            "main"
        );
        assert!(
            repo.head_commit()
                .unwrap()
                .message_raw()
                .unwrap()
                .to_string()
                .contains("--wip--")
        );
    }
}
