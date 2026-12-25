// Experimental temporal-three recognizer. 320 mono samples per 20 ms tick.
// It identifies a sound pattern, never the presence or absence of fire.
#pragma once
#include <math.h>
#include <stdbool.h>
#include <stdint.h>

typedef struct {
    int on, gap, count, tail, hz, cooldown;
} rhythm_t;

static int tone_hz(const int16_t *x) {
    // 50 Hz Goertzel bins over two common alarm bands. Reject broadband
    // sound and quiet bins. A halfway-between-bins sine puts ~40% in one.
    float energy = 0;
    for (int i = 0; i < 320; i++)
        energy += (float)x[i] * x[i];
    if (energy < 320.f * 220 * 220)
        return 0;
    float best = 0;
    int peak = 0;
    for (int f = 450; f <= 3700; f += 50) {
        if (f > 600 && f < 2600)
            continue;
        float c = 2 * cosf(6.28318530718f * f / 16000.f), a = 0, b = 0;
        for (int i = 0; i < 320; i++) {
            float y = x[i] + c * a - b;
            b = a;
            a = y;
        }
        float power = a * a + b * b - c * a * b;
        if (power > best) {
            best = power;
            peak = f;
        }
    }
    return best > 0.31f * 160.f * energy ? peak : 0;
}

static bool rhythm_tick(rhythm_t *r, int hz) {
    if (r->cooldown > 0)
        r->cooldown--;
    if (hz) {
        if (r->on == 0) {
            bool wide = r->count == 3;
            if (r->count && (r->gap < (wide ? 57 : 15) || r->gap > (wide ? 93 : 36) ||
                             hz - r->hz > 100 || r->hz - hz > 100))
                r->count = 0;
            r->hz = hz;
            r->gap = 0;
        }
        if (hz - r->hz > 100 || r->hz - hz > 100)
            r->on = 40;
        if (r->on < 40)
            r->on += 1 + r->tail;
        r->tail = 0;
    } else if (r->on) {
        if (++r->tail < 3)
            return false;
        bool valid = r->on >= 17 && r->on <= 34;
        r->on = r->tail = 0;
        r->gap = 3;
        r->count = valid ? r->count + 1 : 0;
    } else {
        if (r->gap < 100)
            r->gap++;
        // Require the second long pause as well. Reject repeated four-beep groups.
        if (r->count == 6 && r->gap >= 57) {
            r->count = 0;
            if (!r->cooldown) {
                r->cooldown = 60 * 50;
                return true;
            }
        }
        if (r->gap > 93)
            r->count = 0;
    }
    return false;
}
