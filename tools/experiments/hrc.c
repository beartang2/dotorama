// 실험: Holographic Radiance Cascades(arXiv 2505.02041)를 우리 게임에 쓸 수 있는가?
//
// 같은 2D 장면을 (1) HRC와 (2) 픽셀마다 광선 1024개를 쏜 정답으로 계산해 비교합니다.
//   gcc -O3 -march=native -ffast-math -fopenmp tools/experiments/hrc.c -lm -o /tmp/hrc
//   /tmp/hrc small                      광원 크기별 오차
//   /tmp/hrc map <지도.txt> <출력 이름>    마을의 벽 반사광. 지도는 hrc_map.py가 만듭니다
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#define S 256  // 한 변. 2의 거듭제곱
#define N 8    // log2(S)
#define RAYS 1024

typedef struct { float r, g, b; } Rgb;
typedef struct { Rgb light; float sigma; } Cell;  // 내는 빛, 1픽셀을 지날 때 막는 정도
typedef struct { Rgb light; float pass; } Span;   // 구간 하나: 더해지는 빛, 통과율

static Rgb add(Rgb a, Rgb b) { return (Rgb){a.r + b.r, a.g + b.g, a.b + b.b}; }
static Rgb mul(Rgb a, float k) { return (Rgb){a.r * k, a.g * k, a.b * k}; }
static Span join(Span near, Span far) {
    return (Span){add(near.light, mul(far.light, near.pass)), near.pass * far.pass};
}
static const Span CLEAR = {{0, 0, 0}, 1};

// 두 점 사이를 픽셀 경계마다 끊어 정확히 적분합니다. 픽셀 중심이 정수 좌표입니다.
static Span trace(const Cell *w, float x0, float y0, float x1, float y1) {
    float dx = x1 - x0, dy = y1 - y0, len = hypotf(dx, dy);
    int x = (int)floorf(x0 + .5f), y = (int)floorf(y0 + .5f);
    int sx = dx > 0 ? 1 : -1, sy = dy > 0 ? 1 : -1;
    float tx = dx ? (x + sx * .5f - x0) / dx : 9e9f, ty = dy ? (y + sy * .5f - y0) / dy : 9e9f;
    float gx = dx ? sx / dx : 9e9f, gy = dy ? sy / dy : 9e9f, t = 0;
    Span out = CLEAR;
    while (t < 1 && out.pass > 1e-4f) {
        float next = fminf(fminf(tx, ty), 1);
        if (x >= 0 && y >= 0 && x < S && y < S) {
            const Cell *c = &w[y * S + x];
            if (c->sigma > 0) {
                float pass = expf(-c->sigma * (next - t) * len);
                out = join(out, (Span){mul(c->light, 1 - pass), pass});
            }
        }
        t = next;
        if (tx < ty) { x += sx; tx += gx; } else { y += sy; ty += gy; }
    }
    return out;
}

static void reference(const Cell *w, Rgb *out) {
#pragma omp parallel for schedule(dynamic, 4)
    for (int y = 0; y < S; y++)
        for (int x = 0; x < S; x++) {
            Rgb sum = {0, 0, 0};
            for (int i = 0; i < RAYS; i++) {
                float a = (i + .5f) * 2 * (float)M_PI / RAYS;
                sum = add(sum, trace(w, x, y, x + cosf(a) * 2 * S, y + sinf(a) * 2 * S).light);
            }
            out[y * S + x] = mul(sum, 2 * (float)M_PI / RAYS);
        }
}

// ── HRC ──────────────────────────────────────────────
// T[n](x·2ⁿ, y, k): 점에서 v_n(k) = (2ⁿ, 2k-2ⁿ)만큼의 구간.  R[n](x·2ⁿ, y, i): 원뿔 i의 빛
static Span *T[N + 1];
static Rgb *R[N + 1];
static int columns(int n) { return S >> n; }
static Span *span(int n, int x, int y, int k) { return &T[n][((size_t)y * columns(n) + x) * ((1 << n) + 1) + k]; }
static Span span_at(int n, int x, int y, int k) {
    return x < columns(n) && y >= 0 && y < S ? *span(n, x, y, k) : CLEAR;
}
static Rgb cone_at(int n, int x, int y, int i) {
    if (n >= N || x >= columns(n) || y < 0 || y >= S) return (Rgb){0, 0, 0};
    return R[n][(((size_t)y * columns(n) + x) << n) + i];
}
static float arc(int n, int i) {
    float w = 1 << n;
    return atan2f(2 * (i + 1) - w, w) - atan2f(2 * i - w, w);
}

