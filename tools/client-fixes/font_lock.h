/* one thread at a time at the letters */

// The loading screen draws from its own thread (LoadingScreenThread::Run, 00cabcb0) while the main thread already opens windows.
// Both load letters from FreeRealms.ttf through one FreeType face and one table of letters, and nothing in the 2014 program keeps
// them apart: one frees the piece of the file that the other is about to read, and the game ends at GFxWrap 23b0a8. So every
// method of GFxWrap's font (table at 2b0e90) that uses the face or the table, and the one that makes a font (table at 2b0e80),
// waits for the others. One lock for all fonts, as FreeType shares its working memory between them, and for the whole method, as
// the letter is copied out of the face at its end. Inside, only memory and the font's file are used, never another lock of the game.
// The picture of a letter (2b0eac, only for Chinese, Japanese and Korean ones) stays in the font after the method returns, so this
// lock does not cover its use. Only drawing asks for it. Two of the four places that draw movies (00cabbb4, 00a6a62a) take the
// render lock; for the other two (0083daaa, 00d55ba3) that is not proven.
//
// Whoever includes this names the Windows functions: LOCK_INIT, LOCK_ENTER, LOCK_LEAVE and PROTECT.
#ifndef FONT_TAKE
#define FONT_TAKE() LOCK_ENTER(font_lock)
#define FONT_GIVE() LOCK_LEAVE(font_lock)
#endif

static int font_lock[6];        // a CRITICAL_SECTION; the same thread may take it again

#define LOCKED(type, name, params, ...) \
    static type (__thiscall *name##_was) params; \
    static type __thiscall name params { FONT_TAKE(); type got = name##_was(__VA_ARGS__); FONT_GIVE(); return got; }

LOCKED(void *, font_create, (void *provider, void *name, int flags), provider, name, flags)
LOCKED(void *, font_destroy, (void *font, int release), font, release)
LOCKED(int, font_letter, (void *font, int code), font, code)                      // looks a letter up, or loads it and adds it
LOCKED(int, font_hinted_shape, (void *font, int index, int size), font, index, size)
LOCKED(int, font_hinted_picture, (void *font, int index, int size), font, index, size)
LOCKED(void *, font_shape, (void *font, int index, int size), font, index, size)
LOCKED(void *, font_picture, (void *font, int index, int size), font, index, size)
LOCKED(float, font_advance, (void *font, int index), font, index)
LOCKED(float, font_kerning, (void *font, int left, int right), font, left, right)
LOCKED(float, font_width, (void *font, int index), font, index)
LOCKED(float, font_height, (void *font, int index), font, index)
LOCKED(void *, font_bounds, (void *font, int index, void *rect), font, index, rect)

static const struct { int slot, method; void *was; const void *now; } font_methods[] = {      // both places in GFxWrap.dll
    { 0x2b0e84, 0x0688d0, &font_create_was, font_create },
    { 0x2b0e90, 0x0685f0, &font_destroy_was, font_destroy },
    { 0x2b0e9c, 0x068980, &font_letter_was, font_letter },
    { 0x2b0ea0, 0x066e30, &font_hinted_shape_was, font_hinted_shape },
    { 0x2b0ea4, 0x066e80, &font_hinted_picture_was, font_hinted_picture },
    { 0x2b0ea8, 0x066ed0, &font_shape_was, font_shape },
    { 0x2b0eac, 0x0680d0, &font_picture_was, font_picture },
    { 0x2b0eb0, 0x066f80, &font_advance_was, font_advance },
    { 0x2b0eb4, 0x0669a0, &font_kerning_was, font_kerning },
    { 0x2b0eb8, 0x066fb0, &font_width_was, font_width },
    { 0x2b0ebc, 0x066ff0, &font_height_was, font_height },
    { 0x2b0ec0, 0x0673a0, &font_bounds_was, font_bounds },
};
enum { FONT_METHODS = sizeof(font_methods) / sizeof(*font_methods), FONT_TABLES = 0x2b0e84, FONT_TABLES_SIZE = 0x40 };

// All of them or none: another GFxWrap.dll keeps its own.
static int lock_fonts(char *gfx) {
    DWORD old;
    for (int i = 0; i < FONT_METHODS; i++)
        if (*(char **)(gfx + font_methods[i].slot) != gfx + font_methods[i].method) return 0;
    if (!PROTECT(gfx + FONT_TABLES, FONT_TABLES_SIZE, 0x40, &old)) return 0;
    LOCK_INIT(font_lock);
    for (int i = 0; i < FONT_METHODS; i++) *(char **)font_methods[i].was = gfx + font_methods[i].method;
    for (int i = 0; i < FONT_METHODS; i++) *(const void **)(gfx + font_methods[i].slot) = font_methods[i].now;
    PROTECT(gfx + FONT_TABLES, FONT_TABLES_SIZE, old, &old);
    return 1;
}
