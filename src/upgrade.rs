// The latest release asset URL works without a GitHub API token or API quota.
use self_update::{ReleaseAsset, backends::manifest::Update};
use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command, time::Duration};

const MANIFEST: &str = "https://github.com/FeliksLv01/rzsh/releases/latest/download/rzsh.json";
const ASSET: &str = "rzsh-macos-universal";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn select_asset(assets: &[ReleaseAsset]) -> Option<ReleaseAsset> {
    // self_update accepts missing digests by default. Only select checked binaries.
    assets
        .iter()
        .find(|a| {
            a.name() == ASSET
                && a.download_url()
                    .starts_with("https://github.com/FeliksLv01/rzsh/releases/download/v")
                && a.digest().is_some_and(|d| d.starts_with("sha256:"))
        })
        .cloned()
}

fn updater(manifest: &str, current: &str, destination: &Path) -> Result<Update> {
    Ok(Update::configure()
        .manifest_url(manifest)
        .current_version(current)
        .bin_name("rzsh")
        .bin_install_path(destination)
        .asset_matcher(select_asset)
        .verify_release_digest(true)
        .timeout(Duration::from_secs(60))
        .max_download_size(64 * 1024 * 1024)
        .retries(2)
        .no_confirm(true)
        .show_output(false)
        .build()?)
}

pub fn run(check_only: bool) -> Result<()> {
    let current = env!("CARGO_PKG_VERSION");
    let dir = tempfile::tempdir()?;
    let staged = dir.path().join("rzsh");
    let update = updater(MANIFEST, current, &staged)?;
    if check_only {
        if let Some(release) = update.is_update_available()? {
            println!(
                "rzsh {current} → {} available. Run rzsh upgrade.",
                release.version()
            );
        } else {
            println!("rzsh {current} is up to date.");
        }
        return Ok(());
    }

    // Stage outside the live installation. The new installer updates the loader
    // alongside the binary and preserves existing settings.
    let status = update.update()?;
    if status.is_up_to_date() {
        println!("rzsh {current} is up to date.");
        return Ok(());
    }
    let version = status.version();
    // A standalone release asset has no Unix mode bits, unlike a tar archive.
    fs::set_permissions(&staged, fs::Permissions::from_mode(0o700))?;
    let probe = Command::new(&staged).arg("--version").output()?;
    if !probe.status.success()
        || String::from_utf8_lossy(&probe.stdout).trim() != format!("rzsh {version}")
    {
        return Err("downloaded rzsh version does not match the release".into());
    }
    if !Command::new(&staged).arg("install").status()?.success() {
        return Err("rzsh installer failed".into());
    }
    println!("Updated rzsh {current} → {version}.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requires_release_asset_and_digest() {
        let url = format!("https://github.com/FeliksLv01/rzsh/releases/download/v1.0.0/{ASSET}");
        let asset = ReleaseAsset::new(ASSET, url);
        let digest = format!("sha256:{}", "a".repeat(64));
        assert!(select_asset(std::slice::from_ref(&asset)).is_none());
        assert!(
            select_asset(&[
                ReleaseAsset::new(ASSET, "https://example.org/file").with_digest(&digest)
            ])
            .is_none()
        );
        assert!(select_asset(&[asset.with_digest(digest)]).is_some());
    }
}
