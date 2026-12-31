//! 防泄漏自检命令：对当前监听的 listen_addr 发起 4 项真实 UDP 探针。

use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::core::probe::{self, ProbeResult, TYPE_A, TYPE_HTTPS};
use crate::core::supervisor::Supervisor;
use crate::models::DnsConfig;

/// 自检报告（给前端展示）
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SelfTestReport {
    /// 探针目标地址（listen_addr）
    pub address: String,
    /// 每一项探针结果
    pub probes: Vec<ProbeResult>,
    /// 全部通过数 / 总数
    pub passed: usize,
    pub total: usize,
    /// 结论
    pub summary: String,
    /// 针对失败项给出的修复建议
    pub advice: Vec<String>,
}

/// 前端的可选入参：指定要检查的自定义域名
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SelfTestOptions {
    /// 连通性探针域名（默认 example.com）
    pub connectivity_domain: Option<String>,
    /// 国内直连探针域名（默认 www.baidu.com）
    pub domestic_domain: Option<String>,
    /// 跨境探针域名（默认 www.google.com）
    pub overseas_domain: Option<String>,
    /// 过滤策略探针域名（默认 www.apple.com）
    pub strategy_domain: Option<String>,
}

/// 执行 4 项防泄漏自检
#[tauri::command]
pub async fn run_dns_self_test(
    supervisor: State<'_, Supervisor>,
    options: Option<SelfTestOptions>,
) -> Result<SelfTestReport, String> {
    let cfg: DnsConfig = supervisor.inner().get_config().await;
    let address = cfg.listen.trim().to_string();
    let opts = options.unwrap_or_default();

    let conn_domain = opts
        .connectivity_domain
        .unwrap_or_else(|| "example.com".to_string());
    let domestic = opts
        .domestic_domain
        .unwrap_or_else(|| "www.baidu.com".to_string());
    let overseas = opts
        .overseas_domain
        .unwrap_or_else(|| "www.google.com".to_string());
    let strategy = opts
        .strategy_domain
        .unwrap_or_else(|| "www.apple.com".to_string());

    let timeout = Duration::from_millis(2500);
    let mut probes: Vec<ProbeResult> = Vec::new();

    // 1) 服务连通性
    let mut p1 = probe::probe(
        "服务连通性",
        &address,
        &conn_domain,
        TYPE_A,
        timeout,
    )
    .await;
    if !p1.ok && p1.rcode == "TIMEOUT" {
        p1.detail = Some(format!(
            "查询超时：请确认已点击「启动服务」，且 DnsLoom 正在监听 {address}"
        ));
    }
    probes.push(p1);

    // 2) 国内直连池
    probes.push(
        probe::probe("国内直连池", &address, &domestic, TYPE_A, timeout).await,
    );

    // 3) 跨境安全池
    let p3 = probe::probe("跨境安全池", &address, &overseas, TYPE_A, timeout).await;
    probes.push(p3);

    // 4) 记录过滤策略：若配置开启了屏蔽，则预期 ANCOUNT == 0
    let strategy_blocks = cfg.leak_protection.block_https_record
        || cfg.leak_protection.block_aaaa_for_overseas;
    let qtype = if cfg.leak_protection.block_https_record {
        TYPE_HTTPS
    } else {
        probe::TYPE_AAAA
    };
    let mut p4 = probe::probe("记录过滤策略", &address, &strategy, qtype, timeout).await;
    if strategy_blocks {
        // 屏蔽生效时：应收到应答（NOERROR）但 ANCOUNT=0，或直接 reject
        let blocked_ok = p4.answer_count == 0;
        p4.ok = blocked_ok;
        p4.detail = Some(if blocked_ok {
            "屏蔽开关已开启，且目标记录类型未返回记录（符合预期）".to_string()
        } else {
            format!(
                "屏蔽开关已开启，但仍返回了 {} 条记录，请检查防泄漏策略",
                p4.answer_count
            )
        });
    } else {
        p4.detail = Some("未开启 HTTPS/AAAA 屏蔽，此项仅作连通性参考".to_string());
    }
    probes.push(p4);

    let passed = probes.iter().filter(|p| p.ok).count();
    let total = probes.len();

    let mut advice: Vec<String> = Vec::new();
    for p in &probes {
        if p.ok {
            continue;
        }
        match p.name.as_str() {
            "服务连通性" => advice.push(format!(
                "服务连通性失败（{}）：请确认 DnsLoom 服务已启动、监听地址为 {}，且端口未被占用。",
                p.rcode, address
            )),
            "国内直连池" => advice.push(format!(
                "国内直连池失败（{}）：请检查 domestic_doh 池是否有已启用的上游（如 https://doh.pub/dns-query）。",
                p.rcode
            )),
            "跨境安全池" => advice.push(
                "跨境安全池失败：请检查 overseas_doh 的 proxy_url 是否为 host:port 格式，且对应代理已启动。"
                    .to_string(),
            ),
            "记录过滤策略" => advice.push(
                "记录过滤策略未按预期生效：请确认「屏蔽 HTTPS/SVCB」或「屏蔽 AAAA」已开启。"
                    .to_string(),
            ),
            _ => {}
        }
    }

    let summary = if passed == total {
        format!("{passed}/{total} 项通过，当前未发现 DNS 泄漏迹象。")
    } else {
        format!("{passed}/{total} 项通过，请查看下方建议。")
    };

    Ok(SelfTestReport {
        address,
        probes,
        passed,
        total,
        summary,
        advice,
    })
}
