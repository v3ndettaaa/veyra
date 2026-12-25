use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppImageKind {
    Type1Iso,
    Type2Elf,
}

impl AppImageKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Type1Iso => "Type 1 (ISO)",
            Self::Type2Elf => "Type 2 (ELF/SquashFS)",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum UpdateInfo {
    GitHubReleasesZsync {
        owner: String,
        repo: String,
        tag: String,
        pattern: String,
    },
    GitLabReleasesZsync {
        host: String,
        project: String,
        pattern: String,
    },
    DirectZsync {
        url: String,
    },
    GitHubRepo {
        owner: String,
        repo: String,
    },
    Raw(String),
}

impl UpdateInfo {
    pub fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw.trim().trim_matches('\0');
        if trimmed.is_empty() {
            return None;
        }
        let parts: Vec<&str> = trimmed.split('|').collect();
        match parts.as_slice() {
            ["gh-releases-zsync", owner, repo, tag, pattern] => {
                Some(Self::GitHubReleasesZsync {
                    owner: (*owner).to_string(),
                    repo: (*repo).to_string(),
                    tag: (*tag).to_string(),
                    pattern: (*pattern).to_string(),
                })
            }
            ["zsync", url] => Some(Self::DirectZsync {
                url: (*url).to_string(),
            }),
            ["gitlab-releases-zsync", host, project, pattern] => {
                Some(Self::GitLabReleasesZsync {
                    host: (*host).to_string(),
                    project: (*project).to_string(),
                    pattern: (*pattern).to_string(),
                })
            }
            _ => {
                if let Some((owner, repo)) = parse_github_url(trimmed) {
                    Some(Self::GitHubRepo { owner, repo })
                } else if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
                    if trimmed.ends_with(".zsync") {
                        Some(Self::DirectZsync {
                            url: trimmed.to_string(),
                        })
                    } else {
                        Some(Self::Raw(trimmed.to_string()))
                    }
                } else {
                    Some(Self::Raw(trimmed.to_string()))
                }
            }
        }
    }

    pub fn supports_zsync(&self) -> bool {
        matches!(
            self,
            Self::GitHubReleasesZsync { .. }
                | Self::GitLabReleasesZsync { .. }
                | Self::DirectZsync { .. }
                | Self::GitHubRepo { .. }
        )
    }

    pub fn display_summary(&self) -> String {
        match self {
            Self::GitHubReleasesZsync { owner, repo, .. } => {
                format!("GitHub zsync ({owner}/{repo})")
            }
            Self::GitLabReleasesZsync { project, .. } => format!("GitLab zsync ({project})"),
            Self::DirectZsync { url } => format!("zsync ({url})"),
            Self::GitHubRepo { owner, repo } => format!("GitHub ({owner}/{repo})"),
            Self::Raw(s) => s.clone(),
        }
    }
}

pub fn parse_github_url(url: &str) -> Option<(String, String)> {
    let stripped = url
        .trim()
        .strip_prefix("https://github.com/")
        .or_else(|| url.trim().strip_prefix("http://github.com/"))?;
    let mut parts = stripped.split('/').filter(|s| !s.is_empty());
    let owner = parts.next()?.to_string();
    let repo = parts.next()?.trim_end_matches(".git").to_string();
    if owner.is_empty() || repo.is_empty() {
        return None;
    }
    Some((owner, repo))
}

#[derive(Debug, Clone)]
pub struct AppImageProbe {
    pub kind: AppImageKind,
    pub arch: String,
    pub squashfs_offset: Option<u64>,
    pub update_info_raw: Option<String>,
    pub update_info: Option<UpdateInfo>,
}

/// Inspects a file header and ELF section headers to confirm whether it is a
/// Type 1 or Type 2 AppImage and extracts `.upd_info` plus SquashFS offset.
pub fn probe_appimage(path: &Path) -> Result<Option<AppImageProbe>> {
    let mut file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let file_len = file.metadata()?.len();
    if file_len < 64 {
        return Ok(None);
    }

    let mut hdr = [0u8; 64];
    file.read_exact(&mut hdr)?;

    // ELF magic: 0x7F 'E' 'L' 'F'
    let is_elf = &hdr[0..4] == b"\x7fELF";
    let has_ai2 = &hdr[8..11] == b"AI\x02";
    let has_ai1 = &hdr[8..11] == b"AI\x01";

    if has_ai1 {
        return Ok(Some(AppImageProbe {
            kind: AppImageKind::Type1Iso,
            arch: elf_arch_from_header(&hdr),
            squashfs_offset: None,
            update_info_raw: None,
            update_info: None,
        }));
    }

    if !is_elf {
        return Ok(None);
    }

    // Parse ELF64 section headers (class == 2, little-endian == 1)
    let is_64 = hdr[4] == 2;
    let is_le = hdr[5] == 1;
    let arch = elf_arch_from_header(&hdr);

    let mut update_info_raw = None;
    let mut squashfs_offset = None;

    if is_64 && is_le {
        let e_shoff = u64::from_le_bytes(hdr[40..48].try_into().unwrap());
        let e_shentsize = u16::from_le_bytes(hdr[58..60].try_into().unwrap()) as u64;
        let e_shnum = u16::from_le_bytes(hdr[60..62].try_into().unwrap()) as u64;
        let e_shstrndx = u16::from_le_bytes(hdr[62..64].try_into().unwrap()) as u64;

        let end_of_elf = e_shoff.saturating_add(e_shentsize.saturating_mul(e_shnum));
        if end_of_elf > 0 && end_of_elf + 4 <= file_len {
            // Check for SquashFS magic ("hsqs" / "sqsh") right after ELF section table
            if file.seek(SeekFrom::Start(end_of_elf)).is_ok() {
                let mut magic = [0u8; 4];
                if file.read_exact(&mut magic).is_ok()
                    && (&magic == b"hsqs" || &magic == b"sqsh")
                {
                    squashfs_offset = Some(end_of_elf);
                }
            }
        }

        if e_shoff > 0
            && e_shentsize >= 64
            && e_shnum > 0
            && e_shnum < 4096
            && e_shstrndx < e_shnum
            && end_of_elf <= file_len
        {
            update_info_raw = read_elf64_section_string(
                &mut file,
                e_shoff,
                e_shentsize,
                e_shnum,
                e_shstrndx,
                ".upd_info",
                file_len,
            );
        }
    }

    // Confirm Type 2 AppImage either by explicit `AI\x02` magic or SquashFS appended to ELF
    if !has_ai2 && squashfs_offset.is_none() {
        // Also check filename extension as a fallback for custom-runtime AppImages
        let ext_matches = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("appimage"));
        if !ext_matches {
            return Ok(None);
        }
    }

    let update_info = update_info_raw.as_deref().and_then(UpdateInfo::parse);

    Ok(Some(AppImageProbe {
        kind: AppImageKind::Type2Elf,
        arch,
        squashfs_offset,
        update_info_raw,
        update_info,
    }))
}

