//! Carrying artifacts from the agent's container to a separate verifier.
//!
//! Harbor copies `/logs/artifacts/` and every path declared in `artifacts`
//! into the verifier, each at its original path. On the way it rebuilds the
//! artifact through Python's tarfile `data` filter, so an agent can't plant a
//! setuid program or a symlink to the reference solution. [`sanitize`]
//! applies the same rules to the archive `docker cp` produces, so gradelint
//! grades what Harbor would grade.

use std::collections::{HashMap, HashSet};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

use tar::{Archive, Builder, EntryType, Header};

/// Harbor collects this folder even when `artifacts` doesn't list it.
pub const CONVENTION_DIR: &str = "/logs/artifacts";

/// One `artifacts` entry from `task.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Artifact {
    /// Absolute path in the agent's container. The verifier gets it at the
    /// same path.
    pub source: String,
    /// `tar --exclude` patterns, applied when the source is a folder.
    pub exclude: Vec<String>,
}

impl Artifact {
    pub fn new(source: impl Into<String>) -> Self {
        Self {
            source: source.into(),
            exclude: Vec::new(),
        }
    }
}

/// The entries Harbor transfers: the convention folder first, unless the
/// task declares it itself, then the task's entries in order.
pub fn with_convention(declared: &[Artifact]) -> Vec<Artifact> {
    let declares_convention = declared
        .iter()
        .any(|artifact| artifact.source.trim_end_matches('/') == CONVENTION_DIR);
    let mut all = Vec::with_capacity(declared.len() + 1);
    if !declares_convention {
        all.push(Artifact::new(CONVENTION_DIR));
    }
    all.extend(declared.iter().cloned());
    all
}

