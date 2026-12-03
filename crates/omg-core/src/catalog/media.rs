use super::*;

/// Videos unchanged this long count as old.
pub const OLD_MEDIA_DAYS: i64 = 90;

pub(crate) const MEDIA_MIN_BYTES: i64 = 10 << 20;

pub(crate) const VIDEO_EXTENSIONS: [&str; 14] = [
    "mov", "mp4", "m4v", "mkv", "avi", "webm", "wmv", "flv", "mpg", "mpeg", "3gp", "mts", "m2ts",
    "vob",
];

/// Folders whose contents belong to an app's library: removing one file breaks the library.
const MEDIA_PACKAGES: [&str; 11] = [
    ".photoslibrary",
    ".musiclibrary",
    ".tvlibrary",
    ".fcpbundle",
    ".imovielibrary",
    ".logicx",
    ".band",
    ".app",
    ".bundle",
    ".photobooth",
    "photo booth library",
];

/// Application data folders whose Chromium, Electron or VS Code caches are rebuilt on next launch.
pub(crate) const APP_CACHE_NAMES: [&str; 10] = [
    "Cache",
    "Code Cache",
    "GPUCache",
    "DawnGraphiteCache",
    "DawnWebGPUCache",
    "GraphiteDawnCache",
    "ShaderCache",
    "GrShaderCache",
    "CachedData",
    "CachedExtensionVSIXs",
];

pub(crate) const APP_DATA_ITEM_MIN_BYTES: i64 = 100 << 20;

/// Tool folders that hold one Git worktree per agent task.
const AGENT_TOOLS: [&str; 4] = [".claude", ".codex", ".cursor", ".gemini"];

pub(crate) fn video(name: &[u8]) -> bool {
    let name = String::from_utf8_lossy(name).to_ascii_lowercase();
    name.rsplit_once('.')
        .is_some_and(|(stem, ext)| !stem.is_empty() && VIDEO_EXTENSIONS.contains(&ext))
}

fn in_package(path: &[u8]) -> bool {
    let parts: Vec<&[u8]> = path.split(|b| *b == b'/').collect();
    parts[..parts.len().saturating_sub(1)].iter().any(|part| {
        let part = policy::fold(&String::from_utf8_lossy(part));
        part.starts_with('.') || MEDIA_PACKAGES.iter().any(|p| part.ends_with(p))
    })
}

/// Where a person keeps or receives videos: the home folder itself (its files only), the standard
/// personal folders and, on macOS, the folder Screenshot keeps recordings in.
pub(crate) fn media_folders(home: &std::path::Path) -> Vec<(std::path::PathBuf, bool)> {
    let mut out: Vec<(std::path::PathBuf, bool)> = vec![(home.to_path_buf(), false)];
    let names: &[&str] = if cfg!(target_os = "macos") {
        &["Desktop", "Documents", "Downloads", "Movies", "Pictures"]
    } else {
        &["Desktop", "Documents", "Downloads", "Videos", "Pictures"]
    };
    out.extend(names.iter().map(|n| (home.join(n), true)));
    if cfg!(target_os = "macos") {
        out.push((
            home.join("Library/Group Containers/group.com.apple.screencapture/ScreenRecordings"),
            false,
        ));
    }
    out
}

/// A file name with a copy marker removed: `clip (1).mov` and `clip copy 2.mov` become `clip.mov`.
pub(crate) fn copy_stem(name: &[u8]) -> Vec<u8> {
    let name = String::from_utf8_lossy(name).to_lowercase();
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name.as_str(), ""));
    let mut stem = stem.trim_end().to_string();
    if stem.ends_with(')')
        && let Some(open) = stem.rfind(" (")
        && stem[open + 2..stem.len() - 1]
            .chars()
            .all(|c| c.is_ascii_digit())
        && stem.len() > open + 3
    {
        stem.truncate(open);
    }
    let words: Vec<&str> = stem.rsplitn(2, ' ').collect();
    if words.len() == 2 && words[0].chars().all(|c| c.is_ascii_digit()) {
        if let Some(base) = words[1].strip_suffix(" copy") {
            stem = base.to_string();
        }
    } else if let Some(base) = stem.strip_suffix(" copy") {
        stem = base.to_string();
    }
    format!("{}.{ext}", stem.trim_end()).into_bytes()
}

