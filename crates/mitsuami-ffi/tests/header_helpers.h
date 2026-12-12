/* Helpers for C callers: not part of the ABI. */

#ifdef __cplusplus
extern "C" {
#define MITSUAMI_INLINE inline
#else
#define MITSUAMI_INLINE static inline
#endif

/* A NUL-terminated string as mitsuami takes them. */
MITSUAMI_INLINE MitsuamiStr mitsuami_str(const char *s)
{
    size_t n = 0;
    if (s)
        while (s[n])
            ++n;
    MitsuamiStr out = {(const uint8_t *)s, n};
    return out;
}

/* No length: the layout decides. */
MITSUAMI_INLINE MitsuamiLength mitsuami_auto(void)
{
    MitsuamiLength l = {0, 0};
    return l;
}

/* A length in points (logical pixels). */
MITSUAMI_INLINE MitsuamiLength mitsuami_px(float points)
{
    MitsuamiLength l = {1, points};
    return l;
}

/* The platform's spacing: none, xs, sm, md, lg, xl, indent (0 to 6). */
MITSUAMI_INLINE MitsuamiLength mitsuami_spacing(unsigned token)
{
    MitsuamiLength l = {2, (float)token};
    return l;
}

/* A percentage of the container's size. */
MITSUAMI_INLINE MitsuamiLength mitsuami_percent(float percent)
{
    MitsuamiLength l = {3, percent};
    return l;
}

/* The content's natural size: a list as high as its rows. */
MITSUAMI_INLINE MitsuamiLength mitsuami_max_content(void)
{
    MitsuamiLength l = {6, 0};
    return l;
}

/* A fraction of a grid's free space: grid tracks only. */
MITSUAMI_INLINE MitsuamiLength mitsuami_fr(float fraction)
{
    MitsuamiLength l = {7, fraction};
    return l;
}

/* A grid track of one length: `mitsuami_fr(1)`, `mitsuami_max_content()`. */
MITSUAMI_INLINE MitsuamiTrack mitsuami_track(MitsuamiLength length)
{
    MitsuamiTrack t = {length, length};
    return t;
}

/* `mitsuami_set_text` with a NUL-terminated string. */
MITSUAMI_INLINE bool mitsuami_set_text_c(uint32_t id, uint32_t prop, const char *value)
{
    MitsuamiStr s = mitsuami_str(value);
    return mitsuami_set_text(id, prop, s.ptr, s.len);
}

#ifdef __cplusplus
}
#endif