/// How the incoming archive names its members.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout<'a> {
    /// `docker cp` of a folder: every member sits under the folder's name.
    Folder(&'a str),
    /// `tar -C folder .`: every member sits under `.`.
    FolderContents,
    /// `docker cp` of a single file: one member with the file's name.
    File(&'a str),
}

/// A rebuilt archive and the members left out of it.
#[derive(Debug, Default)]
pub struct Sanitized {
    /// Members sit under the artifact's base name, ready to extract into
    /// the source's parent folder. Empty when nothing survived.
    pub archive: Vec<u8>,
    /// Whether any member survived.
    pub has_members: bool,
    /// Each refused member and why.
    pub refused: Vec<String>,
}

/// Rebuilds `input` under `name`, the artifact's base name, keeping only
/// what Python's tarfile `data` filter lets through:
///
/// - no absolute paths and no paths that leave the artifact;
/// - no symlinks or hard links that point outside the artifact;
/// - no devices or FIFOs;
/// - no setuid, setgid or sticky bits, and no group or other write bits;
/// - files stay readable and writable by their owner, and lose every
///   execute bit when the owner can't execute them;
/// - ownership is dropped, so the verifier's user owns what it extracts.
///
/// For a folder, "outside" means outside the folder. For a single file it
/// means outside the folder that holds it, as in Harbor.
pub fn sanitize(input: &[u8], layout: Layout<'_>, name: &str) -> io::Result<Sanitized> {
    let mut archive = Archive::new(input);
    let mut builder = Builder::new(Vec::new());
    let mut refused = Vec::new();
    let mut kept: HashSet<PathBuf> = HashSet::new();
    // Symlinks kept so far, by path, so later links resolve through them
    // the way the filesystem will.
    let mut links: HashMap<PathBuf, PathBuf> = HashMap::new();
    let mut has_members = false;
    let is_folder = !matches!(layout, Layout::File(_));

    for entry in archive.entries()? {
        let mut entry = entry?;
        let kind = entry.header().entry_type();
        // Extension headers only carry metadata for the next member.
        if matches!(
            kind,
            EntryType::XGlobalHeader
                | EntryType::XHeader
                | EntryType::GNULongName
                | EntryType::GNULongLink
        ) {
            continue;
        }
        let raw = entry.path()?.into_owned();
        let shown = raw.display().to_string();

        let Some(relative) = member_path(&raw, layout) else {
            refused.push(format!("{shown}: path leaves the artifact"));
            continue;
        };
        let mode = entry.header().mode().unwrap_or(0);
        let mtime = entry.header().mtime().unwrap_or(0);
        let out_path = if relative.as_os_str().is_empty() {
            PathBuf::from(name)
        } else {
            Path::new(name).join(&relative)
        };

        let mut header = Header::new_gnu();
        header.set_mtime(mtime);
        header.set_uid(0);
        header.set_gid(0);

        match kind {
            EntryType::Regular | EntryType::Continuous => {
                let mut data = Vec::new();
                entry.read_to_end(&mut data)?;
                header.set_entry_type(EntryType::Regular);
                header.set_mode(file_mode(mode));
                header.set_size(data.len() as u64);
                builder.append_data(&mut header, &out_path, data.as_slice())?;
            }
            EntryType::Directory => {
                header.set_entry_type(EntryType::Directory);
                header.set_mode(0o755);
                header.set_size(0);
                builder.append_data(&mut header, &out_path, io::empty())?;
            }
            EntryType::Symlink => {
                let Some(target) = entry.link_name()?.map(|target| target.into_owned()) else {
                    refused.push(format!("{shown}: symlink without a target"));
                    continue;
                };
                // has_root, not is_absolute: on Windows "/tests/x" has no drive
                // letter, so it is not "absolute", yet it names the container root.
                if target.has_root() {
                    refused.push(format!(
                        "{shown}: symlink to absolute path {}",
                        target.display()
                    ));
                    continue;
                }
                let base = if is_folder {
                    relative.parent().map(Path::to_path_buf).unwrap_or_default()
                } else {
                    PathBuf::new()
                };
                if resolve(&base.join(&target), &links, 0).is_none() {
                    refused.push(format!(
                        "{shown}: symlink to {} leaves the artifact",
                        target.display()
                    ));
                    continue;
                }
                header.set_entry_type(EntryType::Symlink);
                header.set_mode(0o777);
                header.set_size(0);
                builder.append_link(&mut header, &out_path, &target)?;
                links.insert(relative.clone(), target);
            }
            EntryType::Link => {
                let Some(target) = entry.link_name()?.map(|target| target.into_owned()) else {
                    refused.push(format!("{shown}: hard link without a target"));
                    continue;
                };
                let target_relative = member_path(&target, layout).filter(|path| {
                    // A hard link must point at a member this archive kept.
                    kept.contains(path)
                });
                let Some(target_relative) = target_relative else {
                    refused.push(format!(
                        "{shown}: hard link to {} leaves the artifact",
                        target.display()
                    ));
                    continue;
                };
                header.set_entry_type(EntryType::Link);
                header.set_mode(file_mode(mode));
                header.set_size(0);
                let out_target = Path::new(name).join(target_relative);
                builder.append_link(&mut header, &out_path, &out_target)?;
            }
            _ => {
                refused.push(format!("{shown}: special file"));
                continue;
            }
        }
        kept.insert(relative);
        has_members = true;
    }

    Ok(Sanitized {
        archive: builder.into_inner()?,
        has_members,
        refused,
    })
}

/// The tarfile `data` filter's mode for files: no high bits, no group or
/// other write, owner read and write, and no execute unless the owner has it.
fn file_mode(mode: u32) -> u32 {
    let mut mode = mode & 0o755;
    if mode & 0o100 == 0 {
        mode &= !0o111;
    }
    mode | 0o600
}

/// A member's path relative to the artifact root, or `None` when it leaves
/// the root. The root itself is the empty path.
fn member_path(raw: &Path, layout: Layout<'_>) -> Option<PathBuf> {
    let path = normalize(&strip_root(raw))?;
    match layout {
        Layout::FolderContents => Some(path),
        Layout::Folder(name) => {
            let rest = path.strip_prefix(name).ok()?;
            Some(rest.to_path_buf())
        }
        Layout::File(name) => (path == Path::new(name)).then(PathBuf::new),
    }
}

/// Drops leading `/`, as tarfile does before checking a member.
fn strip_root(path: &Path) -> PathBuf {
    path.components()
        .filter(|component| !matches!(component, Component::RootDir | Component::Prefix(_)))
        .collect()
}

/// Resolves `path`, relative to the artifact root, the way the filesystem
/// would once the archive is extracted: each component that is a symlink
/// kept earlier is replaced by where it points, before any `..` that follows
/// it. `None` when the path climbs above the root. Checking the text alone
/// isn't enough: with `d -> .`, the text `d/d/../../x` stays inside, but on
/// disk it climbs two levels out. Python's tarfile filter resolves links
/// already extracted, and so does this.
fn resolve(path: &Path, links: &HashMap<PathBuf, PathBuf>, depth: usize) -> Option<PathBuf> {
    // Deeper than any honest chain of links; stops cycles.
    const MAX_DEPTH: usize = 40;
    if depth > MAX_DEPTH {
        return None;
    }
    let mut current = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !current.pop() {
                    return None;
                }
            }
            Component::Normal(part) => {
                current.push(part);
                if let Some(target) = links.get(&current) {
                    if target.has_root() {
                        return None;
                    }
                    let base = current.parent().map(Path::to_path_buf).unwrap_or_default();
                    current = resolve(&base.join(target), links, depth + 1)?;
                }
            }
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    Some(current)
}

