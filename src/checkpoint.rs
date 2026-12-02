use crate::files::{allowed_restore, git, git_root, inventory, mode, output};
use anyhow::{Context, Result, bail, ensure};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::Path,
    process::Stdio,
};
use tempfile::{NamedTempFile, tempdir};

const PREFIX: &str = "refs/worktree/be4fter/";
struct Point {
    id: String,
    number: u64,
    commit: String,
    time: String,
    label: String,
}

fn points() -> Result<Vec<Point>> {
    ensure!(git_root()?.is_some(), "checkpoints require a Git worktree");
    let data = output(git().args([
        "for-each-ref",
        "--format=%(refname)%09%(objectname)%09%(creatordate:unix)%09%(contents:subject)",
        PREFIX,
    ]))?;
    let mut rows = Vec::new();
    for line in std::str::from_utf8(&data)?.lines() {
        let mut fields = line.splitn(4, '\t');
        let id = fields
            .next()
            .and_then(|s| s.strip_prefix(PREFIX))
            .context("invalid checkpoint ref")?;
        let number = id
            .strip_prefix("cp-")
            .context("invalid checkpoint ID")?
            .parse()?;
        rows.push(Point {
            id: id.into(),
            number,
            commit: fields.next().context("missing object")?.into(),
            time: fields.next().unwrap_or("").into(),
            label: fields.next().unwrap_or("").into(),
        });
    }
    rows.sort_by_key(|p| p.number);
    Ok(rows)
}

pub fn history(limit: usize) -> Result<()> {
    let rows = points()?;
    if rows.is_empty() {
        println!("No checkpoints yet.");
    }
    for row in rows.iter().rev().take(limit) {
        println!("{}  {}  {}", row.id, row.time, row.label);
    }
    Ok(())
}

fn lookup(id: Option<&str>) -> Result<Point> {
    points()?
        .into_iter()
        .rev()
        .find(|p| id.is_none_or(|id| id == p.id))
        .context("checkpoint not found; see be4fter history")
}

fn line(cmd: &mut std::process::Command) -> Result<String> {
    Ok(String::from_utf8(output(cmd)?)?.trim_end().to_owned())
}

// Git's --stdin-paths accepts C-quoted paths, one per line, including embedded newlines.
fn hash_paths(paths: &[String], store: bool) -> Result<Vec<String>> {
    use std::io::Seek;
    let mut list = tempfile::tempfile()?;
    {
        let mut buf = std::io::BufWriter::new(&mut list);
        for path in paths {
            buf.write_all(b"\"")?;
            for &b in path.as_bytes() {
                match b {
                    b'"' | b'\\' => buf.write_all(&[b'\\', b])?,
                    0..=31 | 127 => write!(buf, "\\{b:03o}")?,
                    _ => buf.write_all(&[b])?,
                }
            }
            buf.write_all(b"\"\n")?;
        }
        buf.flush()?;
    }
    list.rewind()?;
    let mut cmd = git();
    cmd.args(["hash-object", "--no-filters", "--stdin-paths"])
        .stdin(list);
    if store {
        cmd.arg("-w");
    }
    let ids: Vec<_> = String::from_utf8(output(&mut cmd)?)?
        .lines()
        .map(str::to_owned)
        .collect();
    ensure!(
        ids.len() == paths.len(),
        "Git returned an incomplete file list"
    );
    Ok(ids)
}

