use esp_idf_svc::{
    http::{
        client::{Configuration, EspHttpConnection, FollowRedirectsPolicy},
        Method,
    },
    sys,
    tls::X509,
};
use miniframework::fetch::{Fetch, Fetched, Outgoing};
use std::{io, time::Duration};
pub static CA: &[u8] = concat!(include_str!("../certs/household-ca.crt"), "\0").as_bytes();
pub struct Local;
// Household lookups never follow a redirect, even to another known service.
impl Fetch for Local {
    fn get(&self, url: &str, accept: &str, limit: usize) -> io::Result<Fetched> {
        self.send(&Outgoing {
            method: "GET",
            url,
            headers: &[("Accept", accept)],
            body: &[],
            limit,
        })
    }
    fn send(&self, req: &Outgoing<'_>) -> io::Result<Fetched> {
        let method = match req.method {
            "GET" => Method::Get,
            "POST"
                if req
                    .url
                    .strip_prefix("https://")
                    .and_then(|s| s.strip_suffix("/api/v1/speak"))
                    .is_some_and(crate::router::valid_voice_host) =>
            {
                Method::Post
            }
            _ => return Err(io::Error::other("Unavailable peer operation")),
        };
        let limit = req.limit;
        let err = |e: sys::EspError| io::Error::other(e.to_string());
        let mut conn = EspHttpConnection::new(&Configuration {
            timeout: Some(Duration::from_secs(5)),
            server_certificate: Some(X509::pem_until_nul(CA)),
            follow_redirects_policy: FollowRedirectsPolicy::FollowNone,
            ..Default::default()
        })
        .map_err(err)?;
        let length = req.body.len().to_string();
        let mut headers = req.headers.to_vec();
        if !req.body.is_empty() {
            headers.push(("Content-Length", &length));
        }
        conn.initiate_request(method, req.url, &headers)
            .map_err(err)?;
        let mut sent = 0;
        while sent < req.body.len() {
            let n = conn.write(&req.body[sent..]).map_err(err)?;
            if n == 0 {
                return Err(io::Error::other("Peer closed"));
            }
            sent += n;
        }
        conn.initiate_response().map_err(err)?;
        let status = conn.status();
        let mut body = Vec::new();
        let mut buf = [0u8; 512];
        loop {
            let n = conn.read(&mut buf).map_err(err)?;
            if n == 0 {
                break;
            }
            if body.len() + n > limit {
                return Err(io::Error::other("Too large"));
            }
            body.extend_from_slice(&buf[..n]);
        }
        Ok(Fetched {
            status,
            body,
            content_type: "application/json".into(),
        })
    }
}
pub fn mount() -> io::Result<()> {
    let config = sys::esp_vfs_fat_mount_config_t {
        format_if_mount_failed: false,
        max_files: 6,
        allocation_unit_size: 4096,
        ..Default::default()
    };
    let mut handle = sys::WL_INVALID_HANDLE as sys::wl_handle_t;
    let rc = unsafe {
        sys::esp_vfs_fat_spiflash_mount_rw_wl(
            c"/data".as_ptr(),
            c"storage".as_ptr(),
            &config,
            &mut handle,
        )
    };
    if rc != 0 {
        return Err(io::Error::other(format!(
            "Mount failed {rc}. Storage retained."
        )));
    }
    Ok(())
}
