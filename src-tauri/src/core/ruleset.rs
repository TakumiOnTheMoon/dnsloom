//! GeoSite 规则集：下载 / 校验 / 统计 / 清理。
//!
//! 规则文件为纯文本域名列表（每行一个域名，`#` 开头为注释），
//! 兼容 MosDNS v5 `domain_set` 插件的 `files:` 字段。

use std::path::Path;
use std::time::Duration;

use serde::Serialize;

/// 单个规则集文件的定义
#[derive(Debug, Clone, Copy)]
pub struct RulesetFile {
    /// 本地文件名
    pub name: &'static str,
    /// 默认上游源（原始文本）
    pub url: &'static str,
    /// 界面展示名
    pub label: &'static str,
}

/// 需要维护的两个规则集文件
pub const RULESET_FILES: [RulesetFile; 2] = [
    RulesetFile {
        name: "geosite_cn.txt",
        url: "https://raw.githubusercontent.com/Loyalsoldier/v2ray-rules-dat/release/direct-list.txt",
        label: "国内直连 (geosite_cn)",
    },
    RulesetFile {
        name: "geosite_proxy.txt",
        url: "https://raw.githubusercontent.com/Loyalsoldier/v2ray-rules-dat/release/proxy-list.txt",
        label: "海外代理 (geosite_proxy)",
    },
];

/// 国内直连规则集文件名（`mosdns_gen` 依赖该常量做优雅降级判断）
pub const CN_FILE: &str = "geosite_cn.txt";
/// 海外代理规则集文件名
pub const PROXY_FILE: &str = "geosite_proxy.txt";

/// 有效行数下限：低于该值视为下载内容异常，不覆盖现有规则
pub const MIN_VALID_LINES: usize = 100;

/// 默认备用镜像前缀（主源不可达时回退）
pub const DEFAULT_FALLBACK_MIRROR: &str = "https://ghproxy.net/";

/// 单次下载超时
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(15);

/// 单个规则集文件的状态
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RulesetFileInfo {
    pub name: String,
    pub label: String,
    pub exists: bool,
    /// 有效条目数（非空且非注释行）
    pub line_count: usize,
    pub size_bytes: u64,
    /// 最近更新时间（RFC3339，UTC）；文件不存在时为 None
    pub updated_at: Option<String>,
}

/// 规则集整体状态
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RulesetStatus {
    pub rules_dir: String,
    pub files: Vec<RulesetFileInfo>,
    /// `geosite_cn.txt` 是否已就绪（可用作分流）
    pub ready: bool,
}

/// 统计一个规则文件的有效条目数（忽略空行与 `#` 注释行）
fn count_valid_lines(text: &str) -> usize {
    text.lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .count()
}

/// 读取单个规则文件的状态
fn file_info(rules_dir: &Path, file: &RulesetFile) -> RulesetFileInfo {
    let path = rules_dir.join(file.name);
    match std::fs::metadata(&path) {
        Ok(meta) => {
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            let updated_at = meta.modified().ok().map(crate::config::rfc3339);
            RulesetFileInfo {
                name: file.name.to_string(),
                label: file.label.to_string(),
                exists: true,
                line_count: count_valid_lines(&text),
                size_bytes: meta.len(),
                updated_at,
            }
        }
        Err(_) => RulesetFileInfo {
            name: file.name.to_string(),
            label: file.label.to_string(),
            exists: false,
            line_count: 0,
            size_bytes: 0,
            updated_at: None,
        },
    }
}

/// 读取规则集当前状态（不发起任何网络请求）
pub fn status(rules_dir: &Path) -> RulesetStatus {
    let files: Vec<RulesetFileInfo> = RULESET_FILES
        .iter()
        .map(|f| file_info(rules_dir, f))
        .collect();
    let ready = files
        .iter()
        .any(|f| f.name == CN_FILE && f.exists && f.line_count > 0);

    RulesetStatus {
        rules_dir: rules_dir.display().to_string(),
        files,
        ready,
    }
}

/// 判断某个规则文件是否可用（存在且有效条目数 > 0）
pub fn is_usable(rules_dir: &Path, name: &str) -> bool {
    let path = rules_dir.join(name);
    match std::fs::metadata(&path) {
        Ok(meta) if meta.len() > 0 => {
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            count_valid_lines(&text) > 0
        }
        _ => false,
    }
}

/// 规范化镜像前缀：非空时保证以 `/` 结尾
fn normalize_mirror(mirror: Option<&str>) -> Option<String> {
    mirror
        .map(|m| m.trim())
        .filter(|m| !m.is_empty())
        .map(|m| {
            if m.ends_with('/') {
                m.to_string()
            } else {
                format!("{m}/")
            }
        })
}

