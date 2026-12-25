#include "esp_vfs_fat.h"
#include "driver/sdspi_host.h"
#include "sdmmc_cmd.h"

// SPI2 is owned by the Rust panel driver. IDF arbitrates LCD and SD transactions.
uint64_t leaf_mount(void) {
    sdmmc_host_t host = SDSPI_HOST_DEFAULT();
    host.slot = SPI2_HOST;
    host.max_freq_khz = 10000;
    sdspi_device_config_t slot = SDSPI_DEVICE_CONFIG_DEFAULT();
    slot.host_id = SPI2_HOST;
    slot.gpio_cs = GPIO_NUM_41;
    esp_vfs_fat_mount_config_t cfg = {.max_files = 5, .format_if_mount_failed = false};
    sdmmc_card_t *card = NULL;
    if (esp_vfs_fat_sdspi_mount("/sd", &host, &slot, &cfg, &card) != ESP_OK) return 0;
    return (uint64_t)card->csd.capacity * card->csd.sector_size;
}
