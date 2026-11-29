# AnimeVietsub native CEF acceptance — 2026-11-28

The Rust host keeps the provider parent and the real HDX/DU cross-origin iframe.
No Electron/Node host, direct-stream substitution, disabled sandbox or automated
security-challenge solving was used.

## Bugs corrected

1. CEF network service rejected cross-origin scripts/workers/XHR with
   `ERR_INVALID_ARGUMENT` when the resource callback replaced Chromium's Origin
   with the provider Origin. HDX showed its essential-assets error and created no
   video. The CEF adapter now preserves the browser-computed Origin. The Rust
   media transport retains the explicit playback headers for its own requests.
2. DU requests carried the resolver's negotiated User-Agent while the renderer
   exposed CEF's default User-Agent. The iframe reached security verification and
   did not create a video. Setting CEF's engine User-Agent from the same validated
   playback value made the renderer and request identity agree; DU then loaded
   its real 1080p video. Host policy, frame permissions and sandbox stayed enabled.

## Measurement

The opt-in `native_live_provider` harness resolves the public episode anew with
read-only saved sessions, then uses an isolated browser profile. Its sanitized
reports record only playback counters and booleans. A player may initially load a
paused preview; the harness records `initialPlayRequested` and invokes the normal
user play action before requiring audio/video/time to advance. It then pauses,
seeks forward 35 seconds, resumes, pauses again, seeks backward by 15 seconds
(a cross-segment window), resumes and closes through the trusted shell. Only
caption/subtitle TextTracks count as subtitle evidence;
metadata tracks are excluded.

The independent headful Chrome 158 diagnostic loaded the same DU iframe at HTTP
200, but DU displayed its developer-tools warning under CDP. That observation
helps distinguish network availability from native playback; it is not playback
acceptance. Native CEF playback counters are the acceptance evidence.

## Final live samples

Every row passed fresh resolve, decoded audio/video with advancing time, stable
pause, +35-second seek/resume, backward seek/resume and trusted close/clean exit.
Anime47 additionally required its advertised subtitle tracks and active cues.
HDX/DU were observed inside their real cross-origin iframe. `initialPlayRequested`
is recorded per report; it distinguishes user-started previews from autoplay.

| Provider / server | Decoded picture | Whole case | Text tracks | Sanitized evidence |
|---|---|---|---|---|
| animevietsub / HDX | 854×480 | 20912 ms | 0 advertised / 0 observed | [native-live-animevietsub-hdx.json](native-live-animevietsub-hdx.json) |
| animevietsub / DU | 1920×1080 | 13801 ms | 0 advertised / 0 observed | [native-live-animevietsub-du.json](native-live-animevietsub-du.json) |
| anime47 / FE | 1920×1080 | 9754 ms | 5 advertised / 5 observed | [native-live-anime47-fe.json](native-live-anime47-fe.json) |
| anime47 / NF | 1920×1080 | 13364 ms | 10 advertised / 10 observed | [native-live-anime47-nf.json](native-live-anime47-nf.json) |

## Limits

These are Linux x86_64 live samples, not every title/server or a long soak. Decoded
audio counters do not prove physical speaker output, and active cue counters do
not prove subtitle pixels. Sandbox was requested; the harness does not audit its
effectiveness. These reports were generated before the 15-second cross-segment
backward-seek assertion was added and must be rerun before they can support that
specific release check. Windows and complete-bundle update/install acceptance
remain separate release gates. No signed media URL, provider cookie, token,
credential or security-verification response body is committed in these reports.
