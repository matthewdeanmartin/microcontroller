#include "main/alarm.h"
#include <stdio.h>
#include <assert.h>

static int simulate(int groups, int beeps, int hz, int alt, int width, int noise) {
    int hits = 0;
    rhythm_t r = {0};
    uint32_t seed = 1;
    for (int g = 0; g < groups; g++)
        for (int b = 0; b < beeps; b++) {
            for (int frame = 0; frame < width + (b == beeps - 1 ? 75 : 25); frame++) {
                int16_t x[320];
                for (int i = 0; i < 320; i++) {
                    seed = seed * 1664525 + 1013904223;
                    int f = g % 2 ? alt : hz;
                    x[i] = (int16_t)(noise * ((int)(seed >> 16) - 32768) / 32768.f +
                                     ((frame < width && frame != 12)
                                          ? 3200 * sin(6.28318530718 * f * i / 16000)
                                          : 0));
                }
                hits += rhythm_tick(&r, tone_hz(x));
            }
        }
    return hits;
}
int main(void) {
    assert(simulate(2, 3, 520, 520, 25, 600) == 1);
    assert(simulate(2, 3, 3125, 3125, 25, 600) == 1);
    assert(simulate(6, 3, 3100, 3100, 23, 600) == 1);
    assert(simulate(1, 3, 3100, 3100, 25, 0) == 0);
    assert(simulate(4, 4, 3100, 3100, 25, 0) == 0);
    assert(simulate(2, 3, 520, 3100, 25, 0) == 0);
    assert(simulate(2, 3, 740, 740, 25, 0) == 0);
    assert(simulate(2, 3, 3100, 3100, 6, 0) == 0);
    assert(simulate(2, 3, 3100, 3100, 75, 0) == 0);
    assert(simulate(2, 3, 0, 0, 25, 8000) == 0);
    puts("10 temporal-three tests passed");
}
