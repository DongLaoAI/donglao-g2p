/* donglaog2p native core. See dgcore.h. Little-endian hosts only (checked in dg_open). */
#define _GNU_SOURCE
#include "dgcore.h"

#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <unistd.h>

#define HEADER_SIZE 72
#define LANG_VI 0
#define LANG_EN 1
#define LANG_SYM 2

enum { K_WORD = 0, K_PUNCT = 1, K_SPELL = 2, K_PHONEME = 3, K_DIGITS = 4 };

typedef struct {
    uint8_t kind, lang, mark;
    int32_t s, e;
} elem;

struct dg_dict {
    const uint8_t *base;
    size_t size;
    uint32_t flags, n_vocab, en_count, vi_count;
    const uint8_t *vocab_tab, *en_idx, *vi_idx, *blob;
    int boundary_id;
};

/* the elements of one text: owned by one dg_convert call, so calls from several threads do not share anything mutable */
typedef struct {
    elem *v;
    size_t cap;
} elems_t;

static char g_error[200];

const char *dg_error(void) { return g_error; }

static void fail(const char *msg, const char *detail) {
    snprintf(g_error, sizeof g_error, "%s%s%s", msg, detail ? ": " : "", detail ? detail : "");
}

static inline uint32_t rd32(const uint8_t *p) {
    uint32_t v;
    memcpy(&v, p, 4);
    return v;
}

dg_dict *dg_open(const char *path) {
    uint16_t probe = 1;
    if (*(uint8_t *)&probe != 1) {
        fail("big-endian host not supported", NULL);
        return NULL;
    }
    int fd = open(path, O_RDONLY);
    if (fd < 0) {
        fail("cannot open", path);
        return NULL;
    }
    struct stat st;
    if (fstat(fd, &st) != 0 || (size_t)st.st_size < HEADER_SIZE) {
        close(fd);
        fail("not a dictionary (too small)", path);
        return NULL;
    }
    void *map = mmap(NULL, (size_t)st.st_size, PROT_READ, MAP_SHARED, fd, 0);
    close(fd);
    if (map == MAP_FAILED) {
        fail("mmap failed", path);
        return NULL;
    }
    const uint8_t *b = (const uint8_t *)map;
    size_t size = (size_t)st.st_size;
    if (memcmp(b, "DGD1", 4) != 0 || rd32(b + 36) != size) {
        munmap(map, size);
        fail("not a dictionary (magic or size)", path);
        return NULL;
    }
    dg_dict *d = (dg_dict *)calloc(1, sizeof *d);
    if (!d) {
        munmap(map, size);
        fail("out of memory", NULL);
        return NULL;
    }
    d->base = b;
    d->size = size;
    d->flags = rd32(b + 4);
    d->n_vocab = rd32(b + 8);
    d->en_count = rd32(b + 12);
    d->vi_count = rd32(b + 16);
    uint32_t vocab_off = rd32(b + 20), en_off = rd32(b + 24), vi_off = rd32(b + 28), blob_off = rd32(b + 32);
    if ((uint64_t)vocab_off + 4ull * d->n_vocab > size || (uint64_t)en_off + 8ull * d->en_count > size ||
        (uint64_t)vi_off + 8ull * d->vi_count > size || blob_off > size) {
        munmap(map, size);
        free(d);
        fail("corrupt dictionary (offsets)", path);
        return NULL;
    }
    d->vocab_tab = b + vocab_off;
    d->en_idx = b + en_off;
    d->vi_idx = b + vi_off;
    d->blob = b + blob_off;
    d->boundary_id = -1;
    for (uint32_t i = 0; i < d->n_vocab; i++) {
        const uint8_t *s = d->blob + rd32(d->vocab_tab + 4 * i);
        if (s[0] == 2 && s[1] == 0xC2 && s[2] == 0xB7) d->boundary_id = (int)i; /* "·" */
    }
    return d;
}

void dg_close(dg_dict *d) {
    if (!d) return;
    munmap((void *)d->base, d->size);
    free(d);
}

/* ---- lookups ------------------------------------------------------------------------------------------------------ */

