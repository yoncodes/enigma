use crate::AppState;
use crate::models::request::PaymentListReq;
use crate::models::response::{PaymentListRsp, PaymentListRspData, PaymentMethod};
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Json;
use common::{host, http_port};

fn header_first_token<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get(name)?
        .to_str()
        .ok()?
        .split(',')
        .next()
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

fn web_pre_pay_url(headers: &HeaderMap, fallback_authority: &str, timestamp_ms: i64) -> String {
    let scheme = match header_first_token(headers, "x-forwarded-proto") {
        Some(proto) if proto.eq_ignore_ascii_case("https") => "https",
        _ => "http",
    };
    let authority = header_first_token(headers, "x-forwarded-host")
        .or_else(|| header_first_token(headers, "host"))
        .unwrap_or(fallback_authority);
    format!("{scheme}://{authority}/sdk-pc-pay/pcpay.html?timestamp={timestamp_ms}")
}

pub async fn post(
    State(_): State<AppState>,
    headers: HeaderMap,
    axum::Json(req): axum::Json<PaymentListReq>,
) -> Json<PaymentListRsp> {
    tracing::info!("Received payment list request for user: {}", req.user_id);

    let fallback = format!("{}:{}", host(), http_port());
    let response = PaymentListRsp {
        code: 200,
        msg: "success".to_string(),
        data: PaymentListRspData {
            payments: vec![PaymentMethod {
                payment_method_type: "ALL".to_string(),
                payment_method: "1012".to_string(),
                payment_method_name: "Sonetto-Rs".to_string(),
                icon_url: "https://gamecms-res-hw.sl916.com/payment-method/worldpay.png"
                    .to_string(),
                pay_channel_id: 9,
                other_payment_methods: None,
                ext_payment_method_params: None,
            }],
            web_pre_pay_url: web_pre_pay_url(
                &headers,
                &fallback,
                chrono::Utc::now().timestamp_millis(),
            ),
        },
    };

    tracing::info!("Returning {} payment methods", response.data.payments.len());

    Json(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn prefers_forwarded_host_and_proto_for_web_pre_pay_url() {
        let mut headers = HeaderMap::new();
        headers.insert("host", HeaderValue::from_static("127.0.0.1:21000"));
        headers.insert(
            "x-forwarded-host",
            HeaderValue::from_static("sdk.example.com, proxy.internal"),
        );
        headers.insert("x-forwarded-proto", HeaderValue::from_static("https, http"));

        assert_eq!(
            web_pre_pay_url(&headers, "0.0.0.0:21000", 12345),
            "https://sdk.example.com/sdk-pc-pay/pcpay.html?timestamp=12345"
        );
    }

    #[test]
    fn uses_host_header_with_http_default() {
        let mut headers = HeaderMap::new();
        headers.insert("host", HeaderValue::from_static("192.168.1.50:21000"));

        assert_eq!(
            web_pre_pay_url(&headers, "0.0.0.0:21000", 67890),
            "http://192.168.1.50:21000/sdk-pc-pay/pcpay.html?timestamp=67890"
        );
    }

    #[test]
    fn falls_back_to_configured_host_and_port_without_headers() {
        let headers = HeaderMap::new();

        assert_eq!(
            web_pre_pay_url(&headers, "127.0.0.1:21000", 99),
            "http://127.0.0.1:21000/sdk-pc-pay/pcpay.html?timestamp=99"
        );
    }
}
