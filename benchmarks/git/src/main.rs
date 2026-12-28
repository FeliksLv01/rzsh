use std::time::Instant;
fn main() {
    let backend = std::env::args().nth(1).unwrap();
    let start = Instant::now();
    let dirty = match backend.as_str() {
        "libgit2" => {
            let repo = git2::Repository::discover(".").unwrap();
            let mut opts = git2::StatusOptions::new();
            opts.include_untracked(true)
                .update_index(false)
                .recurse_untracked_dirs(false);
            !repo.statuses(Some(&mut opts)).unwrap().is_empty()
        }
        "gix" => {
            let repo = gix::discover(".").unwrap();
            let mut iter = repo
                .status(gix::progress::Discard)
                .unwrap()
                .untracked_files(gix::status::UntrackedFiles::Collapsed)
                .tree_index_track_renames(gix::status::tree_index::TrackRenames::Disabled)
                .index_worktree_rewrites(None)
                .into_iter(Vec::new())
                .unwrap();
            iter.next().transpose().unwrap().is_some()
        }
        _ => panic!(),
    };
    println!("{} {}", dirty, start.elapsed().as_micros());
}
