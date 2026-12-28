//! Real-git integration test for task isolation and merge-back: a worktree on
//! its own branch is created, a commit is made inside it, and the branch is
//! merged back (clean merge and conflict case).

use std::path::Path;
use std::process::Command;

use ah_domain::MergeStatus;
use ah_infra::GitCli;
use ah_ports::GitRunner;

fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_AUTHOR_NAME", "ah-test")
        .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
        .env("GIT_COMMITTER_NAME", "ah-test")
        .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
        .output()
        .expect("git must be installed for this test");
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// Creates a repository with one committed file and returns its path.
fn repo(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("ah-merge-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp repo");
    git(&dir, &["init", "-q", "-b", "main"]);
    std::fs::write(dir.join("shared.txt"), "base\n").expect("write base");
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "init"]);
    dir
}

#[test]
fn worktree_branch_merges_back_and_conflicts_are_reported() {
    let dir = repo("clean");
    let runner = GitCli::new();
    let worktree = std::env::temp_dir().join(format!("ah-wt-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&worktree);

    // Task branch with one commit made inside its worktree.
    runner
        .worktree_add(&dir, &worktree, "ah/demo/a")
        .expect("worktree add");
    std::fs::write(worktree.join("task.txt"), "from task\n").expect("write task file");
    git(&worktree, &["add", "."]);
    git(&worktree, &["commit", "-q", "-m", "task work"]);

    let outcome = runner
        .merge_branch(&dir, "ah/demo/a", "orchestrate(demo): merge task a")
        .expect("merge");
    assert_eq!(outcome.status, MergeStatus::Merged, "{outcome:?}");
    assert!(
        dir.join("task.txt").exists(),
        "task file is in the checkout"
    );
    assert_eq!(
        git(&dir, &["log", "--oneline", "-1"])
            .trim()
            .split(' ')
            .nth(1),
        Some("orchestrate(demo):"),
        "the merge is recorded as its own commit"
    );

    // Merging again has nothing to do.
    let again = runner
        .merge_branch(&dir, "ah/demo/a", "orchestrate(demo): merge task a")
        .expect("merge again");
    assert_eq!(again.status, MergeStatus::UpToDate, "{again:?}");

    // Conflicting branch: both sides change the same line.
    let conflict_dir = repo("conflict");
    let conflict_wt = std::env::temp_dir().join(format!("ah-wt-c-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&conflict_wt);
    runner
        .worktree_add(&conflict_dir, &conflict_wt, "ah/demo/b")
        .expect("worktree add");
    std::fs::write(conflict_wt.join("shared.txt"), "branch change\n").expect("write branch side");
    git(&conflict_wt, &["add", "."]);
    git(&conflict_wt, &["commit", "-q", "-m", "branch change"]);
    std::fs::write(conflict_dir.join("shared.txt"), "main change\n").expect("write main side");
    git(&conflict_dir, &["add", "."]);
    git(&conflict_dir, &["commit", "-q", "-m", "main change"]);

    let outcome = runner
        .merge_branch(
            &conflict_dir,
            "ah/demo/b",
            "orchestrate(demo): merge task b",
        )
        .expect("conflict is reported, not an error");
    assert_eq!(outcome.status, MergeStatus::Conflict, "{outcome:?}");
    assert_eq!(outcome.files, vec!["shared.txt".to_owned()]);
    // The repository was restored: no merge in progress, content is ours.
    assert!(
        !conflict_dir.join(".git/MERGE_HEAD").exists(),
        "merge must be aborted after a conflict"
    );
    assert_eq!(
        std::fs::read_to_string(conflict_dir.join("shared.txt")).expect("read"),
        "main change\n"
    );

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&worktree);
    let _ = std::fs::remove_dir_all(&conflict_dir);
    let _ = std::fs::remove_dir_all(&conflict_wt);
}