static void right_quadrant(const Cell *w) {
    for (int n = 0; n <= N; n++) {
        int step = 1 << n;
#pragma omp parallel for
        for (int y = 0; y < S; y++)
            for (int x = 0; x < columns(n); x++)
                for (int k = 0; k <= step; k++) {
                    Span *out = span(n, x, y, k);
                    if (n <= 2) {
                        *out = trace(w, x * step, y, x * step + step, y + 2 * k - step);
                        continue;
                    }
                    int half = step / 2, a = k / 2, b = (k + 1) / 2;  // 짝수면 a == b
                    Span lo = join(*span(n - 1, 2 * x, y, a), span_at(n - 1, 2 * x + 1, y + 2 * a - half, b));
                    Span hi = join(*span(n - 1, 2 * x, y, b), span_at(n - 1, 2 * x + 1, y + 2 * b - half, a));
                    *out = (Span){mul(add(lo.light, hi.light), .5f), (lo.pass + hi.pass) * .5f};
                }
    }
    for (int n = N - 1; n >= 0; n--) {
        int step = 1 << n;
#pragma omp parallel for
        for (int y = 0; y < S; y++)
            for (int x = 0; x < columns(n); x++)
                for (int i = 0; i < step; i++) {
                    Rgb sum = {0, 0, 0};
                    for (int side = 0; side < 2; side++) {
                        int edge = i + side, child = 2 * i + side, rise = 2 * edge - step;
                        float a = arc(n + 1, child);
                        Rgb f;
                        if (x & 1) {
                            Span near = *span(n, x, y, edge);
                            f = add(mul(near.light, a), mul(cone_at(n + 1, (x + 1) / 2, y + rise, child), near.pass));
                        } else {
                            Span near = *span(n + 1, x / 2, y, 2 * edge);
                            Rgb far = add(mul(near.light, a), mul(cone_at(n + 1, x / 2 + 1, y + 2 * rise, child), near.pass));
                            f = mul(add(cone_at(n + 1, x / 2, y, child), far), .5f);
                        }
                        sum = add(sum, f);
                    }
                    R[n][(((size_t)y * columns(n) + x) << n) + i] = sum;
                }
    }
}

static void hrc(const Cell *world, Rgb *out) {
    static Cell w[S * S], turned[S * S];
    static Rgb sum[S * S], turned_sum[S * S];
    memcpy(w, world, sizeof w);
    memset(sum, 0, sizeof sum);
    for (int turn = 0; turn < 4; turn++) {
        right_quadrant(w);
        for (int y = 0; y < S; y++)
            for (int x = 0; x < S; x++) sum[y * S + x] = add(sum[y * S + x], cone_at(0, x + 1, y, 0));
        for (int y = 0; y < S; y++)
            for (int x = 0; x < S; x++) {
                turned[(S - 1 - x) * S + y] = w[y * S + x];
                turned_sum[(S - 1 - x) * S + y] = sum[y * S + x];
            }
        memcpy(w, turned, sizeof w);
        memcpy(sum, turned_sum, sizeof sum);
    }
    // 논문의 십자 흐림. 막힌 정도가 다른 이웃은 섞지 않습니다.
    for (int y = 0; y < S; y++)
        for (int x = 0; x < S; x++) {
            Rgb total = mul(sum[y * S + x], 4);
            float weight = 4;
            for (int d = 0; d < 4; d++) {
                int nx = x + (d == 0) - (d == 1), ny = y + (d == 2) - (d == 3);
                if (nx < 0 || ny < 0 || nx >= S || ny >= S) continue;
                if ((world[ny * S + nx].sigma > 0) != (world[y * S + x].sigma > 0)) continue;
                total = add(total, sum[ny * S + nx]);
                weight++;
            }
            out[y * S + x] = mul(total, 1 / weight);
        }
}

