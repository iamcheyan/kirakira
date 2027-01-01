//! Videos in a user-selected shared storage folder.
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::UNIX_EPOCH;
mod metadata;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Video {
    pub path: PathBuf,
    pub size: u64,
    pub modified: u64,
    dimensions: Arc<OnceLock<Option<(u32, u32)>>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoSort {
    Watched,
    Downloaded,
}
impl VideoSort {
    pub fn key(self) -> &'static str {
        match self {
            Self::Watched => "watched",
            Self::Downloaded => "downloaded",
        }
    }
    pub fn read(key: &str) -> Self {
        if key == "downloaded" {
            Self::Downloaded
        } else {
            Self::Watched
        }
    }
}

pub fn sort(
    videos: &mut [Video],
    order: VideoSort,
    played: &HashMap<PathBuf, u64>,
    watched: &HashSet<PathBuf>,
) {
    videos.sort_by(|a, b| {
        let recent = |v: &Video| {
            let time = played.get(&v.path).copied();
            let seen = time.is_some() || watched.contains(&v.path);
            (
                seen,
                time.unwrap_or_else(|| v.modified.saturating_mul(1000)),
            )
        };
        let primary = match order {
            VideoSort::Watched => recent(b).cmp(&recent(a)),
            VideoSort::Downloaded => b.modified.cmp(&a.modified),
        };
        primary
            .then_with(|| b.modified.cmp(&a.modified))
            .then_with(|| a.path.cmp(&b.path))
    });
}