fn snapshot() -> Result<String> {
    use std::io::Seek;
    let previous = points()?.pop();
    let paths = inventory()?;
    let scratch = tempdir()?;
    let index = scratch.path().join("index");
    let mut records = tempfile::tempfile()?;
    let mut old = match &previous {
        Some(p) => entries(&p.commit)?,
        None => Tree::new(),
    };
    let ids = hash_paths(&paths, previous.is_none())?;
    let mut updates = Vec::new();
    let mut changed = Vec::new();
    for (path, oid) in paths.into_iter().zip(ids) {
        let current_mode = mode(&fs::metadata(&path)?);
        let known = old.remove(&path);
        if let Some(prior) = &known
            && prior.oid == oid
            && prior.mode == current_mode
        {
            continue;
        }
        if previous.is_some() && known.is_none_or(|b| b.oid != oid) {
            changed.push(path.clone());
        }
        updates.push((path, current_mode, oid));
    }
    if let Some(p) = &previous {
        if updates.is_empty() && old.is_empty() {
            return Ok(format!("{}^{{tree}}", p.commit));
        }
        output(
            git()
                .env("GIT_INDEX_FILE", &index)
                .args(["read-tree", &p.commit]),
        )?;
        let zero = "0".repeat(p.commit.len());
        for path in old.keys() {
            write!(records, "0 {zero}\t{path}\0")?;
        }
    }
    let stored = if changed.is_empty() {
        Vec::new()
    } else {
        hash_paths(&changed, true)?
    };
    let mut written = changed.iter().zip(&stored).peekable();
    for (path, mode, oid) in updates {
        if let Some((p, stored_oid)) = written.next_if(|(p, _)| **p == path) {
            ensure!(stored_oid == &oid, "file changed during checkpoint: {p}");
        }
        write!(records, "{mode} {oid}\t{path}\0")?;
    }
    records.rewind()?;
    output(
        git()
            .env("GIT_INDEX_FILE", &index)
            .args(["update-index", "-z", "--index-info"])
            .stdin(records),
    )?;
    line(git().env("GIT_INDEX_FILE", &index).arg("write-tree"))
}

fn record(tree: &str, label: &str, keep: usize) -> Result<String> {
    ensure!(
        !label.trim().is_empty() && !label.chars().any(char::is_control),
        "supply a single-line checkpoint label"
    );
    let rows = points()?;
    let next = rows
        .last()
        .map_or(0, |p| p.number)
        .checked_add(1)
        .context("checkpoint ID exhausted")?;
    let id = format!("cp-{next:03}");
    let mut cmd = git();
    cmd.env("GIT_AUTHOR_NAME", "Be4fter")
        .env("GIT_AUTHOR_EMAIL", "local@be4fter.invalid")
        .env("GIT_COMMITTER_NAME", "Be4fter")
        .env("GIT_COMMITTER_EMAIL", "local@be4fter.invalid");
    let commit = line(cmd.args([
        "-c",
        "commit.gpgSign=false",
        "commit-tree",
        tree,
        "-m",
        label,
    ]))?;
    output(git().args(["update-ref", &format!("{PREFIX}{id}"), &commit, ""]))?;
    for old in rows.iter().take((rows.len() + 1).saturating_sub(keep)) {
        output(git().args([
            "update-ref",
            "-d",
            &format!("{PREFIX}{}", old.id),
            &old.commit,
        ]))?;
    }
    println!("{id}  {label}");
    Ok(id)
}

pub fn checkpoint(label: &str, keep: usize) -> Result<()> {
    record(&snapshot()?, label, keep)?;
    Ok(())
}

pub fn baseline(keep: usize) -> Result<()> {
    if git_root()?.is_some() && points()?.is_empty() {
        checkpoint("Initial project state", keep)?;
    }
    Ok(())
}

pub fn diff(id: Option<&str>, stat: bool) -> Result<()> {
    let point = lookup(id)?;
    let current = snapshot()?;
    let data = output(git().args([
        "diff",
        if stat { "--stat" } else { "--patch" },
        "--no-color",
        "--no-ext-diff",
        "--no-textconv",
        "--no-renames",
        &point.commit,
        &current,
        "--",
    ]))?;
    std::io::stdout().write_all(&data)?;
    Ok(())
}

#[derive(PartialEq, Eq)]
struct Blob {
    mode: String,
    oid: String,
}
type Tree = BTreeMap<String, Blob>;

