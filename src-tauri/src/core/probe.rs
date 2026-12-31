//! 轻量纯 Rust UDP DNS 探针：不依赖外部 dig/nslookup，双端表现一致。
//!
//! 只做最小 DNS 报文（标准查询），解析响应 header 的 RCODE / ANCOUNT 并统计延迟。

use std::time::{Duration, Instant};

use serde::Serialize;

/// 记录类型
pub const TYPE_A: u16 = 1;
pub const TYPE_AAAA: u16 = 28;
pub const TYPE_HTTPS: u16 = 65;

/// 单次探针的结果
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeResult {
    /// 探针名称（给用户看）
    pub name: String,
    /// 查询的域名
    pub qname: String,
    /// 查询的记录类型（A/AAAA/HTTPS）
    pub qtype: String,
    /// 是否成功收到应答（RCODE=0 且 ANCOUNT>=1）
    pub ok: bool,
    /// DNS RCODE 文本（NOERROR / NXDOMAIN / SERVFAIL …）或错误描述
    pub rcode: String,
    /// 应答记录数
    pub answer_count: u16,
    /// 延迟（毫秒）；失败时为 None
    pub latency_ms: Option<u64>,
    /// 解析出的 A 记录
    pub answers: Vec<String>,
    /// 附加说明或错误信息
    pub detail: Option<String>,
}

/// 构造最小 DNS Query 报文（RD=1）
fn build_query(id: u16, qname: &str, qtype: u16) -> Option<Vec<u8>> {
    let mut msg = Vec::with_capacity(64);
    msg.extend_from_slice(&id.to_be_bytes());
    msg.extend_from_slice(&[0x01, 0x00]); // flags: RD=1
    msg.extend_from_slice(&[0x00, 0x01]); // QDCOUNT=1
    msg.extend_from_slice(&[0x00, 0x00]); // ANCOUNT
    msg.extend_from_slice(&[0x00, 0x00]); // NSCOUNT
    msg.extend_from_slice(&[0x00, 0x00]); // ARCOUNT

    for label in qname.trim_end_matches('.').split('.') {
        if label.is_empty() || label.len() > 63 {
            return None;
        }
        msg.push(label.len() as u8);
        msg.extend_from_slice(label.as_bytes());
    }
    msg.push(0); // root label
    msg.extend_from_slice(&qtype.to_be_bytes());
    msg.extend_from_slice(&[0x00, 0x01]); // class IN
    Some(msg)
}

/// RCODE 文本
fn rcode_text(rcode: u8) -> &'static str {
    match rcode {
        0 => "NOERROR",
        1 => "FORMERR",
        2 => "SERVFAIL",
        3 => "NXDOMAIN",
        4 => "NOTIMP",
        5 => "REFUSED",
        _ => "OTHER",
    }
}

/// 跳过 DNS 名字（支持压缩指针），返回新的偏移
fn skip_name(buf: &[u8], mut pos: usize) -> Option<usize> {
    let mut hops = 0;
    loop {
        if pos >= buf.len() {
            return None;
        }
        let len = buf[pos];
        if len == 0 {
            return Some(pos + 1);
        }
        if len & 0xC0 == 0xC0 {
            // 压缩指针占 2 字节，名字到此结束
            return Some(pos + 2);
        }
        pos += 1 + len as usize;
        hops += 1;
        if hops > 128 {
            return None;
        }
    }
}

/// 从响应里解析 A 记录（用于展示）
fn parse_a_records(buf: &[u8], ancount: u16) -> Vec<String> {
    let mut out = Vec::new();
    let mut pos = 12;
    // 跳过 question 段（假定 1 条）
    let Some(after_qname) = skip_name(buf, pos) else {
        return out;
    };
    pos = after_qname + 4; // qtype + qclass
    for _ in 0..ancount.min(16) {
        let Some(next) = skip_name(buf, pos) else {
            break;
        };
        pos = next;
        if pos + 10 > buf.len() {
            break;
        }
        let rtype = u16::from_be_bytes([buf[pos], buf[pos + 1]]);
        let rdlen = u16::from_be_bytes([buf[pos + 8], buf[pos + 9]]) as usize;
        let rdata_start = pos + 10;
        if rdata_start + rdlen > buf.len() {
            break;
        }
        if rtype == TYPE_A && rdlen == 4 {
            out.push(format!(
                "{}.{}.{}.{}",
                buf[rdata_start],
                buf[rdata_start + 1],
                buf[rdata_start + 2],
                buf[rdata_start + 3]
            ));
        }
        pos = rdata_start + rdlen;
    }
    out
}

/// 向 address（形如 127.0.0.1:5335）发起一次 UDP 查询并解析结果。
pub async fn probe(
    name: &str,
    address: &str,
    qname: &str,
    qtype: u16,
    timeout: Duration,
) -> ProbeResult {
    let qtype_label = match qtype {
        TYPE_A => "A",
        TYPE_AAAA => "AAAA",
        TYPE_HTTPS => "HTTPS",
        _ => "A",
    }
    .to_string();

    let mut result = ProbeResult {
        name: name.to_string(),
        qname: qname.to_string(),
        qtype: qtype_label,
        ok: false,
        rcode: "TIMEOUT".to_string(),
        answer_count: 0,
        latency_ms: None,
        answers: Vec::new(),
        detail: None,
    };

    let Some(query) = build_query(0x444c, qname, qtype) else {
        result.rcode = "BAD_QUERY".to_string();
        result.detail = Some("域名格式非法".to_string());
        return result;
    };

    let sock = match tokio::net::UdpSocket::bind("0.0.0.0:0").await {
        Ok(s) => s,
        Err(e) => {
            result.rcode = "SOCKET".to_string();
            result.detail = Some(format!("无法创建 UDP socket: {e}"));
            return result;
        }
    };

    let started = Instant::now();
    if let Err(e) = sock.send_to(&query, address).await {
        result.rcode = "SEND_FAILED".to_string();
        result.detail = Some(format!("发送查询失败（目标 {address}）: {e}"));
        return result;
    }

    let mut buf = [0u8; 1024];
    match tokio::time::timeout(timeout, sock.recv_from(&mut buf)).await {
        Ok(Ok((len, _from))) => {
            let latency = started.elapsed().as_millis() as u64;
            if len < 12 {
                result.rcode = "SHORT_RESPONSE".to_string();
                result.detail = Some("应答过短".to_string());
                return result;
            }
            let rcode = buf[3] & 0x0F;
            let ancount = u16::from_be_bytes([buf[6], buf[7]]);
            result.latency_ms = Some(latency);
            result.rcode = rcode_text(rcode).to_string();
            result.answer_count = ancount;
            result.answers = parse_a_records(&buf[..len], ancount);
            result.ok = rcode == 0 && ancount >= 1;
            if rcode != 0 {
                result.detail = Some(format!("上游返回 {}（RCODE={rcode}）", rcode_text(rcode)));
            }
            result
        }
        Ok(Err(e)) => {
            result.rcode = "RECV_FAILED".to_string();
            result.detail = Some(format!("接收应答失败: {e}"));
            result
        }
        Err(_) => {
            result.rcode = "TIMEOUT".to_string();
            result.detail = Some(format!(
                "{}ms 内无应答：请确认 DnsLoom 服务已启动，且该域名的上游池可用",
                timeout.as_millis()
            ));
            result
        }
    }
}
