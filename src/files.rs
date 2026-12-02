use anyhow::{Context, Result, bail, ensure};
use sha2::{Digest, Sha256};
use std::{
    ffi::OsStr,
    fs, io,
    path::{Component, Path, PathBuf},
    process::Command,
};
use walkdir::{DirEntry, WalkDir};

pub fn git() -> Command {
    let mut cmd = Command::new("git");
    for key in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_COMMON_DIR",
        "GIT_INDEX_FILE",
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
        "GIT_NAMESPACE",
    ] {
        cmd.env_remove(key);
    }
    cmd.env("GIT_OPTIONAL_LOCKS", "0")
        .args(["-c", "core.hooksPath=/dev/null"]);
    cmd
}

pub fn git_root() -> Result<Option<PathBuf>> {
    let out = match git()
        .args(["rev-parse", "--show-toplevel"])
        .env("LC_ALL", "C")
        .output()
    {
        Ok(out) => out,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    if !out.status.success() {
        let msg = String::from_utf8_lossy(&out.stderr);
        ensure!(
            msg.contains("not a git repository"),
            "git rev-parse: {}",
            msg.trim()
        );
        return Ok(None);
    }
    Ok(Some(PathBuf::from(
        std::str::from_utf8(&out.stdout)?.trim_end_matches(['\r', '\n']),
    )))
}

pub fn output(cmd: &mut Command) -> Result<Vec<u8>> {
    let out = cmd.output().context("starting Git")?;
    ensure!(
        out.status.success(),
        "Git failed: {}",
        String::from_utf8_lossy(&out.stderr).trim()
    );
    Ok(out.stdout)
}

pub fn valid_relative(name: &str) -> bool {
    !name.is_empty()
        && !name.contains(['\\', ':', '\0'])
        && !name
            .split('/')
            .any(|p| p.is_empty() || p == "." || p == "..")
        && Path::new(name)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
}

pub fn excluded(name: &str) -> bool {
    name.split('/').any(|part| {
        let p = part.trim_end_matches([' ', '.']).to_ascii_lowercase();
        matches!(
            p.as_str(),
            ".git"
                | ".be4fter"
                | ".be4fter-retired"
                | "node_modules"
                | "target"
                | "dist"
                | "build"
                | ".dart_tool"
                | ".venv"
                | "__pycache__"
                | ".ssh"
                | ".aws"
                | ".gnupg"
                | ".env"
                | ".npmrc"
                | ".pypirc"
                | ".netrc"
                | "_netrc"
                | ".git-credentials"
                | "credentials"
                | "credentials.json"
                | "secrets.json"
                | "id_rsa"
                | "id_ed25519"
                | "id_dsa"
                | "id_ecdsa"
        ) || p.starts_with(".env.")
            || p.ends_with(".pem")
            || p.ends_with(".key")
            || p.ends_with(".p12")
            || p.ends_with(".pfx")
            || p.ends_with(".jks")
            || p.ends_with(".keystore")
    })
}

#[cfg(windows)]
fn linked(m: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    m.file_attributes() & 0x400 != 0
}
#[cfg(not(windows))]
fn linked(m: &fs::Metadata) -> bool {
    m.is_symlink()
}

// Check every ancestor, including Windows junctions, before crossing a filesystem boundary.
pub fn ordinary_path(path: &Path) -> Result<()> {
    for parent in path.ancestors().filter(|p| !p.as_os_str().is_empty()) {
        match fs::symlink_metadata(parent) {
            Ok(m) => ensure!(
                !linked(&m),
                "linked path is outside the managed file set: {}",
                parent.display()
            ),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}

pub fn mode(m: &fs::Metadata) -> &'static str {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if m.permissions().mode() & 0o111 != 0 {
            return "100755";
        }
    }
    let _ = m;
    "100644"
}

fn name(path: &Path) -> Result<String> {
    let raw = path.to_str().context("file name is not UTF-8")?;
    let s = if cfg!(windows) {
        raw.replace('\\', "/")
    } else {
        raw.to_owned()
    };
    ensure!(valid_relative(&s), "unsupported path: {s:?}");
    Ok(s)
}

fn visit(entry: &DirEntry) -> bool {
    let p = entry.path();
    if entry.depth() == 0 {
        return true;
    }
    let part = entry.file_name().to_string_lossy();
    !(excluded(&part) || entry.file_type().is_dir() && p.join(".git").exists())
}

pub fn inventory() -> Result<Vec<String>> {
    let mut paths = Vec::new();
    if let Some(root) = git_root()? {
        ensure!(
            root.canonicalize()? == std::env::current_dir()?.canonicalize()?,
            "run at the Git worktree root"
        );
        let scratch = tempfile::tempdir()?;
        let data = output(
            git()
                .env("GIT_INDEX_FILE", scratch.path().join("index"))
                .args([
                    "ls-files",
                    "--others",
                    "--exclude-standard",
                    "-z",
                    "--exclude=.be4fter/",
                    "--exclude=target/",
                    "--exclude=node_modules/",
                    "--exclude=build/",
                    "--exclude=dist/",
                ]),
        )?;
        for raw in data.split(|&b| b == 0).filter(|s| !s.is_empty()) {
            let s = std::str::from_utf8(raw).context("file name is not UTF-8")?;
            if s.ends_with('/') || excluded(s) {
                continue;
            }
            ensure!(valid_relative(s), "unsupported path: {s:?}");
            let m = fs::symlink_metadata(s)?;
            if m.is_file() && !linked(&m) {
                ordinary_path(Path::new(s))?;
                paths.push(s.to_owned());
            }
        }
    } else {
        for entry in WalkDir::new(".")
            .follow_links(false)
            .into_iter()
            .filter_entry(visit)
        {
            let entry = entry?;
            if entry.file_type().is_file() {
                let path = entry.path().strip_prefix(".")?;
                ordinary_path(path)?;
                paths.push(name(path)?);
            }
        }
    }
    paths.sort();
    Ok(paths)
}

pub fn file_hash(path: &str) -> Result<sha2::digest::Output<Sha256>> {
    let mut file = fs::File::open(path).with_context(|| format!("reading {path}"))?;
    let mut hash = Sha256::new();
    io::copy(&mut file, &mut hash)?;
    Ok(hash.finalize())
}

pub fn allowed_restore(path: &str) -> Result<()> {
    ensure!(
        valid_relative(path) && !excluded(path),
        "protected path: {path:?}"
    );
    ordinary_path(Path::new(path))?;
    for dir in Path::new(path)
        .ancestors()
        .skip(1)
        .filter(|p| !p.as_os_str().is_empty())
    {
        ensure!(
            !dir.join(".git").exists(),
            "nested Git worktree: {}",
            dir.display()
        );
    }
    let ignored = git()
        .args(["check-ignore", "--no-index", "-q", "--"])
        .arg(OsStr::new(path))
        .status()?;
    match ignored.code() {
        Some(1) => Ok(()),
        Some(0) => bail!("currently ignored path: {path}"),
        _ => bail!("could not check Git ignore rules for {path}"),
    }
}
