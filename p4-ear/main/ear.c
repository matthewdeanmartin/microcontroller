// One-shot microphone test for Waveshare ESP32-P4-WIFI6.
// The image is loaded into RAM. No network, filesystem, amplifier or flash writes.
#include <stdint.h>
#include <string.h>
#include "driver/gpio.h"
#include "driver/i2c_master.h"
#include "driver/i2s_std.h"
#include "driver/uart.h"
#include "esp_codec_dev.h"
#include "esp_codec_dev_defaults.h"
#include "esp_log.h"
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"

// IDF 5.5.3 P4 RAM images place .flash.init_array after _heap_start.
// Keep the heap from overwriting the constructors and startup callbacks.
#include "heap_memory_layout.h"
extern char _heap_start, _rodata_end;
SOC_RESERVE_MEMORY_REGION((intptr_t)&_heap_start, (intptr_t)&_rodata_end, ear_init);

#define RATE 16000
#define FRAMES 320
#define UART UART_NUM_0
static int16_t stereo[FRAMES * 2];
static int16_t mono[FRAMES];

static void say(const char *msg) { uart_write_bytes(UART, msg, strlen(msg)); }

static esp_codec_dev_handle_t microphone(i2c_master_bus_handle_t bus) {
    // Shared I2S clocks. TX sends silence and the board amplifier stays off.
    i2s_chan_handle_t rx, tx;
    i2s_chan_config_t ch = I2S_CHANNEL_DEFAULT_CONFIG(I2S_NUM_0, I2S_ROLE_MASTER);
    ch.dma_frame_num = FRAMES;
    ch.auto_clear = true;
    ESP_ERROR_CHECK(i2s_new_channel(&ch, &tx, &rx));
    i2s_std_config_t cfg = {.clk_cfg = I2S_STD_CLK_DEFAULT_CONFIG(RATE),
                            .slot_cfg = I2S_STD_PHILIPS_SLOT_DEFAULT_CONFIG(
                                I2S_DATA_BIT_WIDTH_16BIT, I2S_SLOT_MODE_STEREO),
                            .gpio_cfg = {.mclk = 13, .bclk = 12, .ws = 10, .dout = 9, .din = 11}};
    ESP_ERROR_CHECK(i2s_channel_init_std_mode(tx, &cfg));
    ESP_ERROR_CHECK(i2s_channel_init_std_mode(rx, &cfg));
    ESP_ERROR_CHECK(i2s_channel_enable(tx));
    ESP_ERROR_CHECK(i2s_channel_enable(rx));
    audio_codec_i2c_cfg_t ctrl = {
        .port = I2C_NUM_0, .addr = ES8311_CODEC_DEFAULT_ADDR, .bus_handle = bus};
    audio_codec_i2s_cfg_t iface = {.port = I2S_NUM_0, .rx_handle = rx, .tx_handle = tx};
    es8311_codec_cfg_t adc = {.ctrl_if = audio_codec_new_i2c_ctrl(&ctrl),
                              .gpio_if = audio_codec_new_gpio(),
                              .codec_mode = ESP_CODEC_DEV_WORK_MODE_ADC,
                              .use_mclk = true,
                              .pa_pin = -1,
                              .mclk_div = 256,
                              .no_dac_ref = true};
    esp_codec_dev_cfg_t codec = {.dev_type = ESP_CODEC_DEV_TYPE_IN,
                                 .codec_if = es8311_codec_new(&adc),
                                 .data_if = audio_codec_new_i2s_data(&iface)};
    if (!codec.data_if || !codec.codec_if)
        return NULL;
    esp_codec_dev_handle_t mic = esp_codec_dev_new(&codec);
    esp_codec_dev_sample_info_t format = {
        .bits_per_sample = 16, .channel = 2, .channel_mask = 3, .sample_rate = RATE};
    if (!mic || esp_codec_dev_open(mic, &format) != ESP_CODEC_DEV_OK)
        return NULL;
    if (esp_codec_dev_set_in_gain(mic, 30.0f) != ESP_CODEC_DEV_OK) {
        esp_codec_dev_close(mic);
        return NULL;
    }
    // Explicitly release the P4 output driver on the codec data input.
    ESP_ERROR_CHECK(gpio_set_direction(11, GPIO_MODE_INPUT));
    ESP_ERROR_CHECK(gpio_set_pull_mode(11, GPIO_PULLUP_ONLY));
    return mic;
}

void app_main(void) {
    ESP_ERROR_CHECK(gpio_set_level(53, 0));
    ESP_ERROR_CHECK(gpio_set_direction(53, GPIO_MODE_OUTPUT));
    i2c_master_bus_handle_t bus;
    i2c_master_bus_config_t i2c = {.i2c_port = I2C_NUM_0,
                                   .sda_io_num = 7,
                                   .scl_io_num = 8,
                                   .clk_source = I2C_CLK_SRC_DEFAULT,
                                   .glitch_ignore_cnt = 7,
                                   .flags.enable_internal_pullup = true};
    ESP_ERROR_CHECK(i2c_new_master_bus(&i2c, &bus));
    ESP_ERROR_CHECK(uart_driver_install(UART, 1024, 2048, 0, NULL, 0));
    ESP_ERROR_CHECK(uart_set_baudrate(UART, 921600));
    esp_log_level_set("*", ESP_LOG_NONE);
    bool found = i2c_master_probe(bus, 0x18, 100) == ESP_OK;
    // The ADC stays off until a complete command arrives from the cable.
    char buf[24];
    unsigned len = 0;
    for (;;) {
        uint8_t ch;
        if (uart_read_bytes(UART, &ch, 1, pdMS_TO_TICKS(500)) != 1)
            continue;
        if (ch != '\n') {
            if (len < sizeof(buf) - 1)
                buf[len++] = (char)ch;
            continue;
        }
        buf[len] = 0;
        len = 0;
        if (!strcmp(buf, "PROBE"))
            say(found ? "EAR ES8311 READY\n" : "EAR NO CODEC\n");
        if (!found || strcmp(buf, "LISTEN 4"))
            continue;
        esp_codec_dev_handle_t mic = microphone(bus);
        if (!mic) {
            say("EAR INIT FAILED\n");
            return;
        }
        // Discard the ADC start-up transient, then deliver one four-second take.
        for (int i = -12; i < 4 * RATE / FRAMES; i++) {
            if (esp_codec_dev_read(mic, stereo, sizeof(stereo)) != ESP_CODEC_DEV_OK) {
                esp_codec_dev_close(mic);
                say("EAR READ FAILED\n");
                return;
            }
            if (i < 0)
                continue;
            if (i == 0)
                say("EAR PCM16 16000 64000\n");
            for (int j = 0; j < FRAMES; j++)
                mono[j] = stereo[2 * j];
            uart_write_bytes(UART, mono, sizeof(mono));
        }
        esp_codec_dev_close(mic);
        say("EAR STOPPED\n");
        return;
    }
}
