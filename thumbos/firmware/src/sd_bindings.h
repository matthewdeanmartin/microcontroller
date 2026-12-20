#include "esp_err.h"
#include "esp_tls.h"
esp_err_t thumb_wifi_start(const char *ssid, const char *password);
uint32_t thumb_ip(void);
esp_err_t thumb_direct(const char *password);
esp_err_t thumb_sd_mount(void);
esp_err_t thumb_sd_eject(void);

esp_err_t thumb_die_celsius(float *out);

int thumb_wifi_signal(int *channel, unsigned *losses);
const char *thumb_reset_reason(void);
