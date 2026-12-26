//! Called on the framework housekeeping task. Never change mode from the
//! HTTP or display task. Stop Wi-Fi before installing a private AP config.
use esp_idf_svc::sys::*;
use neonleaf::{direct::SSID, web::Shared};
use std::time::{Duration, Instant};
#[derive(Default)]
pub struct Radio {
    last: Option<Instant>,
    station: Option<Box<wifi_config_t>>,
}
impl Radio {
    pub fn tick(&mut self, reader: &Shared) {
        if self
            .last
            .is_some_and(|i| i.elapsed() < Duration::from_millis(250))
        {
            return;
        }
        self.last = Some(Instant::now());
        let action = {
            let Ok(mut r) = reader.try_lock() else { return };
            r.radio_ready();
            r.direct_action()
        };
        let Some(key) = action else {
            return;
        };
        let result = if let Some(ref key) = key {
            self.start(key).inspect_err(|_| {
                let _ = self.restore();
            })
        } else {
            self.restore()
        };
        if let Err(e) = result {
            eprintln!("Neonleaf radio change failed: {e}")
        }
        reader
            .lock()
            .unwrap()
            .direct_result(key.is_some(), result.is_ok());
    }
    fn start(&mut self, key: &str) -> Result<(), EspError> {
        let mut saved = Box::<wifi_config_t>::default();
        let mut ap = wifi_ap_config_t {
            ssid_len: SSID.len() as u8,
            channel: 6,
            max_connection: 2,
            authmode: wifi_auth_mode_t_WIFI_AUTH_WPA2_PSK,
            pairwise_cipher: wifi_cipher_type_t_WIFI_CIPHER_TYPE_CCMP,
            beacon_interval: 100,
            ..Default::default()
        };
        ap.ssid[..SSID.len()].copy_from_slice(SSID.as_bytes());
        ap.password[..key.len()].copy_from_slice(key.as_bytes());
        let mut config = wifi_config_t { ap };
        unsafe {
            esp!(esp_wifi_get_config(
                wifi_interface_t_WIFI_IF_STA,
                &mut *saved
            ))?;
            esp!(esp_wifi_set_storage(wifi_storage_t_WIFI_STORAGE_RAM))?;
            self.station = Some(saved);
            esp!(esp_wifi_stop())?;
            esp!(esp_wifi_set_mode(wifi_mode_t_WIFI_MODE_AP))?;
            // embedded-svc's router defaults to 192.168.71.1. Set the
            // certified address before AP_START starts the DHCP server.
            let net = esp_netif_get_handle_from_ifkey(c"WIFI_AP_DEF".as_ptr());
            if net.is_null() {
                return Err(EspError::from_infallible::<ESP_FAIL>());
            }
            let mut info = esp_netif_ip_info_t::default();
            info.ip.addr = u32::from_ne_bytes([192, 168, 4, 1]);
            info.gw.addr = info.ip.addr;
            info.netmask.addr = u32::from_ne_bytes([255, 255, 255, 0]);
            // ESP-IDF requires STOPPED even on a fresh (INIT) netif.
            let _ = esp_netif_dhcps_stop(net);
            esp!(esp_netif_set_ip_info(net, &info))?;
            esp!(esp_netif_dhcps_start(net))?;
            esp!(esp_wifi_set_config(
                wifi_interface_t_WIFI_IF_AP,
                &mut config
            ))?;
            esp!(esp_wifi_start())?;
        }
        // Require a running AP interface with the address in our TLS certificate.
        for _ in 0..25 {
            let mut info = esp_netif_ip_info_t::default();
            unsafe {
                let net = esp_netif_get_handle_from_ifkey(c"WIFI_AP_DEF".as_ptr());
                if !net.is_null()
                    && esp_netif_is_netif_up(net)
                    && esp_netif_get_ip_info(net, &mut info) == 0
                    && info.ip.addr.to_ne_bytes() == [192, 168, 4, 1]
                {
                    return Ok(());
                }
            }
            std::thread::sleep(Duration::from_millis(40));
        }
        Err(EspError::from_infallible::<ESP_FAIL>())
    }
    fn restore(&mut self) -> Result<(), EspError> {
        if let Some(mut saved) = self.station.take() {
            unsafe {
                esp!(esp_wifi_stop())?;
                esp!(esp_wifi_set_mode(wifi_mode_t_WIFI_MODE_STA))?;
                esp!(esp_wifi_set_config(
                    wifi_interface_t_WIFI_IF_STA,
                    &mut *saved
                ))?;
                esp!(esp_wifi_start())?;
                // The framework retries unfinished joins in its normal loop.
                let _ = esp_wifi_connect();
            }
        }
        Ok(())
    }
}