/// A media file seen in a personal folder: path, allocated bytes, apparent bytes, modified ns.
type Seen = (Vec<u8>, i64, i64, i64);

/// Components after the agent worktree root, if `path` is inside one (`.claude/worktrees/NAME`).
pub(crate) fn below_agent_worktree(path: &[u8]) -> Option<&[u8]> {
    let parts: Vec<&[u8]> = path.split(|b| *b == b'/').collect();
    let at = (1..parts.len().saturating_sub(1)).rev().find(|&i| {
        parts[i] == b"worktrees" && AGENT_TOOLS.iter().any(|t| parts[i - 1] == t.as_bytes())
    })?;
    let skip: usize = parts[..=at + 1].iter().map(|p| p.len() + 1).sum();
    Some(path.get(skip.min(path.len())..).unwrap_or_default())
}

impl Index {
    fn personal_media(
        &self,
        scan: i64,
        root: &std::path::Path,
        home: &std::path::Path,
        wanted: &dyn Fn(&[u8]) -> bool,
    ) -> Result<Vec<Seen>> {
        let mut out = Vec::new();
        let mut direct = self.db.prepare_cached(
            "SELECT CAST(parent||name AS BLOB),allocated,apparent,modified_ns FROM entries WHERE scan_id=?1 AND parent=?2 AND kind='file' AND excluded IS NULL AND apparent>=?3",
        )?;
        let mut nested = self.db.prepare_cached(
            "SELECT CAST(parent||name AS BLOB),allocated,apparent,modified_ns FROM entries WHERE scan_id=?1 AND parent>=?2 AND parent<?3 AND kind='file' AND excluded IS NULL AND apparent>=?4",
        )?;
        for (folder, recursive) in media_folders(home) {
            let Some(relative) = crate::rollup::relative_raw(root, &folder) else {
                continue;
            };
            let mut rows: Vec<Seen> = direct
                .query_map(params![scan, relative, MEDIA_MIN_BYTES], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
                })?
                .collect::<rusqlite::Result<_>>()?;
            if recursive && !relative.is_empty() {
                let mut below = relative.clone();
                below.push(b'/');
                let mut upper = relative.clone();
                upper.push(b'0');
                rows.extend(
                    nested
                        .query_map(params![scan, below, upper, MEDIA_MIN_BYTES], |r| {
                            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
                        })?
                        .collect::<rusqlite::Result<Vec<Seen>>>()?,
                );
            }
            for row in rows {
                let name = crate::index::split_path(&row.0).1;
                let name = name.strip_prefix(b"/").unwrap_or(name);
                if wanted(name) && !in_package(&row.0) && !out.iter().any(|s: &Seen| s.0 == row.0) {
                    out.push(row);
                }
            }
        }
        Ok(out)
    }
    /// Videos of `MEDIA_MIN_BYTES` or more in the personal folders, unchanged for `OLD_MEDIA_DAYS`.
    /// Only names, sizes and times are read.
    pub(crate) fn old_media(
        &self,
        scan: i64,
        root: &std::path::Path,
        home: &std::path::Path,
    ) -> Result<Vec<Vec<u8>>> {
        let cutoff = (crate::now() - OLD_MEDIA_DAYS * 86_400) as i128 * 1_000_000_000;
        Ok(self
            .personal_media(scan, root, home, &video)?
            .into_iter()
            .filter(|s| s.3 > 0 && i128::from(s.3) < cutoff)
            .map(|s| s.0)
            .collect())
    }
    /// Videos, installers and archives in the personal folders that have another file of the
    /// same size and the same name apart from a copy marker (`(1)`, `copy`). One of each group is
    /// kept: outside Downloads first, then the oldest. Contents are never compared.
    pub(crate) fn duplicate_files(
        &self,
        scan: i64,
        root: &std::path::Path,
        home: &std::path::Path,
    ) -> Result<Vec<Vec<u8>>> {
        let wanted = |name: &[u8]| {
            let lower = String::from_utf8_lossy(name).to_ascii_lowercase();
            video(name)
                || super::downloads::INSTALLER_EXTENSIONS
                    .iter()
                    .any(|e| lower.ends_with(&format!(".{e}")))
        };
        let downloads = crate::rollup::relative_raw(root, &home.join("Downloads"));
        let in_downloads = |path: &[u8]| {
            downloads
                .as_deref()
                .is_some_and(|d| !d.is_empty() && policy::inside(path, d, true))
        };
        let mut groups: BTreeMap<(i64, Vec<u8>), Vec<Seen>> = BTreeMap::new();
        for seen in self.personal_media(scan, root, home, &wanted)? {
            let name = crate::index::split_path(&seen.0).1;
            let name = name.strip_prefix(b"/").unwrap_or(name);
            groups
                .entry((seen.2, copy_stem(name)))
                .or_default()
                .push(seen);
        }
        let mut out = Vec::new();
        for (_, mut copies) in groups {
            if copies.len() < 2 {
                continue;
            }
            copies.sort_by(|a, b| {
                in_downloads(&a.0)
                    .cmp(&in_downloads(&b.0))
                    .then(a.3.cmp(&b.3))
                    .then(a.0.len().cmp(&b.0.len()))
                    .then(a.0.cmp(&b.0))
            });
            out.extend(copies.into_iter().skip(1).map(|s| s.0));
        }
        Ok(out)
    }
    /// Agent task worktrees (`.claude/worktrees/NAME` and the like) unchanged for
    /// `policy::STALE_DAYS`. Uncommitted work in one would go with it; the delete warns.
    pub(crate) fn agent_worktrees(&self, scan: i64) -> Result<Vec<Vec<u8>>> {
        let mut statement = self.db.prepare(
            "SELECT parent FROM entries WHERE scan_id=? AND kind='file' AND name=CAST('/.git' AS BLOB)",
        )?;
        let candidates: Vec<Vec<u8>> = statement
            .query_map(params![scan], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let gaps = self.gaps(scan)?;
        let cutoff = crate::now() - policy::STALE_DAYS * 86_400;
        let mut out = Vec::new();
        for path in candidates {
            if below_agent_worktree(&path) != Some(&b""[..]) || gaps.covers(&path) {
                continue;
            }
            let newest = self.subtree(&path)?.map_or(0, |t| t.newest);
            if newest > 0 && newest < cutoff {
                out.push(path);
            }
        }
        Ok(out)
    }
    /// Chromium, Electron and VS Code caches (`APP_CACHE_NAMES`) of `SUGGEST_MIN_BYTES` or more
    /// inside an application's data folder, directly or in a profile (`Partitions/NAME`,
    /// `User Data/NAME`). The app rebuilds them on its next launch.
    pub(crate) fn app_data_caches(
        &self,
        scan: i64,
        root: &std::path::Path,
        home: &std::path::Path,
    ) -> Result<Vec<Vec<u8>>> {
        let mut out = Vec::new();
        for parent in app_data_parents(home) {
            let Some(relative) = crate::rollup::relative_raw(root, &parent) else {
                continue;
            };
            if relative.is_empty() {
                continue;
            }
            let mut below = relative.clone();
            below.push(b'/');
            let mut upper = relative.clone();
            upper.push(b'0');
            let mut statement = self.db.prepare_cached(
                "SELECT path FROM dir_totals WHERE scan_id=? AND path>=? AND path<? AND allocated>=?",
            )?;
            let rows: Vec<Vec<u8>> = statement
                .query_map(params![scan, below, upper, SUGGEST_MIN_BYTES], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            for path in rows {
                let inner: Vec<&[u8]> = path[below.len()..].split(|b| *b == b'/').collect();
                let app = String::from_utf8_lossy(inner[0]).to_lowercase();
                if app.starts_with('.') || APP_DATA_SKIP.contains(&app.as_str()) {
                    continue;
                }
                let name = String::from_utf8_lossy(inner[inner.len() - 1]);
                let placed = match inner.len() {
                    2 => true,
                    4 => matches!(inner[1], b"Partitions" | b"User Data"),
                    _ => false,
                };
                if placed && APP_CACHE_NAMES.contains(&name.as_ref()) {
                    out.push(path);
                }
            }
        }
        Ok(out)
    }
    /// The large parts of an application's own data (`APP_DATA_ITEM_MIN_BYTES` or more, directly in
    /// its folder), listed so the space is explained. They hold the app's settings, history or
    /// downloads, so they are never suggested and the delete warns.
    pub(crate) fn app_data_items(
        &self,
        scan: i64,
        root: &std::path::Path,
        home: &std::path::Path,
    ) -> Result<Vec<Vec<u8>>> {
        let mut out = Vec::new();
        let mut statement = self.db.prepare_cached(
            "SELECT CAST(parent||name AS BLOB),kind,allocated FROM entries WHERE scan_id=? AND parent=? AND excluded IS NULL",
        )?;
        let mut apps = self.db.prepare_cached(
            "SELECT path FROM dir_totals WHERE scan_id=? AND parent=? AND allocated>=? AND path<>x''",
        )?;
        for parent in app_data_parents(home) {
            let Some(relative) = crate::rollup::relative_raw(root, &parent) else {
                continue;
            };
            if relative.is_empty() {
                continue;
            }
            let folders: Vec<Vec<u8>> = apps
                .query_map(params![scan, relative, APP_DATA_ITEM_MIN_BYTES], |r| {
                    r.get(0)
                })?
                .collect::<rusqlite::Result<_>>()?;
            for app in folders {
                let name = crate::index::split_path(&app).1;
                let name =
                    String::from_utf8_lossy(name.strip_prefix(b"/").unwrap_or(name)).to_lowercase();
                if name.starts_with('.') || APP_DATA_SKIP.contains(&name.as_str()) {
                    continue;
                }
                let children: Vec<(Vec<u8>, String, i64)> = statement
                    .query_map(params![scan, app], |r| {
                        Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                    })?
                    .collect::<rusqlite::Result<_>>()?;
                for (path, kind, allocated) in children {
                    let child = crate::index::split_path(&path).1;
                    let child = String::from_utf8_lossy(child.strip_prefix(b"/").unwrap_or(child));
                    if APP_CACHE_NAMES.contains(&child.as_ref()) {
                        continue;
                    }
                    let size = if kind == "directory" {
                        self.subtree(&path)?.map_or(0, |t| t.allocated as i64)
                    } else {
                        allocated
                    };
                    if size >= APP_DATA_ITEM_MIN_BYTES {
                        out.push(path);
                    }
                }
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_markers_fold_to_one_name() {
        assert_eq!(copy_stem(b"clip (1).mov"), b"clip.mov");
        assert_eq!(copy_stem(b"Clip copy.MOV"), b"clip.mov");
        assert_eq!(copy_stem(b"clip copy 2.mov"), b"clip.mov");
        assert_eq!(copy_stem(b"clip (final).mov"), b"clip (final).mov");
        assert_eq!(copy_stem(b"omg_0.1.0.mov"), b"omg_0.1.0.mov");
        assert_eq!(copy_stem(b"2024 (3).mp4"), b"2024.mp4");
    }

    #[test]
    fn videos_by_extension_outside_app_libraries() {
        assert!(video(b"Recording 2026-11-28 at 10.21.53 AM.mov"));
        assert!(video(b"demo.MP4"));
        assert!(!video(b".mov"));
        assert!(!video(b"notes.txt"));
        assert!(in_package(
            b"Pictures/Photos Library.photoslibrary/originals/a.mov"
        ));
        assert!(in_package(b"Movies/iMovie Library.imovielibrary/x/a.mov"));
        assert!(in_package(b"Movies/.hidden/a.mov"));
        assert!(!in_package(b"Movies/trip/a.mov"));
    }

    #[test]
    fn agent_worktrees_are_found_by_tool_folder() {
        assert_eq!(
            below_agent_worktree(b"code/app/.claude/worktrees/agent-1/target"),
            Some(&b"target"[..])
        );
        assert_eq!(
            below_agent_worktree(b".codex/worktrees/ab12"),
            Some(&b""[..])
        );
        assert_eq!(below_agent_worktree(b"code/worktrees/x/target"), None);
        assert_eq!(below_agent_worktree(b".claude/worktrees"), None);
    }
}
