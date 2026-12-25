idf_component_register(SRCS "../../../kikimimi/main/ears.c"
    REQUIRES esp_wifi esp_wifi_remote esp_hosted mdns
    PRIV_REQUIRES esp_timer esp_driver_gpio esp_driver_i2c esp_driver_uart esp_driver_i2s espressif__esp_codec_dev espressif__esp-sr)
