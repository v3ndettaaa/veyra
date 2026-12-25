use crate::elf::UpdateInfo;
use crate::scanner::AppImageItem;
use anyhow::{Context, Result, bail};
use md4::{Digest as Md4Digest, Md4};
use serde::{Deserialize, Serialize};
use sha1::Sha1;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// Parsed `.zsync` control file header and block checksum table.
#[derive(Debug, Clone)]
pub struct ZsyncControl {
    pub version: String,
    pub filename: String,
    pub blocksize: usize,
    pub length: u64,
    pub seq_matches: usize,
    pub rsum_len: usize,
    pub checksum_len: usize,
    pub target_url: String,
    pub sha1_hex: String,
    pub blocks: Vec<TargetBlockHash>,
}

#[derive(Debug, Clone)]
pub struct TargetBlockHash {
    pub index: usize,
    pub rsum: u32,
    pub md4_prefix: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ByteRange {
    pub start: u64,
    pub end_inclusive: u64,
}

impl ByteRange {
    pub fn len(&self) -> u64 {
        self.end_inclusive - self.start + 1
    }

    pub fn is_empty(&self) -> bool {
        self.end_inclusive < self.start
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeltaPlan {
    pub total_blocks: usize,
    pub matched_blocks: usize,
    pub missing_blocks: usize,
    pub total_bytes: u64,
    pub reused_bytes: u64,
    pub download_bytes: u64,
    pub missing_ranges: Vec<ByteRange>,
    /// Maps target block index -> source offset in the local AppImage file.
    #[serde(skip)]
    pub matched_offsets: Vec<Option<u64>>,
}

impl DeltaPlan {
    pub fn savings_percent(&self) -> f32 {
        if self.total_bytes == 0 {
            return 0.0;
        }
        let saved = self.total_bytes.saturating_sub(self.download_bytes);
        (saved as f64 / self.total_bytes as f64 * 100.0) as f32
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeltaStats {
    pub method: UpdateMethod,
    pub total_bytes: u64,
    pub downloaded_bytes: u64,
    pub reused_bytes: u64,
    pub savings_percent: f32,
    pub backup_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UpdateMethod {
    ZsyncDelta,
    FullDownload,
}

impl UpdateMethod {
    pub fn label(self) -> &'static str {
        match self {
            Self::ZsyncDelta => "Delta (zsync)",
            Self::FullDownload => "Full Download",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateAvailability {
    pub up_to_date: bool,
    pub method: UpdateMethod,
    pub current_version: Option<String>,
    pub latest_version: Option<String>,
    pub zsync_url: Option<String>,
    pub direct_download_url: Option<String>,
    pub target_sha1: Option<String>,
    pub release_url: Option<String>,
    pub summary: String,
}

/// Exact zsync2 / librcksum rolling checksum calculation (`rcksum_calc_rsum_block`).
#[inline]
pub fn calc_rsum_block(data: &[u8]) -> (u16, u16) {
    let mut a: u16 = 0;
    let mut b: u16 = 0;
    let mut rem = data.len();
    for &byte in data {
        let c = byte as u16;
        a = a.wrapping_add(c);
        b = b.wrapping_add((rem as u16).wrapping_mul(c));
        rem -= 1;
    }
    (a, b)
}

#[inline]
pub fn pack_rsum(a: u16, b: u16, rsum_len: usize) -> u32 {
    let full = ((a as u32) << 16) | (b as u32);
    let mask = match rsum_len {
        1 => 0x0000_00FF,
        2 => 0x0000_FFFF,
        3 => 0x00FF_FFFF,
        _ => 0xFFFF_FFFF,
    };
    full & mask
}

#[inline]
pub fn update_rsum(a: &mut u16, b: &mut u16, old_byte: u8, new_byte: u8, blocksize: usize) {
    *a = a
        .wrapping_add(new_byte as u16)
        .wrapping_sub(old_byte as u16);
    *b = b
        .wrapping_add(*a)
        .wrapping_sub((old_byte as u16).wrapping_mul(blocksize as u16));
}

pub fn calc_md4_block(data: &[u8], blocksize: usize) -> [u8; 16] {
    let mut hasher = Md4::new();
    hasher.update(data);
    if data.len() < blocksize {
        let pad = vec![0u8; blocksize - data.len()];
        hasher.update(&pad);
    }
    let result = hasher.finalize();
    let mut out = [0u8; 16];
    out.copy_from_slice(&result);
    out
}

pub fn sha1_file_hex(path: &Path) -> Result<String> {
    let file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let mut reader = BufReader::with_capacity(256 * 1024, file);
    let mut hasher = Sha1::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

impl ZsyncControl {
    pub fn parse(raw: &[u8], control_url: &str) -> Result<Self> {
        // Locate blank line separating ASCII headers from binary block checksums
        let (hdr_end, body_start) = find_header_boundary(raw)
            .context("invalid .zsync file: missing header/body boundary")?;
        let header_str = std::str::from_utf8(&raw[..hdr_end])
            .context("invalid UTF-8 in .zsync headers")?;

        let mut version = String::new();
        let mut filename = String::new();
        let mut blocksize: usize = 2048;
        let mut length: u64 = 0;
        let mut seq_matches: usize = 1;
        let mut rsum_len: usize = 4;
        let mut checksum_len: usize = 16;
        let mut target_url = String::new();
        let mut sha1_hex = String::new();

        for line in header_str.lines() {
            let line = line.trim_end_matches('\r');
            let Some((key, val)) = line.split_once(':') else {
                continue;
            };
            let val = val.trim();
            match key {
                "zsync" => version = val.to_string(),
                "Filename" => filename = val.to_string(),
                "Blocksize" => {
                    blocksize = val.parse().context("invalid Blocksize in .zsync")?;
                }
                "Length" => {
                    length = val.parse().context("invalid Length in .zsync")?;
                }
                "Hash-Lengths" => {
                    let parts: Vec<usize> = val
                        .split(',')
                        .filter_map(|p| p.trim().parse().ok())
                        .collect();
                    if parts.len() == 3 {
                        seq_matches = parts[0];
                        rsum_len = parts[1].clamp(1, 4);
                        checksum_len = parts[2].clamp(1, 16);
                    }
                }
                "URL" => {
                    if target_url.is_empty() {
                        target_url = resolve_url(control_url, val);
                    }
                }
                "SHA-1" => sha1_hex = val.to_lowercase(),
                _ => {}
            }
        }

        if blocksize == 0 || length == 0 {
            bail!("incomplete .zsync headers (blocksize={blocksize}, length={length})");
        }
        if target_url.is_empty() && !filename.is_empty() {
            target_url = resolve_url(control_url, &filename);
        }

        let num_blocks = length.div_ceil(blocksize as u64) as usize;
        let record_len = rsum_len + checksum_len;
        let body = &raw[body_start..];
        let needed = num_blocks * record_len;
        if body.len() < needed {
            bail!(
                "truncated .zsync block table: have {} bytes, need {}",
                body.len(),
                needed
            );
        }

        let mut blocks = Vec::with_capacity(num_blocks);
        for i in 0..num_blocks {
            let rec = &body[i * record_len..(i + 1) * record_len];
            let mut rsum_bytes = [0u8; 4];
            rsum_bytes[4 - rsum_len..4].copy_from_slice(&rec[..rsum_len]);
            let rsum = u32::from_be_bytes(rsum_bytes);
            let md4_prefix = rec[rsum_len..record_len].to_vec();
            blocks.push(TargetBlockHash {
                index: i,
                rsum,
                md4_prefix,
            });
        }

        Ok(Self {
            version,
            filename,
            blocksize,
            length,
            seq_matches,
            rsum_len,
            checksum_len,
            target_url,
            sha1_hex,
            blocks,
        })
    }

    /// Generates a valid `.zsync` control file in memory (used for deterministic delta tests).
    pub fn generate_for_bytes(data: &[u8], filename: &str, url: &str, blocksize: usize) -> Vec<u8> {
        let mut sha1 = Sha1::new();
        sha1.update(data);
        let sha1_hex = hex::encode(sha1.finalize());

        let rsum_len = 2usize;
        let checksum_len = 5usize;

        let mut out = Vec::new();
        out.extend_from_slice(
            format!(
                "zsync: 0.6.2\nFilename: {filename}\nBlocksize: {blocksize}\nLength: {}\nHash-Lengths: 2,{rsum_len},{checksum_len}\nURL: {url}\nSHA-1: {sha1_hex}\n\n",
                data.len()
            )
            .as_bytes(),
        );

        let mut offset = 0usize;
        while offset < data.len() {
            let end = (offset + blocksize).min(data.len());
            let mut block = vec![0u8; blocksize];
            block[..end - offset].copy_from_slice(&data[offset..end]);
            let (a, b) = calc_rsum_block(&block);
            let full = ((a as u32) << 16) | (b as u32);
            let rbytes = full.to_be_bytes();
            out.extend_from_slice(&rbytes[4 - rsum_len..4]);
            let md4 = calc_md4_block(&block, blocksize);
            out.extend_from_slice(&md4[..checksum_len]);
            offset += blocksize;
        }
        out
    }

    /// Scans `local_path` using the zsync rolling checksum + MD4 table and computes
    /// which blocks can be reused locally and which minimal byte ranges must be downloaded.
    pub fn plan_delta(&self, local_path: &Path) -> Result<DeltaPlan> {
        let total_blocks = self.blocks.len();
        let mut matched_offsets: Vec<Option<u64>> = vec![None; total_blocks];

        let mut rsum_index: HashMap<u32, Vec<usize>> = HashMap::with_capacity(total_blocks);
        for b in &self.blocks {
            rsum_index.entry(b.rsum).or_default().push(b.index);
        }

        if local_path.is_file() {
            let local_len = fs::metadata(local_path)?.len();
            if local_len > 0 {
                let mut file = File::open(local_path)?;
                let bs = self.blocksize;
                // Read in large chunks (8 MiB + overlap) for fast sliding-window matching
                let chunk_cap = (8 * 1024 * 1024).max(bs * 16);
                let mut buf = vec![0u8; chunk_cap + bs];
                let mut file_pos: u64 = 0;
                let mut leftover = 0usize;

                loop {
                    let read_n = file.read(&mut buf[leftover..leftover + chunk_cap])?;
                    let valid = leftover + read_n;
                    if valid == 0 {
                        break;
                    }

                    let is_eof = read_n == 0;
                    let slice = &buf[..valid];

                    if slice.len() >= bs {
                        let (mut a, mut b) = calc_rsum_block(&slice[..bs]);
                        let mut pos = 0usize;
                        let limit = slice.len() - bs;

                        while pos <= limit {
                            let packed = pack_rsum(a, b, self.rsum_len);
                            let mut jumped = false;

                            if let Some(candidates) = rsum_index.get(&packed) {
                                // Only hash with MD4 if at least one candidate is still unmatched
                                if candidates.iter().any(|&idx| matched_offsets[idx].is_none()) {
                                    let md4 = calc_md4_block(&slice[pos..pos + bs], bs);
                                    let mut any_match = false;
                                    for &idx in candidates {
                                        if matched_offsets[idx].is_none()
                                            && md4[..self.checksum_len]
                                                == self.blocks[idx].md4_prefix[..]
                                        {
                                            matched_offsets[idx] = Some(file_pos + pos as u64);
                                            any_match = true;
                                        }
                                    }
                                    if any_match {
                                        pos += bs;
                                        if pos <= limit {
                                            let next = calc_rsum_block(&slice[pos..pos + bs]);
                                            a = next.0;
                                            b = next.1;
                                        }
                                        jumped = true;
                                    }
                                }
                            }

                            if !jumped {
                                if pos < limit {
                                    update_rsum(&mut a, &mut b, slice[pos], slice[pos + bs], bs);
                                }
                                pos += 1;
                            }
                        }

                        if is_eof {
                            break;
                        }
                        // Preserve trailing `bs - 1` bytes for cross-chunk matches
                        let keep = (bs - 1).min(valid);
                        buf.copy_within(valid - keep..valid, 0);
                        file_pos += (valid - keep) as u64;
                        leftover = keep;
                    } else {
                        // Trailing partial block at EOF (might match final padded block)
                        let mut padded = vec![0u8; bs];
                        padded[..slice.len()].copy_from_slice(slice);
                        let (a, b) = calc_rsum_block(&padded);
                        let packed = pack_rsum(a, b, self.rsum_len);
                        if let Some(candidates) = rsum_index.get(&packed) {
                            let md4 = calc_md4_block(&padded, bs);
                            for &idx in candidates {
                                if matched_offsets[idx].is_none()
                                    && md4[..self.checksum_len] == self.blocks[idx].md4_prefix[..]
                                {
                                    matched_offsets[idx] = Some(file_pos);
                                }
                            }
                        }
                        break;
                    }
                }
            }
        }

        let matched_blocks = matched_offsets.iter().filter(|m| m.is_some()).count();
        let missing_blocks = total_blocks - matched_blocks;

        // Build coalesced byte ranges for missing blocks (merge gaps <= 8 KiB to cut HTTP RTTs)
        const GAP_MERGE_BYTES: u64 = 8 * 1024;
        let bs_u64 = self.blocksize as u64;
        let mut ranges: Vec<ByteRange> = Vec::new();

        for (idx, matched) in matched_offsets.iter().enumerate() {
            if matched.is_some() {
                continue;
            }
            let start = idx as u64 * bs_u64;
            let end_inclusive = (start + bs_u64 - 1).min(self.length - 1);
            if let Some(last) = ranges.last_mut()
                && start <= last.end_inclusive + 1 + GAP_MERGE_BYTES
            {
                last.end_inclusive = end_inclusive;
                continue;
            }
            ranges.push(ByteRange {
                start,
                end_inclusive,
            });
        }

        let download_bytes: u64 = ranges.iter().map(ByteRange::len).sum();
        let reused_bytes = self.length.saturating_sub(download_bytes);

        Ok(DeltaPlan {
            total_blocks,
            matched_blocks,
            missing_blocks,
            total_bytes: self.length,
            reused_bytes,
            download_bytes,
            missing_ranges: ranges,
            matched_offsets,
        })
    }

    /// Reconstructs the updated file using local matched blocks + a caller-supplied range fetcher,
    /// verifies the final SHA-1 hash, and writes to `output_path`.
    pub fn reconstruct_with_fetcher<F>(
        &self,
        local_path: &Path,
        output_path: &Path,
        plan: &DeltaPlan,
        mut fetch_range: F,
    ) -> Result<()>
    where
        F: FnMut(&ByteRange) -> Result<Vec<u8>>,
    {
        let mut out_file = File::create(output_path)
            .with_context(|| format!("creating temp output {}", output_path.display()))?;
        out_file.set_len(self.length)?;

        // 1. Copy all matched blocks from the local AppImage file (zero network!)
        if plan.matched_blocks > 0 && local_path.is_file() {
            let mut src = File::open(local_path)?;
            let src_len = src.metadata()?.len();
            let bs = self.blocksize;
            let mut block_buf = vec![0u8; bs];

            for (idx, maybe_off) in plan.matched_offsets.iter().enumerate() {
                let Some(src_off) = *maybe_off else {
                    continue;
                };
                let dst_off = idx as u64 * bs as u64;
                let write_len = ((self.length - dst_off).min(bs as u64)) as usize;
                let avail = src_len.saturating_sub(src_off).min(write_len as u64) as usize;
                block_buf[..write_len].fill(0);
                src.seek(SeekFrom::Start(src_off))?;
                src.read_exact(&mut block_buf[..avail])?;

                out_file.seek(SeekFrom::Start(dst_off))?;
                out_file.write_all(&block_buf[..write_len])?;
            }
        }

        // 2. Fetch ONLY missing byte ranges over HTTP Range requests
        for range in &plan.missing_ranges {
            let bytes = fetch_range(range)?;
            let expected = range.len() as usize;
            if bytes.len() != expected {
                bail!(
                    "range response size mismatch for bytes={}-{}: got {}, expected {}",
                    range.start,
                    range.end_inclusive,
                    bytes.len(),
                    expected
                );
            }
            out_file.seek(SeekFrom::Start(range.start))?;
            out_file.write_all(&bytes)?;
        }

        out_file.flush()?;
        drop(out_file);

        // 3. Verify complete reconstructed file SHA-1 against `.zsync` header
        if !self.sha1_hex.is_empty() {
            let actual = sha1_file_hex(output_path)?;
            if actual != self.sha1_hex {
                let _ = fs::remove_file(output_path);
                bail!(
                    "SHA-1 verification failed after delta reconstruction (expected {}, got {})",
                    self.sha1_hex,
                    actual
                );
            }
        }

        Ok(())
    }
}

fn find_header_boundary(raw: &[u8]) -> Option<(usize, usize)> {
    for i in 0..raw.len().saturating_sub(1) {
        if raw[i] == b'\n' && raw[i + 1] == b'\n' {
            return Some((i, i + 2));
        }
        if i + 3 < raw.len()
            && raw[i] == b'\r'
            && raw[i + 1] == b'\n'
            && raw[i + 2] == b'\r'
            && raw[i + 3] == b'\n'
        {
            return Some((i, i + 4));
        }
    }
    None
}

fn resolve_url(base_url: &str, relative: &str) -> String {
    if relative.starts_with("http://") || relative.starts_with("https://") {
        return relative.to_string();
    }
    if let Some(slash) = base_url.rfind('/') {
        format!("{}/{}", &base_url[..slash], relative.trim_start_matches('/'))
    } else {
        relative.to_string()
    }
}

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    html_url: Option<String>,
    assets: Vec<GitHubAsset>,
}

#[derive(Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
}

fn wildcard_matches(pattern: &str, text: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    if parts.len() == 1 {
        return pattern.eq_ignore_ascii_case(text);
    }
    let text_lower = text.to_lowercase();
    let mut cursor = 0usize;
    for (idx, part) in parts.iter().enumerate() {
        let p = part.to_lowercase();
        if p.is_empty() {
            continue;
        }
        if idx == 0 && !pattern.starts_with('*') {
            if !text_lower.starts_with(&p) {
                return false;
            }
            cursor = p.len();
        } else if idx == parts.len() - 1 && !pattern.ends_with('*') {
            return text_lower[cursor..].ends_with(&p);
        } else if let Some(pos) = text_lower[cursor..].find(&p) {
            cursor += pos + p.len();
        } else {
            return false;
        }
    }
    true
}

fn http_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .user_agent(concat!(
            "Veyra/", env!("CARGO_PKG_VERSION"), " (Linux Control Center; zsync delta updater)"
        ))
        .build()
        .into()
}

/// Checks whether a newer release exists for `item`, prioritizing `.zsync` delta metadata.
pub fn check_for_update(item: &AppImageItem) -> Result<UpdateAvailability> {
    let source = item
        .effective_update_info()
        .context("No update source configured or embedded in .upd_info")?;

    let agent = http_agent();

    match source {
        UpdateInfo::DirectZsync { url } => {
            let bytes = fetch_bytes(&agent, &url)?;
            let ctrl = ZsyncControl::parse(&bytes, &url)?;
            let local_sha1 = sha1_file_hex(&item.path)?;
            let up_to_date = !ctrl.sha1_hex.is_empty() && local_sha1 == ctrl.sha1_hex;
            Ok(UpdateAvailability {
                up_to_date,
                method: UpdateMethod::ZsyncDelta,
                current_version: item.version.clone(),
                latest_version: Some(ctrl.filename.clone()),
                zsync_url: Some(url),
                direct_download_url: Some(ctrl.target_url),
                target_sha1: Some(ctrl.sha1_hex),
                release_url: None,
                summary: if up_to_date {
                    "Already up to date (SHA-1 verified via zsync)".to_string()
                } else {
                    "Delta update available via zsync".to_string()
                },
            })
        }
        UpdateInfo::GitHubReleasesZsync {
            owner,
            repo,
            tag,
            pattern,
        } => {
            let api_url = if tag == "latest" {
                format!("https://api.github.com/repos/{owner}/{repo}/releases/latest")
            } else {
                format!("https://api.github.com/repos/{owner}/{repo}/releases/tags/{tag}")
            };
            let release: GitHubRelease = agent
                .get(&api_url)
                .header("Accept", "application/vnd.github+json")
                .call()
                .with_context(|| format!("fetching GitHub release for {owner}/{repo}"))?
                .body_mut()
                .read_json()?;

            let zsync_asset = release
                .assets
                .iter()
                .find(|a| wildcard_matches(&pattern, &a.name))
                .or_else(|| {
                    release
                        .assets
                        .iter()
                        .find(|a| a.name.to_lowercase().ends_with(".appimage.zsync"))
                });

            if let Some(asset) = zsync_asset {
                let bytes = fetch_bytes(&agent, &asset.browser_download_url)?;
                let ctrl = ZsyncControl::parse(&bytes, &asset.browser_download_url)?;
                let local_sha1 = sha1_file_hex(&item.path)?;
                let up_to_date = !ctrl.sha1_hex.is_empty() && local_sha1 == ctrl.sha1_hex;
                return Ok(UpdateAvailability {
                    up_to_date,
                    method: UpdateMethod::ZsyncDelta,
                    current_version: item.version.clone(),
                    latest_version: Some(release.tag_name.clone()),
                    zsync_url: Some(asset.browser_download_url.clone()),
                    direct_download_url: Some(ctrl.target_url),
                    target_sha1: Some(ctrl.sha1_hex),
                    release_url: release.html_url,
                    summary: if up_to_date {
                        format!("Up to date ({})", release.tag_name)
                    } else {
                        format!("{} ready via zsync binary delta", release.tag_name)
                    },
                });
            }

            // Fallback to full AppImage asset if upstream didn't upload .zsync
            let appimage_asset = find_arch_appimage_asset(&release.assets)
                .context("no matching .zsync or .AppImage asset found in GitHub release")?;
            let up_to_date = versions_match(item.version.as_deref(), &release.tag_name);
            Ok(UpdateAvailability {
                up_to_date,
                method: UpdateMethod::FullDownload,
                current_version: item.version.clone(),
                latest_version: Some(release.tag_name.clone()),
                zsync_url: None,
                direct_download_url: Some(appimage_asset.browser_download_url.clone()),
                target_sha1: None,
                release_url: release.html_url,
                summary: if up_to_date {
                    format!("Up to date ({})", release.tag_name)
                } else {
                    format!(
                        "{} available (no .zsync asset in release; full download fallback)",
                        release.tag_name
                    )
                },
            })
        }
        UpdateInfo::GitHubRepo { owner, repo } => {
            let api_url = format!("https://api.github.com/repos/{owner}/{repo}/releases/latest");
            let release: GitHubRelease = agent
                .get(&api_url)
                .header("Accept", "application/vnd.github+json")
                .call()
                .with_context(|| format!("fetching GitHub release for {owner}/{repo}"))?
                .body_mut()
                .read_json()?;

            // Always prefer `.AppImage.zsync` when available for true delta updates!
            if let Some(zsync_asset) = find_arch_zsync_asset(&release.assets) {
                let bytes = fetch_bytes(&agent, &zsync_asset.browser_download_url)?;
                let ctrl = ZsyncControl::parse(&bytes, &zsync_asset.browser_download_url)?;
                let local_sha1 = sha1_file_hex(&item.path)?;
                let up_to_date = !ctrl.sha1_hex.is_empty() && local_sha1 == ctrl.sha1_hex;
                return Ok(UpdateAvailability {
                    up_to_date,
                    method: UpdateMethod::ZsyncDelta,
                    current_version: item.version.clone(),
                    latest_version: Some(release.tag_name.clone()),
                    zsync_url: Some(zsync_asset.browser_download_url.clone()),
                    direct_download_url: Some(ctrl.target_url),
                    target_sha1: Some(ctrl.sha1_hex),
                    release_url: release.html_url,
                    summary: if up_to_date {
                        format!("Up to date ({})", release.tag_name)
                    } else {
                        format!("{} ready via zsync binary delta", release.tag_name)
                    },
                });
            }

            let appimage_asset = find_arch_appimage_asset(&release.assets)
                .context("no .AppImage asset found in latest GitHub release")?;
            let up_to_date = versions_match(item.version.as_deref(), &release.tag_name);
            Ok(UpdateAvailability {
                up_to_date,
                method: UpdateMethod::FullDownload,
                current_version: item.version.clone(),
                latest_version: Some(release.tag_name.clone()),
                zsync_url: None,
                direct_download_url: Some(appimage_asset.browser_download_url.clone()),
                target_sha1: None,
                release_url: release.html_url,
                summary: if up_to_date {
                    format!("Up to date ({})", release.tag_name)
                } else {
                    format!(
                        "{} available (upstream did not publish .zsync)",
                        release.tag_name
                    )
                },
            })
        }
        other => bail!("unsupported update source format: {}", other.display_summary()),
    }
}

/// Applies an update using pure-Rust `zsync` delta HTTP Range downloads whenever a `.zsync`
/// control file is available, falling back cleanly to full download only when upstream has none.
pub fn apply_update(
    local_path: &Path,
    availability: &UpdateAvailability,
    keep_backup: bool,
    mut on_progress: impl FnMut(String, f32),
) -> Result<DeltaStats> {
    let agent = http_agent();
    let staging = local_path.with_extension("veyra-updating");

    let stats = if let Some(zsync_url) = &availability.zsync_url {
        on_progress("Fetching .zsync block index…".to_string(), 0.05);
        let control_bytes = fetch_bytes(&agent, zsync_url)?;
        let ctrl = ZsyncControl::parse(&control_bytes, zsync_url)?;

        on_progress("Scanning local AppImage for reusable blocks…".to_string(), 0.15);
        let plan = ctrl.plan_delta(local_path)?;

        let total_ranges = plan.missing_ranges.len().max(1);
        let mut done_ranges = 0usize;
        let target_url = ctrl.target_url.clone();

        on_progress(
            format!(
                "Reusing {:.1}% locally — downloading {} delta range(s)…",
                plan.savings_percent(),
                plan.missing_ranges.len()
            ),
            0.25,
        );

        ctrl.reconstruct_with_fetcher(local_path, &staging, &plan, |range| {
            let hdr = format!("bytes={}-{}", range.start, range.end_inclusive);
            let resp = agent
                .get(&target_url)
                .header("Range", &hdr)
                .call()
                .with_context(|| format!("HTTP Range request {hdr} failed"))?;
            let status = resp.status();
            let data = resp
                .into_body()
                .with_config()
                .limit(512 * 1024 * 1024)
                .read_to_vec()?;

            done_ranges += 1;
            let pct = 0.25 + 0.65 * (done_ranges as f32 / total_ranges as f32);
            on_progress(
                format!("Downloaded delta chunk {done_ranges}/{total_ranges}…"),
                pct,
            );

            // If server ignored Range (200 OK instead of 206), slice out the requested range
            if status == 200 && data.len() as u64 > range.end_inclusive {
                Ok(data[range.start as usize..=range.end_inclusive as usize].to_vec())
            } else {
                Ok(data)
            }
        })?;

        DeltaStats {
            method: UpdateMethod::ZsyncDelta,
            total_bytes: plan.total_bytes,
            downloaded_bytes: plan.download_bytes,
            reused_bytes: plan.reused_bytes,
            savings_percent: plan.savings_percent(),
            backup_path: None,
        }
    } else if let Some(url) = &availability.direct_download_url {
        on_progress("Downloading full AppImage (no .zsync available)…".to_string(), 0.2);
        let bytes = fetch_bytes(&agent, url)?;
        fs::write(&staging, &bytes)?;
        let len = bytes.len() as u64;
        DeltaStats {
            method: UpdateMethod::FullDownload,
            total_bytes: len,
            downloaded_bytes: len,
            reused_bytes: 0,
            savings_percent: 0.0,
            backup_path: None,
        }
    } else {
        bail!("no download URL available");
    };

    // Make executable
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&staging)?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&staging, perms)?;
    }

    // Atomic swap with optional rollback backup
    on_progress("Finalizing atomic swap…".to_string(), 0.95);
    let backup_path = if keep_backup && local_path.exists() {
        let bak = local_path.with_extension("veyra-rollback");
        let _ = fs::copy(local_path, &bak);
        Some(bak)
    } else {
        None
    };

    fs::rename(&staging, local_path)
        .with_context(|| format!("replacing {}", local_path.display()))?;
    on_progress("Update complete!".to_string(), 1.0);

    Ok(DeltaStats {
        backup_path,
        ..stats
    })
}

fn fetch_bytes(agent: &ureq::Agent, url: &str) -> Result<Vec<u8>> {
    let resp = agent
        .get(url)
        .call()
        .with_context(|| format!("GET {url} failed"))?;
    let bytes = resp
        .into_body()
        .with_config()
        .limit(512 * 1024 * 1024)
        .read_to_vec()?;
    Ok(bytes)
}

fn find_arch_zsync_asset(assets: &[GitHubAsset]) -> Option<&GitHubAsset> {
    let arch = std::env::consts::ARCH;
    let aliases: &[&str] = match arch {
        "x86_64" => &["x86_64", "amd64", "x64"],
        "aarch64" => &["aarch64", "arm64"],
        _ => &[arch],
    };
    assets
        .iter()
        .find(|a| {
            let l = a.name.to_lowercase();
            l.ends_with(".appimage.zsync") && aliases.iter().any(|al| l.contains(al))
        })
        .or_else(|| {
            assets
                .iter()
                .find(|a| a.name.to_lowercase().ends_with(".appimage.zsync"))
        })
}

fn find_arch_appimage_asset(assets: &[GitHubAsset]) -> Option<&GitHubAsset> {
    let arch = std::env::consts::ARCH;
    let aliases: &[&str] = match arch {
        "x86_64" => &["x86_64", "amd64", "x64"],
        "aarch64" => &["aarch64", "arm64"],
        _ => &[arch],
    };
    assets
        .iter()
        .find(|a| {
            let l = a.name.to_lowercase();
            l.ends_with(".appimage") && aliases.iter().any(|al| l.contains(al))
        })
        .or_else(|| {
            assets
                .iter()
                .find(|a| a.name.to_lowercase().ends_with(".appimage"))
        })
}

fn versions_match(current: Option<&str>, tag: &str) -> bool {
    fn norm(s: &str) -> &str {
        s.trim().trim_start_matches('v').trim_start_matches('V')
    }
    let Some(cur) = current else {
        return false;
    };
    norm(cur).eq_ignore_ascii_case(norm(tag))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zsync_delta_reuses_unchanged_blocks_and_verifies_sha1() {
        let dir = tempfile::tempdir().unwrap();
        let old_path = dir.path().join("app-old.AppImage");
        let new_path = dir.path().join("app-reconstructed.AppImage");

        // Build a synthetic 256 KiB "old" binary with deterministic non-repeating block data
        let blocksize = 4096usize;
        let total_size = 64 * blocksize;
        let mut old_data = vec![0u8; total_size];
        for (i, b) in old_data.iter_mut().enumerate() {
            *b = ((i * 31 + (i >> 8) * 17 + (i >> 12) * 7) & 0xFF) as u8;
        }
        fs::write(&old_path, &old_data).unwrap();

        // Create "new" version where only 3 blocks out of 64 changed + 100 bytes shifted insertion
        let mut new_data = old_data.clone();
        for b in &mut new_data[10 * blocksize..12 * blocksize] {
            *b ^= 0xA5;
        }
        new_data.splice(40 * blocksize..40 * blocksize, vec![0x42u8; 333]);

        // Generate a real `.zsync` control file for `new_data`
        let control_bytes = ZsyncControl::generate_for_bytes(
            &new_data,
            "app-new.AppImage",
            "https://example.invalid/app-new.AppImage",
            blocksize,
        );
        let ctrl = ZsyncControl::parse(&control_bytes, "https://example.invalid/app.zsync")
            .unwrap();

        let plan = ctrl.plan_delta(&old_path).unwrap();
        // Even with a 333-byte mid-file insertion, rolling checksum matches blocks AFTER the shift!
        assert!(
            plan.savings_percent() > 80.0,
            "expected >80% delta reuse, got {:.1}% (matched {}/{})",
            plan.savings_percent(),
            plan.matched_blocks,
            plan.total_blocks
        );
        assert!(plan.download_bytes < (new_data.len() as u64) / 4);

        // Reconstruct by serving ONLY the requested missing byte ranges
        ctrl.reconstruct_with_fetcher(&old_path, &new_path, &plan, |range| {
            Ok(new_data[range.start as usize..=range.end_inclusive as usize].to_vec())
        })
        .unwrap();

        let reconstructed = fs::read(&new_path).unwrap();
        assert_eq!(reconstructed, new_data);
    }

    #[test]
    fn wildcard_matching_works_for_appimage_patterns() {
        assert!(wildcard_matches(
            "veditor-electron-*-linux-x86_64.AppImage.zsync",
            "veditor-electron-11.2.0-linux-x86_64.AppImage.zsync"
        ));
        assert!(!wildcard_matches(
            "veditor-electron-*-linux-x86_64.AppImage.zsync",
            "veditor-electron-11.2.0-linux-arm64.AppImage.zsync"
        ));
    }
}