/// 生成候选下载地址：优先使用用户镜像，其次直连主源，最后回退默认镜像
fn candidates(url: &str, mirror: Option<&str>) -> Vec<String> {
    let mut list: Vec<String> = Vec::new();
    if let Some(m) = normalize_mirror(mirror) {
        list.push(format!("{m}{url}"));
    }
    list.push(url.to_string());
    let fallback = format!("{DEFAULT_FALLBACK_MIRROR}{url}");
    if !list.contains(&fallback) {
        list.push(fallback);
    }
    list
}

/// 下载单个规则文件：依次尝试候选地址，原子写入（先写 `.tmp`，校验通过再 rename）。
async fn download_one(
    client: &reqwest::Client,
    rules_dir: &Path,
    file: &RulesetFile,
    mirror: Option<&str>,
) -> Result<usize, String> {
    let mut last_err = String::from("没有可用的下载地址");

    for url in candidates(file.url, mirror) {
        match client.get(&url).send().await {
            Ok(resp) => {
                let resp = match resp.error_for_status() {
                    Ok(r) => r,
                    Err(e) => {
                        last_err = format!("{url} → HTTP 错误: {e}");
                        continue;
                    }
                };
                let bytes = match resp.bytes().await {
                    Ok(b) => b,
                    Err(e) => {
                        last_err = format!("{url} → 读取响应失败: {e}");
                        continue;
                    }
                };
                let text = String::from_utf8_lossy(&bytes).to_string();
                let lines = count_valid_lines(&text);
                if lines < MIN_VALID_LINES {
                    last_err = format!(
                        "{url} → 内容异常：仅 {lines} 条有效规则（低于 {MIN_VALID_LINES} 条下限）"
                    );
                    continue;
                }

                // 原子写入：先写临时文件，校验通过后 rename 覆盖正式文件
                let tmp = rules_dir.join(format!("{}.tmp", file.name));
                std::fs::write(&tmp, text.as_bytes())
                    .map_err(|e| format!("写入临时文件失败 {}: {e}", tmp.display()))?;
                let final_path = rules_dir.join(file.name);
                if let Err(e) = std::fs::rename(&tmp, &final_path) {
                    let _ = std::fs::remove_file(&tmp);
                    return Err(format!("替换规则文件失败 {}: {e}", final_path.display()));
                }
                return Ok(lines);
            }
            Err(e) => {
                last_err = format!("{url} → 请求失败: {e}");
            }
        }
    }

    Err(format!("{} 下载失败：{last_err}", file.name))
}

/// 下载 / 更新全部规则集文件。返回更新后的状态。
///
/// 只要国内直连规则集可用即视为部分成功（返回 `Ok`）；两个都失败才返回 `Err`。
pub async fn update(rules_dir: &Path, mirror: Option<&str>) -> Result<RulesetStatus, String> {
    std::fs::create_dir_all(rules_dir)
        .map_err(|e| format!("创建规则集目录失败 {}: {e}", rules_dir.display()))?;

    let client = reqwest::Client::builder()
        .timeout(DOWNLOAD_TIMEOUT)
        .user_agent("DnsLoom/ruleset-updater")
        .build()
        .map_err(|e| format!("初始化 HTTP 客户端失败: {e}"))?;

    let mut errors: Vec<String> = Vec::new();
    for file in RULESET_FILES.iter() {
        if let Err(e) = download_one(&client, rules_dir, file, mirror).await {
            errors.push(e);
        }
    }

    let st = status(rules_dir);
    if errors.len() == RULESET_FILES.len() || (!errors.is_empty() && !st.ready) {
        return Err(errors.join("；"));
    }
    Ok(st)
}

/// 清空规则集文件（回退到手动 `domestic_domains` 列表）
pub fn clear(rules_dir: &Path) -> Result<RulesetStatus, String> {
    if rules_dir.exists() {
        for file in RULESET_FILES.iter() {
            let path = rules_dir.join(file.name);
            if path.exists() {
                std::fs::remove_file(&path)
                    .map_err(|e| format!("删除规则文件失败 {}: {e}", path.display()))?;
            }
            // 顺带清理可能残留的临时文件
            let tmp = rules_dir.join(format!("{}.tmp", file.name));
            if tmp.exists() {
                let _ = std::fs::remove_file(&tmp);
            }
        }
    }
    Ok(status(rules_dir))
}