fn entries(rev: &str) -> Result<Tree> {
    let mut tree = Tree::new();
    let data = output(git().args(["ls-tree", "-r", "-z", rev]))?;
    for row in data.split(|&b| b == 0).filter(|s| !s.is_empty()) {
        let (meta, path) = std::str::from_utf8(row)?
            .split_once('\t')
            .context("invalid tree entry")?;
        let fields: Vec<_> = meta.split(' ').collect();
        ensure!(
            fields.len() == 3 && matches!(fields[0], "100644" | "100755") && fields[1] == "blob",
            "unsupported object at {path:?}"
        );
        tree.insert(
            path.into(),
            Blob {
                mode: fields[0].into(),
                oid: fields[2].into(),
            },
        );
    }
    Ok(tree)
}

fn check_destination(path: &str, expected: Option<&Blob>) -> Result<()> {
    allowed_restore(path)?;
    let dest = Path::new(path);
    match (fs::symlink_metadata(dest), expected) {
        (Ok(m), Some(blob)) if m.is_file() => {
            let actual = line(git().args(["hash-object", "--no-filters", "--", path]))?;
            ensure!(
                blob.oid == actual && blob.mode == mode(&m),
                "file changed during restore: {path:?}"
            );
        }
        (Err(e), None) if e.kind() == std::io::ErrorKind::NotFound => (),
        _ => bail!("restore conflicts with existing path or concurrent edit: {path:?}"),
    }
    Ok(())
}

fn restore_blob(path: &str, blob: &Blob, previous: Option<&Blob>) -> Result<()> {
    let dest = Path::new(path);
    let parent = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let tmp = NamedTempFile::new_in(parent)?;
    let out = git()
        .args(["cat-file", "blob", &blob.oid])
        .stdout(Stdio::from(tmp.reopen()?))
        .output()?;
    ensure!(
        out.status.success(),
        "cannot read Git object for {path:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let bits = fs::metadata(dest)
            .map(|m| m.permissions().mode() & 0o666)
            .unwrap_or(0o644);
        tmp.as_file().set_permissions(fs::Permissions::from_mode(
            bits | if blob.mode == "100755" { 0o111 } else { 0 },
        ))?;
    }
    tmp.as_file().sync_all()?;
    check_destination(path, previous)?;
    if previous.is_some() {
        tmp.persist(dest)?;
    } else {
        tmp.persist_noclobber(dest)?;
    }
    Ok(())
}

pub fn restore(id: &str, apply: bool, keep: usize, selected: Option<&str>) -> Result<()> {
    if let Some(path) = selected {
        crate::files::allowed_restore(path)?;
    }
    let point = lookup(Some(id))?;
    let tree = snapshot()?;
    let current = entries(&tree)?;
    let target = entries(&point.commit)?;
    let paths: BTreeSet<_> = current
        .keys()
        .chain(target.keys())
        .filter(|p| selected.is_none_or(|s| Path::new(p).starts_with(s)))
        .filter(|p| current.get(*p) != target.get(*p))
        .collect();
    if paths.is_empty() {
        println!("Working files already match {id}.");
        return Ok(());
    }
    for path in &paths {
        let action = match (current.contains_key(*path), target.contains_key(*path)) {
            (true, true) => "replace",
            (true, false) => "remove",
            _ => "create",
        };
        println!("{action} {path:?}");
        check_destination(path, current.get(*path))?;
    }
    if !apply {
        println!("Preview only. Apply with the same selection and --apply.");
        return Ok(());
    }
    let backup = record(&tree, &format!("Before restoring {id}"), keep)?;
    for path in paths {
        let restored = if let Some(blob) = target.get(path) {
            restore_blob(path, blob, current.get(path))
        } else {
            check_destination(path, current.get(path)).and_then(|()| Ok(fs::remove_file(path)?))
        };
        restored.with_context(|| {
            format!("restore stopped at {path:?}; pre-restore files are in {backup}")
        })?;
    }
    println!("Restored {id}. Recovery point: {backup}.");
    Ok(())
}