fn elf_arch_from_header(hdr: &[u8; 64]) -> String {
    if &hdr[0..4] != b"\x7fELF" {
        return "unknown".to_string();
    }
    let machine = u16::from_le_bytes([hdr[18], hdr[19]]);
    match machine {
        62 => "x86_64".to_string(),
        183 => "aarch64".to_string(),
        40 => "armhf".to_string(),
        3 => "i686".to_string(),
        243 => "riscv64".to_string(),
        _ => format!("elf-{machine}"),
    }
}

fn read_elf64_section_string(
    file: &mut File,
    e_shoff: u64,
    e_shentsize: u64,
    e_shnum: u64,
    e_shstrndx: u64,
    target_section: &str,
    file_len: u64,
) -> Option<String> {
    let shstr_hdr_off = e_shoff + e_shstrndx * e_shentsize;
    let shstr_hdr = read_bytes_at(file, shstr_hdr_off, 64)?;
    let shstr_offset = u64::from_le_bytes(shstr_hdr[24..32].try_into().ok()?);
    let shstr_size = u64::from_le_bytes(shstr_hdr[32..40].try_into().ok()?);
    if shstr_size == 0 || shstr_size > 1024 * 1024 || shstr_offset + shstr_size > file_len {
        return None;
    }
    let shstrtab = read_bytes_at(file, shstr_offset, shstr_size as usize)?;

    for idx in 0..e_shnum {
        let off = e_shoff + idx * e_shentsize;
        let sec = read_bytes_at(file, off, 64)?;
        let sh_name = u32::from_le_bytes(sec[0..4].try_into().ok()?) as usize;
        if sh_name >= shstrtab.len() {
            continue;
        }
        let end = shstrtab[sh_name..]
            .iter()
            .position(|&b| b == 0)
            .map(|p| sh_name + p)
            .unwrap_or(shstrtab.len());
        let name = std::str::from_utf8(&shstrtab[sh_name..end]).ok()?;
        if name == target_section {
            let sec_offset = u64::from_le_bytes(sec[24..32].try_into().ok()?);
            let sec_size = u64::from_le_bytes(sec[32..40].try_into().ok()?);
            if sec_size == 0 || sec_size > 64 * 1024 || sec_offset + sec_size > file_len {
                return None;
            }
            let raw = read_bytes_at(file, sec_offset, sec_size as usize)?;
            let nul_pos = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
            let text = String::from_utf8_lossy(&raw[..nul_pos]).trim().to_string();
            if text.is_empty() {
                return None;
            }
            return Some(text);
        }
    }
    None
}

fn read_bytes_at(file: &mut File, offset: u64, len: usize) -> Option<Vec<u8>> {
    file.seek(SeekFrom::Start(offset)).ok()?;
    let mut buf = vec![0u8; len];
    file.read_exact(&mut buf).ok()?;
    Some(buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_gh_releases_zsync_update_info() {
        let info = UpdateInfo::parse(
            "gh-releases-zsync|v3ndettaaa|veditor|latest|veditor-electron-*-linux-x86_64.AppImage.zsync",
        )
        .unwrap();
        assert!(info.supports_zsync());
        match info {
            UpdateInfo::GitHubReleasesZsync {
                owner,
                repo,
                tag,
                pattern,
            } => {
                assert_eq!(owner, "v3ndettaaa");
                assert_eq!(repo, "veditor");
                assert_eq!(tag, "latest");
                assert_eq!(pattern, "veditor-electron-*-linux-x86_64.AppImage.zsync");
            }
            other => panic!("unexpected variant: {other:?}"),
        }
    }

    #[test]
    fn parses_github_repo_fallback() {
        let info = UpdateInfo::parse("https://github.com/v3ndettaaa/veditor").unwrap();
        assert_eq!(
            info,
            UpdateInfo::GitHubRepo {
                owner: "v3ndettaaa".into(),
                repo: "veditor".into()
            }
        );
    }
}