/* index entry: u32 key_off, u32 rec_off (relative to blob); key = u8 len + bytes; record = u8 n + n ids */
static const uint8_t *lookup(const dg_dict *d, const uint8_t *idx, uint32_t count, const uint8_t *key, size_t klen) {
    uint32_t lo = 0, hi = count;
    while (lo < hi) {
        uint32_t mid = lo + (hi - lo) / 2;
        const uint8_t *entry = idx + 8ull * mid;
        const uint8_t *k = d->blob + rd32(entry);
        size_t kl = k[0];
        size_t m = kl < klen ? kl : klen;
        int c = memcmp(k + 1, key, m);
        if (c == 0) c = (kl > klen) - (kl < klen);
        if (c == 0) return d->blob + rd32(entry + 4);
        if (c < 0) lo = mid + 1; else hi = mid;
    }
    return NULL;
}

/* ---- scanning ----------------------------------------------------------------------------------------------------- */

static inline int is_ascii_alpha(uint8_t c) { return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z'); }
static inline int is_ascii_space(uint8_t c) { return (c >= 9 && c <= 13) || (c >= 0x1c && c <= 0x20); }

static inline int is_letter_cp(uint32_t cp) {
    return (cp >= 0xC0 && cp <= 0x24F && cp != 0xD7 && cp != 0xF7) || (cp >= 0x1E00 && cp <= 0x1EFF);
}

/* decode one non-ASCII character; returns its length in bytes, 0 if invalid or longer than three bytes */
static inline int decode(const uint8_t *t, size_t n, size_t i, uint32_t *cp) {
    uint8_t c = t[i];
    if (c >= 0xC2 && c <= 0xDF && i + 1 < n && (t[i + 1] & 0xC0) == 0x80) {
        *cp = ((uint32_t)(c & 0x1F) << 6) | (t[i + 1] & 0x3F);
        return 2;
    }
    if (c >= 0xE0 && c <= 0xEF && i + 2 < n && (t[i + 1] & 0xC0) == 0x80 && (t[i + 2] & 0xC0) == 0x80) {
        *cp = ((uint32_t)(c & 0x0F) << 12) | ((uint32_t)(t[i + 1] & 0x3F) << 6) | (t[i + 2] & 0x3F);
        return 3;
    }
    return 0;
}

static int starts_ci(const uint8_t *t, size_t n, size_t i, const char *lit) {
    size_t k = strlen(lit);
    if (i + k > n) return 0;
    for (size_t j = 0; j < k; j++) {
        uint8_t c = t[i + j];
        if (c >= 'A' && c <= 'Z') c = (uint8_t)(c + 32);
        if (c != (uint8_t)lit[j]) return 0;
    }
    return 1;
}

/* a tag at t[i] == '<': returns its length and sets *what (0 none, 1 open vi, 2 open en, 3 close, 4 spell, 5 phoneme) */
static size_t match_tag(const uint8_t *t, size_t n, size_t i, int *what) {
    *what = 0;
    if (starts_ci(t, n, i, "<spell>")) {
        size_t j = i + 7;
        while (j < n && t[j] != '<') j++;
        if (j < n && starts_ci(t, n, j, "</spell>")) {
            *what = 4;
            return j + 8 - i;
        }
        return 0;
    }
    if (starts_ci(t, n, i, "<phoneme") && i + 8 < n && is_ascii_space(t[i + 8])) {
        size_t j = i + 8;
        while (j < n && is_ascii_space(t[j])) j++;
        if (!starts_ci(t, n, j, "ph=\"")) return 0;
        j += 4;
        while (j < n && t[j] != '"') j++;
        if (j >= n) return 0;
        j++;
        if (j < n && is_ascii_space(t[j])) {
            size_t k = j;
            while (k < n && is_ascii_space(t[k])) k++;
            if (starts_ci(t, n, k, "src=\"user\"")) j = k + 10;
        }
        if (j >= n || t[j] != '>') return 0;
        j++;
        while (j < n && t[j] != '<') j++;
        if (j < n && starts_ci(t, n, j, "</phoneme>")) {
            *what = 5;
            return j + 10 - i;
        }
        return 0;
    }
    if (starts_ci(t, n, i, "<en>")) { *what = 2; return 4; }
    if (starts_ci(t, n, i, "<vi>")) { *what = 1; return 4; }
    if (starts_ci(t, n, i, "</en>") || starts_ci(t, n, i, "</vi>")) { *what = 3; return 5; }
    return 0;
}

/* end of the word starting at i (a letter), or -1 for text this scanner does not handle */
static long scan_word(const uint8_t *t, size_t n, size_t i) {
    size_t j = i;
    for (;;) {
        while (j < n) {
            if (is_ascii_alpha(t[j])) { j++; continue; }
            if (t[j] >= 0x80) {
                uint32_t cp;
                int len = decode(t, n, j, &cp);
                if (len && is_letter_cp(cp)) { j += (size_t)len; continue; }
            }
            break;
        }
        size_t apo = 0;
        if (j < n && t[j] == '\'') apo = 1;
        else if (j + 2 < n && t[j] == 0xE2 && t[j + 1] == 0x80 && t[j + 2] == 0x99) apo = 3;
        if (!apo || j + apo >= n) return (long)j;
        uint8_t c = t[j + apo];
        int letter = is_ascii_alpha(c);
        if (!letter && c >= 0x80) {
            uint32_t cp;
            int len = decode(t, n, j + apo, &cp);
            letter = len && is_letter_cp(cp);
        }
        if (!letter) return (long)j;
        j += apo;
    }
}

static int push(elems_t *E, size_t *count, uint8_t kind, uint8_t lang, uint8_t mark, size_t s, size_t e) {
    if (*count == E->cap) {
        size_t cap = E->cap ? E->cap * 2 : 256;
        elem *grown = (elem *)realloc(E->v, cap * sizeof(elem));
        if (!grown) return -1;
        E->v = grown;
        E->cap = cap;
    }
    elem *x = &E->v[(*count)++];
    x->kind = kind; x->lang = lang; x->mark = mark; x->s = (int32_t)s; x->e = (int32_t)e;
    return 0;
}

/* returns the number of elements, -1 to refuse the text, -2 when out of memory */
static long scan(elems_t *E, const uint8_t *t, size_t n, int default_lang) {
    size_t count = 0, i = 0;
    int lang = default_lang;
    while (i < n) {
        uint8_t c = t[i];
        if (c < 0x80) {
            if (c == '<') {
                int what;
                size_t len = match_tag(t, n, i, &what);
                if (len) {
                    if (what == 1) lang = LANG_VI;
                    else if (what == 2) lang = LANG_EN;
                    else if (what == 3) lang = default_lang;
                    else if (push(E, &count, what == 4 ? K_SPELL : K_PHONEME, (uint8_t)lang, 0, i, i + len)) return -2;
                    i += len;
                    continue;
                }
                i++;
                continue;
            }
            if (is_ascii_alpha(c)) {
                long e = scan_word(t, n, i);
                if (e < 0 || push(E, &count, K_WORD, (uint8_t)lang, 0, i, (size_t)e)) return -2;
                i = (size_t)e;
                continue;
            }
            if (c >= '0' && c <= '9') {
                size_t j = i;
                while (j < n && t[j] >= '0' && t[j] <= '9') j++;
                if (push(E, &count, K_DIGITS, (uint8_t)lang, 0, i, j)) return -2;
                i = j;
                continue;
            }
            if (c == '.' || c == ',' || c == '!' || c == '?' || c == ';' || c == ':') goto punct;
            i++; /* blank or a symbol: not read */
            continue;
        }
        {
            uint32_t cp;
            int len = decode(t, n, i, &cp);
            if (len == 3 && cp == 0x2026) goto punct;
            if (len && is_letter_cp(cp)) {
                long e = scan_word(t, n, i);
                if (e < 0 || push(E, &count, K_WORD, (uint8_t)lang, 0, i, (size_t)e)) return -2;
                i = (size_t)e;
                continue;
            }
            return -1;
        }
    punct: {
        size_t j = i;
        int q = 0, ex = 0, dot = 0;
        for (;;) {
            if (j < n && (t[j] == '.')) { dot = 1; j++; }
            else if (j < n && t[j] == '?') { q = 1; j++; }
            else if (j < n && t[j] == '!') { ex = 1; j++; }
            else if (j < n && (t[j] == ',' || t[j] == ';' || t[j] == ':')) j++;
            else if (j + 2 < n && t[j] == 0xE2 && t[j + 1] == 0x80 && t[j + 2] == 0xA6) { dot = 1; j += 3; }
            else break;
        }
        if (push(E, &count, K_PUNCT, LANG_SYM, (uint8_t)(q ? '?' : ex ? '!' : dot ? '.' : ','), i, j)) return -2;
        i = j;
    }
    }
    return (long)count;
}

/* ---- output ------------------------------------------------------------------------------------------------------- */

typedef struct {
    char *buf;
    size_t cap, len;
    int started, overflow;
} writer;

static void put_item(writer *w, const char *s, size_t n) {
    size_t need = n + (w->started ? 1 : 0);
    if (w->len + need > w->cap) { w->overflow = 1; return; }
    if (w->started) w->buf[w->len++] = ' ';
    memcpy(w->buf + w->len, s, n);
    w->len += n;
    w->started = 1;
}

static inline int rank_of(uint8_t mark) { return mark == '?' ? 3 : mark == '!' ? 2 : mark == '.' ? 1 : 0; }

/* lower case for the Vietnamese table: ASCII, Latin-1 letters, A-breve, D-stroke, O-horn, U-horn and the Latin Extended
 * Additional block, exactly as str.lower() maps them; anything else is copied (and then simply not found). */
static long lower_utf8(const uint8_t *s, size_t n, uint8_t *out, size_t cap) {
    size_t o = 0;
    for (size_t i = 0; i < n;) {
        uint8_t c = s[i];
        if (o + 4 > cap) return -1;
        if (c < 0x80) { out[o++] = (c >= 'A' && c <= 'Z') ? (uint8_t)(c + 32) : c; i++; continue; }
        uint32_t cp;
        int len = decode(s, n, i, &cp);
        if (!len) return -1;
        if ((cp >= 0xC0 && cp <= 0xDE && cp != 0xD7) ) cp += 32;
        else if (cp == 0x102 || cp == 0x110 || cp == 0x1A0 || cp == 0x1AF) cp += 1;
        else if (cp >= 0x1EA0 && cp <= 0x1EF8 && (cp % 2) == 0) cp += 1;
        if (cp < 0x80) out[o++] = (uint8_t)cp;
        else if (cp < 0x800) { out[o++] = (uint8_t)(0xC0 | (cp >> 6)); out[o++] = (uint8_t)(0x80 | (cp & 0x3F)); }
        else { out[o++] = (uint8_t)(0xE0 | (cp >> 12)); out[o++] = (uint8_t)(0x80 | ((cp >> 6) & 0x3F)); out[o++] = (uint8_t)(0x80 | (cp & 0x3F)); }
        i += (size_t)len;
    }
    return (long)o;
}

static const uint8_t *find_word(const dg_dict *d, const uint8_t *t, const elem *e) {
    uint8_t key[256];
    size_t n = (size_t)(e->e - e->s);
    const uint8_t *w = t + e->s;
    if (e->lang == LANG_EN) {
        if (n > 255) return NULL;
        size_t o = 0;
        for (size_t i = 0; i < n; i++) {
            if (w[i] >= 0x80) {
                if (i + 2 < n && w[i] == 0xE2 && w[i + 1] == 0x80 && w[i + 2] == 0x99) { key[o++] = '\''; i += 2; continue; }
                return NULL; /* accents are folded by the Python side */
            }
            key[o++] = (w[i] >= 'A' && w[i] <= 'Z') ? (uint8_t)(w[i] + 32) : w[i];
        }
        return lookup(d, d->en_idx, d->en_count, key, o);
    }
    long m = lower_utf8(w, n, key, sizeof key);
    if (m < 0) return NULL;
    return lookup(d, d->vi_idx, d->vi_count, key, (size_t)m);
}

static void put_record(const dg_dict *d, writer *w, const uint8_t *rec, int flags) {
    uint8_t n = rec[0];
    for (uint8_t i = 0; i < n; i++) {
        uint8_t id = rec[1 + i];
        if ((int)id == d->boundary_id && !(flags & DG_SYLLABLES)) continue;
        if (id >= d->n_vocab) continue;
        const uint8_t *s = d->blob + rd32(d->vocab_tab + 4u * id);
        put_item(w, (const char *)(s + 1), s[0]);
    }
}

static int convert_elems(dg_dict *d, const uint8_t *t, const elems_t *E, long count, int flags, char *out, size_t out_cap,
                         size_t *out_len, int32_t *miss, size_t miss_cap, size_t *miss_n);

int dg_convert(dg_dict *d, const char *text, size_t n, int default_lang, int flags, char *out, size_t out_cap,
               size_t *out_len, int32_t *miss, size_t miss_cap, size_t *miss_n) {
    const uint8_t *t = (const uint8_t *)text;
    *out_len = 0;
    *miss_n = 0;
    if (n >= 0x7fffffff) return DG_BAIL;
    elems_t E = {NULL, 0};
    long count = scan(&E, t, n, default_lang);
    if (count == -1) { free(E.v); return DG_BAIL; }
    if (count < 0) { free(E.v); return DG_SMALL; }
    int status = convert_elems(d, t, &E, count, flags, out, out_cap, out_len, miss, miss_cap, miss_n);
    free(E.v);
    return status;
}

static int convert_elems(dg_dict *d, const uint8_t *t, const elems_t *E, long count, int flags, char *out, size_t out_cap,
                         size_t *out_len, int32_t *miss, size_t miss_cap, size_t *miss_n) {
    writer w = {out, out_cap, 0, 0, 0};
    int prev_kind = 0, prev_lang = LANG_SYM; /* 0 nothing yet, 1 punctuation, 2 a word */
    int seen_word = 0, sentence_start = 1;
    uint8_t pending = 0;
    size_t misses = 0;
    for (long k = 0; k <= count; k++) {
        const elem *e = k < count ? &E->v[k] : NULL;
        if (e && e->kind == K_PUNCT) {
            sentence_start = (e->mark == '.' || e->mark == '!' || e->mark == '?');
            if (!pending || rank_of(e->mark) > rank_of(pending)) pending = e->mark;
            continue;
        }
        if (pending) {
            char m = (char)pending;
            put_item(&w, &m, 1);
            prev_kind = 1;
            prev_lang = LANG_SYM;
            pending = 0;
        }
        if (!e) break;
        if (prev_kind == 2 && (flags & DG_WORD_MARKS)) put_item(&w, "|", 1);
        if ((flags & DG_LANG_MARKS) && (prev_kind == 0 || prev_lang != e->lang)) {
            if (e->lang == LANG_VI) put_item(&w, "<vi>", 4);
            else if (e->lang == LANG_EN) put_item(&w, "<en>", 4);
        }
        const uint8_t *rec = e->kind == K_WORD ? find_word(d, t, e) : NULL;
        if (rec) {
            put_record(d, &w, rec, flags);
        } else {
            if ((misses + 1) * DG_MISS_FIELDS > miss_cap) return DG_SMALL;
            int32_t *m = miss + misses * DG_MISS_FIELDS;
            m[0] = e->kind == K_WORD ? DG_MISS_WORD : e->kind;
            m[1] = e->lang; m[2] = e->s; m[3] = e->e;
            const elem *p = k > 0 ? &E->v[k - 1] : NULL, *q = k + 1 < count ? &E->v[k + 1] : NULL;
            int pe = p && p->kind == K_WORD && p->lang == LANG_EN, qe = q && q->kind == K_WORD && q->lang == LANG_EN;
            m[4] = pe ? p->s : -1; m[5] = pe ? p->e : -1;
            m[6] = qe ? q->s : -1; m[7] = qe ? q->e : -1;
            m[8] = (sentence_start || !seen_word) ? 1 : 0;
            char ph[24];
            int len = snprintf(ph, sizeof ph, "\x01%zu\x02", misses);
            put_item(&w, ph, (size_t)len);
            misses++;
        }
        prev_kind = 2;
        prev_lang = e->lang;
        seen_word = 1;
        sentence_start = 0;
        if (w.overflow) return DG_SMALL;
    }
    if (w.overflow) return DG_SMALL;
    *out_len = w.len;
    *miss_n = misses;
    return DG_OK;
}
