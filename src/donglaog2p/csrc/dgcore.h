/* donglaog2p native core: C ABI.
 *
 * dg_open      map a dictionary file (see dictbuild.py for the format); NULL on error, dg_error() says why
 * dg_close     unmap and free
 * dg_convert   second half of the front-end for one text: normalised, language-tagged UTF-8 in, phoneme stream out
 * dg_error     the last error message of dg_open (a shared buffer; read it right after a failed open)
 *
 * dg_convert reads what it can by lookup. Words it cannot read with certainty (heteronyms, words outside the dictionary,
 * spelled words, digits, explicit phonemes) are left as placeholders "\x01<n>\x02" in the output and described in `miss`, nine
 * int32 per miss: kind, lang, start, end, prev_start, prev_end, next_start, next_end, first. Offsets are bytes of `text`;
 * prev/next are the neighbouring English words (-1 if none) and `first` is 1 at the start of a sentence.
 * Text the core does not scan (characters outside ASCII, Latin letters and the ellipsis) is refused with DG_BAIL.
 */
/* dg_convert may be called from several threads at once on the same dg_dict: the dictionary is read-only and every call keeps
 * its own scratch memory. The caller supplies `out` and `miss` per call. */
#ifndef DGCORE_H
#define DGCORE_H
#include <stddef.h>
#include <stdint.h>

#define DG_OK 0
#define DG_BAIL 1
#define DG_SMALL 2

#define DG_SYLLABLES 1
#define DG_LANG_MARKS 2
#define DG_WORD_MARKS 4

#define DG_MISS_WORD 0
#define DG_MISS_SPELL 2
#define DG_MISS_PHONEME 3
#define DG_MISS_DIGITS 4
#define DG_MISS_FIELDS 9

typedef struct dg_dict dg_dict;

dg_dict *dg_open(const char *path);
void dg_close(dg_dict *d);
int dg_convert(dg_dict *d, const char *text, size_t n, int default_lang, int flags, char *out, size_t out_cap,
               size_t *out_len, int32_t *miss, size_t miss_cap, size_t *miss_n);
const char *dg_error(void);
#endif
