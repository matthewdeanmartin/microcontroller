// Kikimimi. P4 local voice and temporal-three sound detector.
#include <stdio.h>
#include "esp_system.h"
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

#define RATE 16000
#define FRAMES 320
#define UART UART_NUM_0
static int16_t stereo[FRAMES * 2];
static int16_t mono[FRAMES];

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
    return mic;
}
static bool start_codec(esp_codec_dev_handle_t mic) {
    esp_codec_dev_sample_info_t format = {
        .bits_per_sample = 16, .channel = 2, .channel_mask = 3, .sample_rate = RATE};
    if (esp_codec_dev_open(mic, &format) != ESP_CODEC_DEV_OK)
        return false;
    ESP_ERROR_CHECK(gpio_set_direction(11, GPIO_MODE_INPUT));
    ESP_ERROR_CHECK(gpio_set_pull_mode(11, GPIO_PULLUP_ONLY));
    if (esp_codec_dev_set_in_gain(mic, 30.f) != ESP_CODEC_DEV_OK) {
        esp_codec_dev_close(mic);
        return false;
    }
    return true;
}

#include "esp_timer.h"
#include "model_path.h"
#include "esp_wn_models.h"
#include "esp_mn_models.h"
#include "esp_mn_speech_commands.h"
#include "alarm.h"

static const esp_wn_iface_t *wn;
static const esp_mn_iface_t *mn;
static model_iface_data_t *wake, *cmd;
static int16_t frame[2048];
static int nw, nc, used, window;
static rhythm_t pattern;
static int64_t timer, lease;
static bool live;
static esp_codec_dev_handle_t mic;
static i2c_master_bus_handle_t bus;
static const char *phrases[] = {
    "what time is it",         "show the clock",   "set a one minute timer",
    "set a five minute timer", "cancel the timer", "check the house",
    "send a notification",     "stop listening",   "test the alarm"};
static const char *events[] = {"TIME",  "CLOCK", "ONE",  "FIVE", "CANCEL",
                               "HOUSE", "PING",  "MUTE", "TEST"};

static void event(const char *id) {
    printf("KIKI1 %s\n", id);
    fflush(stdout);
}

static bool models(void) {
    srmodel_list_t *list = esp_srmodel_init("model");
    if (!list)
        return false;
    char *w = esp_srmodel_filter(list, ESP_WN_PREFIX, "hiesp");
    char *m = esp_srmodel_filter(list, ESP_MN_PREFIX, "en");
    if (!w || !m)
        return false;
    wn = esp_wn_handle_from_name(w);
    mn = esp_mn_handle_from_name(m);
    if (!wn || !mn)
        return false;
    wake = wn->create(w, DET_MODE_90);
    cmd = mn->create(m, 6000);
    if (!wake || !cmd)
        return false;
    nw = wn->get_samp_chunksize(wake);
    nc = mn->get_samp_chunksize(cmd);
    if (nw <= 0 || nc <= 0 || nw > 2048 || nc > 2048 || wn->get_samp_rate(wake) != RATE ||
        mn->get_samp_rate(cmd) != RATE || wn->get_channel_num(wake) != 1)
        return false;
    if (esp_mn_commands_alloc(mn, cmd) != ESP_OK)
        return false;
    for (int i = 0; i < sizeof(phrases) / sizeof(*phrases); i++)
        if (esp_mn_commands_add(i + 1, phrases[i]) != ESP_OK)
            return false;
    return esp_mn_commands_update() == NULL;
}

static void clear_speech(void) {
    used = window = 0;
    // WN9 in ESP-SR 2.6.2 faults in model_clean on this P4. Flush the
    // receptive field with silence when muting, while the ADC is closed.
    if (!live) {
        memset(frame, 0, sizeof(frame));
        for (int i = 0; i < RATE * 2; i += nw) {
            (void)wn->detect(wake, frame);
            if (i % (nw * 10) == 0)
                vTaskDelay(1);
        }
    }
    mn->clean(cmd);
    memset(frame, 0, sizeof(frame));
}

static void mute(void) {
    if (live) {
        if (esp_codec_dev_close(mic) != ESP_CODEC_DEV_OK)
            esp_restart();
        live = false;
    }
    lease = 0;
    clear_speech();
    pattern = (rhythm_t){0};
    memset(stereo, 0, sizeof(stereo));
    memset(mono, 0, sizeof(mono));
    event("MUTED");
}

static void action(int id) {
    if (id < 1 || id > sizeof(events) / sizeof(*events))
        return;
    const char *name = events[id - 1];
    if (!strcmp(name, "MUTE")) {
        mute();
        return;
    }
    if (!strcmp(name, "ONE"))
        timer = esp_timer_get_time() + 60000000LL;
    if (!strcmp(name, "FIVE"))
        timer = esp_timer_get_time() + 300000000LL;
    if (!strcmp(name, "CANCEL"))
        timer = 0;
    event(name);
}