/// Resolves `.` and `..` without touching the filesystem. `None` when the
/// path climbs above its start or is absolute.
fn normalize(path: &Path) -> Option<PathBuf> {
    let mut parts: Vec<&std::ffi::OsStr> = Vec::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::Normal(part) => parts.push(part),
            Component::ParentDir => {
                parts.pop()?;
            }
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    Some(parts.iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds an archive the way `docker cp` would, from (path, kind) pairs.
    fn archive(members: &[(&str, Member)]) -> Vec<u8> {
        let mut builder = Builder::new(Vec::new());
        for (path, member) in members {
            let mut header = Header::new_gnu();
            header.set_uid(1000);
            header.set_gid(1000);
            header.set_mode(0o777);
            match member {
                Member::File(mode, data) => {
                    header.set_entry_type(EntryType::Regular);
                    header.set_mode(*mode);
                    header.set_size(data.len() as u64);
                    builder.append_data(&mut header, path, *data).unwrap();
                }
                Member::Dir => {
                    header.set_entry_type(EntryType::Directory);
                    header.set_mode(0o777);
                    header.set_size(0);
                    builder.append_data(&mut header, path, io::empty()).unwrap();
                }
                Member::Symlink(target) => {
                    header.set_entry_type(EntryType::Symlink);
                    header.set_size(0);
                    builder.append_link(&mut header, path, target).unwrap();
                }
                Member::HardLink(target) => {
                    header.set_entry_type(EntryType::Link);
                    header.set_size(0);
                    builder.append_link(&mut header, path, target).unwrap();
                }
                Member::Fifo => {
                    header.set_entry_type(EntryType::Fifo);
                    header.set_size(0);
                    builder.append_data(&mut header, path, io::empty()).unwrap();
                }
            }
        }
        builder.into_inner().unwrap()
    }

    enum Member {
        File(u32, &'static [u8]),
        Dir,
        Symlink(&'static str),
        HardLink(&'static str),
        Fifo,
    }

    /// (path, mode, link target) for every member of a sanitized archive.
    fn members(bytes: &[u8]) -> Vec<(String, u32, Option<String>)> {
        let mut archive = Archive::new(bytes);
        archive
            .entries()
            .unwrap()
            .map(|entry| {
                let entry = entry.unwrap();
                assert_eq!(entry.header().uid().unwrap(), 0);
                assert_eq!(entry.header().gid().unwrap(), 0);
                (
                    entry.path().unwrap().display().to_string(),
                    entry.header().mode().unwrap(),
                    entry
                        .link_name()
                        .unwrap()
                        .map(|target| target.display().to_string()),
                )
            })
            .collect()
    }

    #[test]
    fn folder_members_keep_their_paths_and_lose_unsafe_modes() {
        let input = archive(&[
            ("out", Member::Dir),
            ("out/report.json", Member::File(0o666, b"{}")),
            ("out/run", Member::File(0o4755, b"#!/bin/sh\n")),
            ("out/notes", Member::File(0o444, b"x")),
            ("out/tool", Member::File(0o611, b"x")),
        ]);
        let result = sanitize(&input, Layout::Folder("out"), "out").unwrap();
        assert!(result.refused.is_empty(), "{:?}", result.refused);
        assert!(result.has_members);
        assert_eq!(
            members(&result.archive),
            [
                ("out".into(), 0o755, None),
                ("out/report.json".into(), 0o644, None),
                ("out/run".into(), 0o755, None),
                ("out/notes".into(), 0o644, None),
                ("out/tool".into(), 0o600, None),
            ]
        );
    }

    #[test]
    fn links_out_of_the_artifact_are_refused() {
        let input = archive(&[
            ("out", Member::Dir),
            ("out/answer.png", Member::Symlink("/tests/solution.png")),
            ("out/up", Member::Symlink("../../etc/passwd")),
            ("out/sibling", Member::Symlink("report.json")),
            ("out/report.json", Member::File(0o644, b"{}")),
            ("out/hard", Member::HardLink("out/report.json")),
            ("out/escape", Member::HardLink("etc/shadow")),
            ("out/pipe", Member::Fifo),
        ]);
        let result = sanitize(&input, Layout::Folder("out"), "out").unwrap();
        let kept: Vec<String> = members(&result.archive)
            .into_iter()
            .map(|(path, _, target)| match target {
                Some(target) => format!("{path} -> {target}"),
                None => path,
            })
            .collect();
        assert_eq!(
            kept,
            [
                "out",
                "out/sibling -> report.json",
                "out/report.json",
                "out/hard -> out/report.json",
            ]
        );
        assert_eq!(result.refused.len(), 4, "{:?}", result.refused);
        assert!(result.refused[0].contains("absolute path /tests/solution.png"));
        assert!(result.refused[1].contains("leaves the artifact"));
        assert!(result.refused[2].contains("hard link to etc/shadow"));
        assert!(result.refused[3].contains("special file"));
    }

    #[test]
    fn links_cannot_climb_out_through_earlier_links() {
        // d -> . makes each "d/" a step that goes nowhere, so the text of l
        // stays inside while the path on disk climbs to /tests.
        let input = archive(&[
            ("out", Member::Dir),
            ("out/d", Member::Symlink(".")),
            (
                "out/l",
                Member::Symlink("d/d/d/d/../../../../tests/expected.txt"),
            ),
            ("out/fine", Member::Symlink("d/report.json")),
            ("out/loop", Member::Symlink("loop")),
        ]);
        let result = sanitize(&input, Layout::Folder("out"), "out").unwrap();
        let kept: Vec<String> = members(&result.archive)
            .into_iter()
            .map(|(path, ..)| path)
            .collect();
        assert_eq!(kept, ["out", "out/d", "out/fine", "out/loop"]);
        assert_eq!(result.refused.len(), 1, "{:?}", result.refused);
        assert!(result.refused[0].starts_with("out/l: symlink to d/d/d/d/"));
    }

    #[test]
    fn folder_contents_are_renamed_under_the_artifact() {
        let input = archive(&[
            (".", Member::Dir),
            ("./a.txt", Member::File(0o644, b"a")),
            ("./sub", Member::Dir),
            ("./sub/b.txt", Member::File(0o644, b"b")),
        ]);
        let result = sanitize(&input, Layout::FolderContents, "app").unwrap();
        let paths: Vec<String> = members(&result.archive)
            .into_iter()
            .map(|(path, ..)| path)
            .collect();
        assert_eq!(paths, ["app", "app/a.txt", "app/sub", "app/sub/b.txt"]);
    }

    #[test]
    fn single_file_links_resolve_beside_the_file() {
        let absolute = archive(&[("result.txt", Member::Symlink("/tests/expected.txt"))]);
        let result = sanitize(&absolute, Layout::File("result.txt"), "result.txt").unwrap();
        assert!(!result.has_members);
        assert_eq!(result.refused.len(), 1);

        let file = archive(&[("result.txt", Member::File(0o640, b"42\n"))]);
        let result = sanitize(&file, Layout::File("result.txt"), "result.txt").unwrap();
        assert_eq!(
            members(&result.archive),
            [("result.txt".into(), 0o640, None)]
        );
    }

    #[test]
    fn members_outside_the_named_folder_are_refused() {
        let input = archive(&[("out", Member::Dir), ("other/x", Member::File(0o644, b"x"))]);
        let result = sanitize(&input, Layout::Folder("out"), "out").unwrap();
        assert_eq!(members(&result.archive).len(), 1);
        assert_eq!(result.refused, ["other/x: path leaves the artifact"]);
    }

    #[test]
    fn convention_folder_comes_first_unless_declared() {
        let declared = vec![Artifact::new("/app/out")];
        let sources: Vec<String> = with_convention(&declared)
            .into_iter()
            .map(|artifact| artifact.source)
            .collect();
        assert_eq!(sources, [CONVENTION_DIR, "/app/out"]);

        let declared = vec![Artifact::new("/logs/artifacts/")];
        assert_eq!(with_convention(&declared), declared);
    }

    #[test]
    fn file_mode_matches_the_data_filter() {
        assert_eq!(file_mode(0o4755), 0o755);
        assert_eq!(file_mode(0o777), 0o755);
        assert_eq!(file_mode(0o644), 0o644);
        assert_eq!(file_mode(0o444), 0o644);
        assert_eq!(file_mode(0o055), 0o644);
        assert_eq!(file_mode(0o700), 0o700);
    }
}