// ── 비교 ──────────────────────────────────────────────
static float grey(Rgb c) { return (c.r + c.g + c.b) / 3; }

static void compare(const char *name, const Cell *w, const Rgb *truth, const Rgb *guess) {
    double error = 0, total = 0, rough = 0;
    long count = 0;
    for (int y = 2; y < S - 2; y++)
        for (int x = 2; x < S - 2; x++) {
            if (w[y * S + x].sigma > 0) continue;
            float t = grey(truth[y * S + x]), d = grey(guess[y * S + x]) - t;
            error += d * d, total += t, count++;
            // 무늬: 오차가 바로 옆 픽셀과 얼마나 다른지. 눈은 고르게 틀린 것보다 이것을 먼저 봅니다.
            float dx = grey(guess[y * S + x + 1]) - grey(truth[y * S + x + 1]) - d;
            rough += dx * dx;
        }
    double mean = total / count;
    printf("%-22s 평균 %.4f  오차 %5.1f%%  무늬 %5.1f%%\n", name, mean, 100 * sqrt(error / count) / mean, 100 * sqrt(rough / count) / mean);
}

static void save(const char *name, const Rgb *a, float scale) {
    FILE *f = fopen(name, "wb");
    fprintf(f, "P6 %d %d 255\n", S, S);
    for (int i = 0; i < S * S; i++) {
        float c[3] = {a[i].r, a[i].g, a[i].b};
        for (int j = 0; j < 3; j++) fputc((int)(255 * powf(fminf(c[j] * scale, 1), 1 / 2.2f)), f);
    }
    fclose(f);
}

static double now(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return t.tv_sec + t.tv_nsec * 1e-9;
}

static Cell world[S * S];
static Rgb truth[S * S], guess[S * S];

int main(int argc, char **argv) {
    for (int n = 0; n <= N; n++) {
        T[n] = malloc((size_t)S * columns(n) * ((1 << n) + 1) * sizeof(Span));
        R[n] = malloc(((size_t)S * columns(n) << n) * sizeof(Rgb));
    }
    if (argc > 1 && !strcmp(argv[1], "small")) {
        for (int radius = 16; radius >= 1; radius /= 2) {
            memset(world, 0, sizeof world);
            for (int y = 0; y < S; y++)
                for (int x = 0; x < S; x++) {
                    Cell *c = &world[y * S + x];
                    // 어느 크기든 내는 빛의 합이 같게 합니다.
                    if (hypotf(x - 90, y - 120) < radius) *c = (Cell){{16.f / radius, 13.f / radius, 9.f / radius}, 4};
                    if ((x > 140 && x < 160 && y > 80 && y < 130) || (x > 60 && x < 120 && y > 170 && y < 184)) c->sigma = 4;
                }
            reference(world, truth);
            hrc(world, guess);
            char name[64];
            snprintf(name, sizeof name, "광원 지름 %d픽셀", radius * 2);
            compare(name, world, truth, guess);
            snprintf(name, sizeof name, "small_%d_truth.ppm", radius * 2), save(name, truth, .5f);
            snprintf(name, sizeof name, "small_%d_hrc.ppm", radius * 2), save(name, guess, .5f);
        }
        return 0;
    }
    if (argc < 4) return fprintf(stderr, "사용법: hrc small | hrc map <지도.txt> <이름>\n"), 1;
    FILE *f = fopen(argv[2], "r");
    for (int i = 0; i < S * S; i++)
        if (fscanf(f, "%f %f %f %f", &world[i].light.r, &world[i].light.g, &world[i].light.b, &world[i].sigma) != 4) return 1;
    double a = now();
    reference(world, truth);
    double b = now();
    hrc(world, guess);
    printf("정답 %.1f초, HRC %.2f초 (CPU)\n", b - a, now() - b);
    compare(argv[3], world, truth, guess);
    char name[256];
    snprintf(name, sizeof name, "%s_truth.ppm", argv[3]), save(name, truth, 1);
    snprintf(name, sizeof name, "%s_hrc.ppm", argv[3]), save(name, guess, 1);
    snprintf(name, sizeof name, "%s_hrc.raw", argv[3]);
    f = fopen(name, "wb");
    fwrite(guess, sizeof guess, 1, f);
    fclose(f);
}