impl Video {
    pub fn title(&self) -> String {
        let stem = self.path.file_stem().unwrap_or_default().to_string_lossy();
        // Bili-Duo filenames can repeat the part title and video title.
        let body = stem
            .rsplit_once('_')
            .filter(|(_, quality)| is_quality(quality))
            .map_or(stem.as_ref(), |(body, _)| body);
        let clean_body = without_page(body);
        let parts: Vec<_> = clean_body
            .split('_')
            .filter(|part| !part.trim().is_empty())
            .collect();
        if let Some(first) = parts.first()
            && clean_body != body
            && let Some(repeat) = parts
                .iter()
                .enumerate()
                .skip(2)
                .find_map(|(i, part)| (*part == *first).then_some(i))
        {
            return parts[..repeat]
                .iter()
                .map(|part| without_page(part))
                .collect::<Vec<_>>()
                .join(" ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
        }
        if parts.len() >= 2 && parts.len() % 2 == 0 {
            let (first, second) = parts.split_at(parts.len() / 2);
            if without_page(first[0]) == second[0] && first[1..] == second[1..] {
                return std::iter::once(without_page(first[0]))
                    .chain(first[1..].iter().copied())
                    .collect::<Vec<_>>()
                    .join(" ")
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
            }
        }
        without_page(body)
            .replace('_', " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }
    pub fn quality_label(&self) -> Option<String> {
        let stem = self.path.file_stem()?.to_str()?;
        let (_, quality) = stem.rsplit_once('_')?;
        is_quality(quality).then(|| quality.to_owned())
    }
    pub fn size_label(&self) -> String {
        if self.size < 1_048_576 {
            format!("{:.0} KB", self.size as f64 / 1024.)
        } else if self.size >= 1_073_741_824 {
            format!("{:.1} GB", self.size as f64 / 1_073_741_824.)
        } else {
            format!("{:.1} MB", self.size as f64 / 1_048_576.)
        }
    }
    /// A short form such as 720P, whatever the source of the information.
    pub fn definition_label(&self) -> Option<String> {
        self.dimensions
            .get_or_init(|| metadata::dimensions(&self.path))
            .map(|(w, h)| format!("{}P", w.min(h)))
            .or_else(|| {
                Some(
                    self.quality_label()?
                        .split_whitespace()
                        .last()?
                        .to_uppercase(),
                )
            })
    }
    pub fn resolution_label(&self) -> Option<String> {
        self.dimensions
            .get_or_init(|| metadata::dimensions(&self.path))
            .map(|(w, h)| format!("{w} × {h}"))
            .or_else(|| self.quality_label())
    }
}

fn without_page(s: &str) -> &str {
    s.split_once(' ')
        .and_then(|(prefix, rest)| {
            (prefix.starts_with('P')
                && prefix.len() > 1
                && prefix[1..].chars().all(|c| c.is_ascii_digit()))
            .then_some(rest)
        })
        .unwrap_or(s)
}

fn is_quality(s: &str) -> bool {
    s.split_whitespace().last().is_some_and(|word| {
        word.strip_suffix(['P', 'p'])
            .is_some_and(|digits| !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()))
    })
}

fn video(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("mp4"))
}

pub fn allowed(root: &Path, path: &Path) -> Option<PathBuf> {
    let root = root.canonicalize().ok()?;
    let path = path.canonicalize().ok()?;
    (path.is_file() && video(&path) && path.starts_with(&root)).then_some(path)
}

pub fn list(root: &Path) -> Vec<Video> {
    let Ok(root) = root.canonicalize() else {
        return vec![];
    };
    let mut pending = vec![(root.clone(), 0)];
    let mut files = Vec::new();
    let mut visited = 0;
    while let Some((dir, depth)) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            visited += 1;
            if visited > 8192 || files.len() >= 1024 {
                break;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() && depth < 4 {
                pending.push((entry.path(), depth + 1));
            } else if kind.is_file()
                && let Some(path) = allowed(&root, &entry.path())
            {
                if let Ok(meta) = path.metadata() {
                    files.push(Video {
                        dimensions: Default::default(),
                        path,
                        size: meta.len(),
                        modified: meta
                            .modified()
                            .ok()
                            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                            .map_or(0, |d| d.as_secs()),
                    });
                }
            }
        }
        if visited > 8192 || files.len() >= 1024 {
            break;
        }
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    files
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recent_watch_and_download_orders_are_distinct() {
        let video = |name: &str, modified| Video {
            path: name.into(),
            size: 1,
            modified,
            dimensions: Default::default(),
        };
        let mut videos = vec![
            video("old.mp4", 10),
            video("new.mp4", 30),
            video("mid.mp4", 20),
        ];
        let played = HashMap::from([(PathBuf::from("old.mp4"), 40_000)]);
        let watched = HashSet::new();
        sort(&mut videos, VideoSort::Watched, &played, &watched);
        assert_eq!(
            videos
                .iter()
                .map(|v| v.path.to_str().unwrap())
                .collect::<Vec<_>>(),
            ["old.mp4", "new.mp4", "mid.mp4"]
        );
        sort(&mut videos, VideoSort::Downloaded, &played, &watched);
        assert_eq!(
            videos
                .iter()
                .map(|v| v.path.to_str().unwrap())
                .collect::<Vec<_>>(),
            ["new.mp4", "mid.mp4", "old.mp4"]
        );
    }
    #[test]
    fn repeated_bili_titles_are_compact() {
        let video = Video {
            path: "P1 日本农村_为什么盖房子__日本农村_为什么盖房子__高清 720P.mp4".into(),
            size: 0,
            modified: 0,
            dimensions: Default::default(),
        };
        assert_eq!(video.title(), "日本农村 为什么盖房子");
        assert_eq!(video.quality_label().as_deref(), Some("高清 720P"));
        let ordinary = Video {
            path: "My_video.mp4".into(),
            ..video
        };
        assert_eq!(ordinary.title(), "My video");
        let multiline = Video {
            path: "P2 第一行\n第二行_高清 720P.mp4".into(),
            ..ordinary
        };
        assert_eq!(multiline.title(), "第一行 第二行");
        let irregular = Video {
            path: "P1 _4K__中文字幕_故事_4K__中文字幕_故事完整版_高清 720P.mp4".into(),
            ..multiline
        };
        assert_eq!(irregular.title(), "4K 中文字幕 故事");
    }
    #[test]
    fn only_shared_mp4_files_are_listed() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("shared");
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("one.MP4"), b"video").unwrap();
        std::fs::write(root.join("notes.json"), b"{}").unwrap();
        let outside = temp.path().join("outside.mp4");
        std::fs::write(&outside, b"video").unwrap();
        assert_eq!(list(&root).len(), 1);
        assert!(allowed(&root, &outside).is_none());
    }
}
