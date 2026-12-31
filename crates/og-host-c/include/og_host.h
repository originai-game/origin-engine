/* Origin Engine C ABI host (crates/og-host-c): the symbol table a native
 * shell registers with its JavaScript engine. An answer's memory is the
 * host's until the next entry is called on the thread. */
#ifndef OG_HOST_H
#define OG_HOST_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

enum {
  OG_UNDEFINED = 0,
  OG_BOOL = 1,
  OG_NUMBER = 2,
  OG_STRING = 3,    /* UTF-8, len bytes */
  OG_BYTES = 4,     /* a Uint8Array, len bytes */
  OG_FUNCTION = 7,  /* ptr: an OgDispatcher the shell keeps alive */
  OG_SHARED = 8,    /* the shared buffer, len bytes */
};

typedef struct OgValue {
  uint32_t tag;
  uint32_t len;
  double num;
  const void *ptr;
} OgValue;

typedef struct OgDispatcher {
  void *ctx;
  /* Payload and DispatchReply answer are OGWire bytes, never UTF-8 JSON. */
  void (*call)(void *ctx, uint32_t kind, uint32_t engine, uint32_t id,
               uint32_t query, double tick, double dt, double elapsed,
               const uint8_t *payload, size_t payload_len,
               const uint8_t **answer, size_t *answer_len);
  void (*invalidate)(void *ctx, bool moving);
} OgDispatcher;

typedef struct OgSymbol {
  const char *name;
  size_t arity;
  void (*call)(const OgValue *args, OgValue *out);
} OgSymbol;

const OgSymbol *og_c_symbols(size_t *count);
/* Resolve a live column described by MemoryColumn; NULL for unknown or retired memory. */
uint8_t *og_c_column(double address, uint32_t length);

/* The desktop window (feature `window`, src/window.rs). `open` answers OG_BYTES
 * containing OGWire Result<String> (renderer tier); `pump` is false once the window closed;
 * `capture` writes the last presented frame as a PNG (opened with keep);
 * `audio` answers OG_BYTES containing OGWire Option<NativeWindowAudio> (null without one);
 * byte answers are borrowed until the next C answer on this thread;
 * `loading` moves the loading screen the window opens with (0 to 1) or, negative, lifts it;
 * `fullscreen` puts the window fullscreen or takes it out; `locale` answers
 * the OS's locale tag (NULL for none), valid until the next call;
 * `leave` is false while a frame is drawn or a pipeline compiles that cannot be stopped: the shell then ends
 * the process, else it destroys the engine and `close` drops the renderer and the window. */
OgValue og_c_window_open(uint32_t engine, uint32_t width, uint32_t height,
                         const char *title, bool keep);
bool og_c_window_pump(void);
OgValue og_c_window_audio(void);
bool og_c_window_capture(const char *path);
void og_c_window_loading(float done);
void og_c_window_fullscreen(bool on);
const char *og_c_locale(void);
bool og_c_window_leave(void);
void og_c_window_close(void);

/* Platform services (src/platform.rs). `data_load` answers the game's saved
 * platform document (NULL for none), `data_save` writes it, both in the
 * player's data directory (OG_DATA_DIR overrides it). `provider_open` loads a
 * store's provider library, answering OG_BYTES with OGWire Result<void>.
 * The library exports OgValue og_provider_call(const uint8_t *, uint32_t):
 * request bytes encode the IDL's NativeProviderCall; reply must be OG_BYTES
 * containing OGWire Result<WireValue>, borrowed until the next library call.
 * `provider_call` copies that reply; no library or no byte reply is an error
 * value, never a null payload. Byte answers last until the next C answer on
 * this thread. Data document strings last until the next data load. */
const char *og_c_data_load(const char *game);
bool og_c_data_save(const char *game, const char *document);
OgValue og_c_provider_open(const char *path);
OgValue og_c_provider_call(const uint8_t *request, uint32_t len);

#ifdef __cplusplus
}
#endif

#endif
