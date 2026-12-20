idf_component_register(SRCS "sd_card.c" "wifi.c"
    PRIV_REQUIRES fatfs sdmmc esp_driver_sdmmc esp_driver_tsens esp_netif esp_event esp_wifi esp-tls nvs_flash)