static void consume(void) {
    if (rhythm_tick(&pattern, tone_hz(mono)))
        event("T3");
    for (int j = 0; j < FRAMES; j++) {
        // Give quiet, far-field speech headroom in the recognizer only.
        int value = mono[j] * 3;
        frame[used++] = value > 32767 ? 32767 : value < -32768 ? -32768 : value;
        if (used < (window ? nc : nw))
            continue;
        used = 0;
        if (!window) {
            if (wn->detect(wake, frame) == WAKENET_DETECTED) {
                mn->clean(cmd);
                window = RATE * 6;
                event("WAKE");
            }
        } else {
            esp_mn_state_t s = mn->detect(cmd, frame);
            window -= nc;
            if (s == ESP_MN_STATE_DETECTED) {
                esp_mn_results_t *res = mn->get_results(cmd);
                int id = (res && res->num > 0) ? res->command_id[0] : 0;
                clear_speech();
                if (id)
                    action(id);
                else
                    event("TIMEOUT");
                return;
            }
            if (s == ESP_MN_STATE_TIMEOUT || window <= 0) {
                clear_speech();
                event("TIMEOUT");
            }
        }
    }
}

// The only input transport is the programming cable. No microphone samples
// are returned. A lost host cannot leave an open-ended capture running.
static void control(char *line) {
    if (!strcmp(line, "STATUS"))
        event(live ? "LISTENING" : "MUTED");
    else if (!strcmp(line, "STOP"))
        mute();
    else if (!strcmp(line, "KEEP") && live)
        lease = esp_timer_get_time() + 10000000LL;
    else if (!strcmp(line, "START") && !live) {
        if (!mic)
            mic = microphone(bus);
        if (!mic || !start_codec(mic)) {
            event("MIC_ERROR");
            return;
        }
        live = true;
        lease = esp_timer_get_time() + 10000000LL;
        event("LISTENING");
    } else if (!strcmp(line, "TEST"))
        event("TEST");
    else if (!strcmp(line, "SYNTH") && !live) {
        // Feed a bounded, locally generated sample into the very same T3 code.
        rhythm_t check = {0};
        int n = 0;
        for (int tick = 0; tick < 400; tick++) {
            int k = tick % 200;
            for (int i = 0; i < 320; i++)
                mono[i] = (k < 125 && k % 50 < 25)
                              ? (int16_t)(2800 * sinf(i * 6.28318530718f * 3100 / 16000))
                              : 0;
            if (rhythm_tick(&check, tone_hz(mono)))
                n++;
            if (!(tick % 20))
                vTaskDelay(1);
        }
        event(n == 1 ? "SYNTH_OK" : "SYNTH_FAILED");
    }
}
static void run_ears(void) {
    ESP_ERROR_CHECK(gpio_set_level(53, 0));
    ESP_ERROR_CHECK(gpio_set_direction(53, GPIO_MODE_OUTPUT));
    i2c_master_bus_config_t i2c = {.i2c_port = I2C_NUM_0,
                                   .sda_io_num = 7,
                                   .scl_io_num = 8,
                                   .clk_source = I2C_CLK_SRC_DEFAULT,
                                   .glitch_ignore_cnt = 7,
                                   .flags.enable_internal_pullup = true};
    ESP_ERROR_CHECK(i2c_new_master_bus(&i2c, &bus));
    if (!uart_is_driver_installed(UART) &&
        uart_driver_install(UART, 1024, 0, 0, NULL, 0) != ESP_OK) {
        event("UART_ERROR");
        return;
    }
    if (!models()) {
        event("MODEL_ERROR");
        return;
    }
    event("READY");
    event("MUTED");
    char line[32];
    int len = 0;
    for (;;) {
        uint8_t ch;
        if (uart_read_bytes(UART, &ch, 1, live ? 0 : pdMS_TO_TICKS(40)) == 1) {
            do {
                if (ch == '\n') {
                    line[len] = 0;
                    control(line);
                    len = 0;
                } else if (len < 31)
                    line[len++] = ch;
            } while (uart_read_bytes(UART, &ch, 1, 0) == 1);
        }
        int64_t now = esp_timer_get_time();
        if (timer && now >= timer) {
            event("DONE");
            timer = 0;
        }
        if (live && now >= lease)
            mute();
        if (!live)
            continue;
        if (esp_codec_dev_read(mic, stereo, sizeof(stereo)) != ESP_CODEC_DEV_OK) {
            event("MIC_ERROR");
            mute();
            continue;
        }
        for (int j = 0; j < FRAMES; j++)
            mono[j] = stereo[j * 2];
        consume();
    }
}
static void worker(void *unused) {
    run_ears();
    vTaskDelete(NULL);
}
void tsuku_ears_start(void) {
    if (xTaskCreatePinnedToCore(worker, "kikimimi", 16384, NULL, 4, NULL, 1) != pdPASS)
        event("TASK_ERROR");
}
