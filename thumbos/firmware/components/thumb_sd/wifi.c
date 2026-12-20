// Expand the ESP-IDF configuration macros here. The media service lives in Rust.
#include <string.h>
#include "esp_event.h"
#include "esp_netif.h"
#include "esp_wifi.h"
#include "nvs_flash.h"
#include "mdns.h"
#include "../../src/sd_bindings.h"

#include <stdatomic.h>
static esp_netif_t *station, *access;
static atomic_bool direct, ready;
static atomic_uint disconnects;

int thumb_wifi_signal(int *channel, unsigned *losses) {
    wifi_ap_record_t ap;
    *losses = atomic_load(&disconnects);
    if (direct || !ready || esp_wifi_sta_get_ap_info(&ap) != ESP_OK) return 0;
    *channel = ap.primary;
    return ap.rssi;
}

#include "esp_system.h"
const char *thumb_reset_reason(void) {
    switch (esp_reset_reason()) {
    case ESP_RST_POWERON: return "Power on";
    case ESP_RST_BROWNOUT: return "Brownout";
    case ESP_RST_SW: return "Software restart";
    case ESP_RST_PANIC: return "Panic";
    case ESP_RST_WDT:
    case ESP_RST_INT_WDT:
    case ESP_RST_TASK_WDT: return "Watchdog";
    case ESP_RST_DEEPSLEEP: return "Deep sleep";
    case ESP_RST_EXT: return "External reset";
    default: return "Other";
    }
}
static wifi_config_t home;

uint32_t thumb_ip(void) {
    esp_netif_ip_info_t info;
    esp_netif_t *net = direct ? access : station;
    if (!net || !esp_netif_is_netif_up(net) ||
        esp_netif_get_ip_info(net, &info) != ESP_OK) return 0;
    return info.ip.addr;
}

static void on_wifi(void *arg, esp_event_base_t base, int32_t id, void *data) {
    if (!direct && (id == WIFI_EVENT_STA_START || id == WIFI_EVENT_STA_DISCONNECTED)) {
        if (id == WIFI_EVENT_STA_DISCONNECTED) atomic_fetch_add(&disconnects, 1);
        esp_wifi_connect();
    }
}

#define CHECK(call) do { esp_err_t result = (call); if (result != ESP_OK) return result; } while (0)
esp_err_t thumb_wifi_start(const char *ssid, const char *password) {
    wifi_config_t network = {0};
    if (!*ssid || strlen(ssid)>sizeof(network.sta.ssid) ||
        strlen(password)>sizeof(network.sta.password)) return ESP_ERR_INVALID_ARG;
    memcpy(network.sta.ssid, ssid, strlen(ssid));
    memcpy(network.sta.password, password, strlen(password));
    network.sta.threshold.authmode = WIFI_AUTH_WPA2_PSK;
    CHECK(nvs_flash_init());
    CHECK(esp_netif_init());
    CHECK(esp_event_loop_create_default());
    station = esp_netif_create_default_wifi_sta();
    if (!station) return ESP_ERR_NO_MEM;
    CHECK(esp_netif_set_hostname(station, "chonkster"));
    wifi_init_config_t init = WIFI_INIT_CONFIG_DEFAULT();
    CHECK(esp_wifi_init(&init));
    CHECK(esp_wifi_set_storage(WIFI_STORAGE_RAM));
    CHECK(esp_wifi_set_mode(WIFI_MODE_STA));
    CHECK(esp_wifi_set_config(WIFI_IF_STA, &network));
    CHECK(esp_event_handler_register(WIFI_EVENT, ESP_EVENT_ANY_ID, on_wifi, NULL));
    home = network;
    CHECK(esp_wifi_start());
    ready = true;
    // Advertise only the HTTPS endpoint. An unavailable multicast service
    // should not prevent operation via the IP learned over USB.
    if (mdns_init() == ESP_OK && mdns_hostname_set("chonkster") == ESP_OK) {
        mdns_service_add("thumbOS", "_https", "_tcp", 8443, NULL, 0);
    }
    return ESP_OK;
}


// Called only on the physical console. Stop the radio before loading the AP
// configuration so no default/open network is ever advertised.
esp_err_t thumb_direct(const char *password) {
    if (!ready) return ESP_ERR_INVALID_STATE;
    bool enable = password[0] != 0;
    if (enable == direct) return ESP_OK;
    wifi_config_t ap = {0};
    if (enable) {
        size_t n = strlen(password);
        if (n < 16 || n > 63) return ESP_ERR_INVALID_ARG;
        if (!access) access = esp_netif_create_default_wifi_ap();
        if (!access) return ESP_ERR_NO_MEM;
        memcpy(ap.ap.ssid, "Chonkster-Direct", sizeof("Chonkster-Direct"));
        memcpy(ap.ap.password, password, n);
        ap.ap.authmode = WIFI_AUTH_WPA2_PSK;
        ap.ap.channel = 6;
        ap.ap.max_connection = 3;
        ap.ap.beacon_interval = 100;
    }
    direct = true;
    esp_err_t rc=esp_wifi_stop();
    if (rc == ESP_OK) rc=esp_wifi_set_mode(enable ? WIFI_MODE_AP : WIFI_MODE_STA);
    if (rc == ESP_OK) rc=esp_wifi_set_config(enable ? WIFI_IF_AP : WIFI_IF_STA, enable ? &ap : &home);
    direct = enable;
    if (rc == ESP_OK) rc=esp_wifi_start();
    if (rc != ESP_OK) {
        esp_wifi_stop();
        direct = false;
        if (esp_wifi_set_mode(WIFI_MODE_STA)==ESP_OK && esp_wifi_set_config(WIFI_IF_STA,&home)==ESP_OK)
            esp_wifi_start();
    }
    return rc;
}
