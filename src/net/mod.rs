pub mod sntp;
pub mod telegram;
pub mod weather;
pub mod wifi;
pub mod worker;

use anyhow::anyhow;
use embedded_svc::http::client::Client as HttpClient;
use embedded_svc::io::Read;
use esp_idf_svc::http::client::{Configuration as HttpConfig, EspHttpConnection};
use std::time::Duration;

pub fn build_client() -> anyhow::Result<HttpClient<EspHttpConnection>> {
    let config = HttpConfig {
        timeout: Some(Duration::from_secs(20)),
        buffer_size: Some(4096),
        buffer_size_tx: Some(2048),
        crt_bundle_attach: Some(esp_idf_svc::sys::esp_crt_bundle_attach),
        ..Default::default()
    };
    let conn = EspHttpConnection::new(&config)?;
    Ok(HttpClient::wrap(conn))
}

pub fn read_full_body(resp: &mut impl Read, out: &mut Vec<u8>) -> anyhow::Result<()> {
    out.clear();
    let mut chunk = [0u8; 512];

    loop {
        let n = resp
            .read(&mut chunk)
            .map_err(|e| anyhow!("HTTP read: {:?}", e))?;
        if n == 0 {
            break;
        }

        out.extend_from_slice(&chunk[..n]);
        if out.len() > 16 * 1024 {
            return Err(anyhow!("The response exceeds 16 KB."));
        }
    }

    Ok(())
}
