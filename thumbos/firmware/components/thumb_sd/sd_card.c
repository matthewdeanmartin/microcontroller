// IDF supplies the host and slot defaults as C initializer macros.
// Only the P4 command loop calls these functions.
#include "driver/sdmmc_host.h"
#include "esp_vfs_fat.h"
#include "sd_pwr_ctrl_by_on_chip_ldo.h"
#include "sdmmc_cmd.h"
#include "../../src/sd_bindings.h"

static sdmmc_card_t *card;
static sd_pwr_ctrl_handle_t power;

esp_err_t thumb_sd_mount(void)
{
    if (card) return ESP_OK;
    sd_pwr_ctrl_ldo_config_t ldo = {.ldo_chan_id = 4};
    esp_err_t err = sd_pwr_ctrl_new_on_chip_ldo(&ldo, &power);
    if (err != ESP_OK) return err;

    sdmmc_host_t host = SDMMC_HOST_DEFAULT();
    host.slot = SDMMC_HOST_SLOT_0;
    host.max_freq_khz = SDMMC_FREQ_DEFAULT;
    host.pwr_ctrl_handle = power;
    sdmmc_slot_config_t slot = SDMMC_SLOT_CONFIG_DEFAULT();
    // Keep both slots at the same host clock. This board's 4-bit SD
    // path reported intermittent data CRC errors on long writes.
    slot.width = 1;
    esp_vfs_fat_sdmmc_mount_config_t cfg = {
        .format_if_mount_failed = false, .max_files = 10,
    };
    err = esp_vfs_fat_sdmmc_mount("/sd", &host, &slot, &cfg, &card);
    if (err != ESP_OK) {
        card = NULL;
        sd_pwr_ctrl_del_on_chip_ldo(power);
        power = NULL;
    }
    return err;
}

esp_err_t thumb_sd_eject(void)
{
    if (!card) return ESP_OK;
    esp_err_t err = esp_vfs_fat_sdcard_unmount("/sd", card);
    if (err != ESP_OK) return err;
    card = NULL;
    sd_pwr_ctrl_del_on_chip_ldo(power);
    power = NULL;
    return ESP_OK;
}


#include "driver/temperature_sensor.h"

// The Rust service serializes samples. Keep one driver handle for the life of the P4.
esp_err_t thumb_die_celsius(float *out) {
    static temperature_sensor_handle_t sensor;
    if (!sensor) {
        temperature_sensor_config_t cfg = TEMPERATURE_SENSOR_CONFIG_DEFAULT(10, 80);
        esp_err_t err = temperature_sensor_install(&cfg, &sensor);
        if (err != ESP_OK) return err;
        err = temperature_sensor_enable(sensor);
        if (err != ESP_OK) {
            temperature_sensor_uninstall(sensor);
            sensor = NULL;
            return err;
        }
    }
    return temperature_sensor_get_celsius(sensor, out);
}
