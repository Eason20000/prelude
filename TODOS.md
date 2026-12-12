# TODOS — Deferred and Open Items

This file consolidates all confirmed but not-yet-fixed items after `fa0bcce`.
Prior decisions: **malformed MIDI will be handled uniformly by a future
state-machine parser rewrite**, **seek while paused stays blank until playback
resumes**, **backward page turns cut directly**, **Stop clears the canvas**, and
**growth rate remains tied to note length**. `README.md` intentionally contains
no roadmap; `AGENTS.md` describes the current state, while this file is the
detailed checklist.

Convention: each entry provides full context, defect location, expected
behavior, and rationale. Priority levels use the review scale (mainly P2/P3;
deferred items are not ranked as P0 to avoid misleading severity). `file:line`
references are based on the `fa0bcce` snapshot and may drift by about one line
with subsequent edits.

---

## A. Engine — Deferred to State-Machine Rewrite

The subsections in `src/engine.rs` below are facets of the same parser. Patching
them individually would create conflicting fixes, so they are deferred together
for subsequent research.

### A1. `tempo=0` Causes `calculate_measure_map` to Hang — `src/engine.rs:469-490`

- **Context**: `calculate_measure_map` advances `current_tick` by time
  signature, but `current_time` is derived from `seconds_for_tick(end_tick)`;
  `end_time` is clamped with `.max(current_time)`.
- **Location**: `src/engine.rs:476` uses `.max` to mask non-monotonic tempo.
  When `us_per_quarter==0`, time never advances, the exit condition
  `current_time > total_length+5.0` is never met, and zero-length measures are
  appended indefinitely.
- **Expected**: In the future state-machine parser, reject `us_per_quarter==0`
  or clamp it to a valid lower bound instead of masking with `max`.
- **Rationale**: Requires a malformed file; low probability but severity is
  hang-level. Best addressed uniformly in a single rewrite; deferred to
  subsequent research.

### A2. Phantom Measures and Empty-File Fallback — `src/engine.rs:488-500`

- **Context**: `calculate_measure_map` uses `total_length+5.0` as a fudge to
  generate one extra beat; when the table is empty it falls back to a synthetic
  `0..max(total,2.0)` 4/4 measure.
- **Location**: `src/engine.rs:488` magic number; `src/engine.rs:493-499` empty
  file is disguised as a 2 s song.
- **Expected**: Define empty-file and tail semantics uniformly in the state
  machine (reject or represent explicitly as "no measures") instead of relying
  on magic numbers.
- **Rationale**: Currently affects only display and density ratio, with no
  playback-correctness risk; deferred to subsequent research.

### A3. Silent Time-Signature Fix and Barline Drift — `src/engine.rs:465-468`

- **Context**: `num.max(1)` fixes `num==0`, `den=1<<den_pow.min(16)` silently
  clamps a corrupt `den_pow`, and `ticks_per_measure=num*tpq*4/den` truncates
  with integer division.
- **Location**: `src/engine.rs:466-468` does not report corrupt time signatures
  and uses integer division, causing cumulative barline drift.
- **Expected**: In the state machine, report corrupt time signatures or apply an
  explicit policy, and keep barline precision with rational/fractional
  arithmetic in the tick domain.
- **Rationale**: Rare in real libraries; a fix would require fractional
  arithmetic and is best handled together with the rewrite; deferred to
  subsequent research.

### A4. Mid-Measure Time-Signature Change Misaligned — `src/engine.rs:459-464`

- **Context**: Time-signature switches only at measure boundaries
  (`while meter_idx+1 … current_tick >= …`).
- **Location**: A change that falls inside a measure is stretched until the next
  measure takes effect, shifting all downstream downbeats.
- **Expected**: Split the current measure at the change tick instead of waiting
  for the next measure.
- **Rationale**: Rare but a genuine error; fixing it requires restructuring
  measure generation and is best deferred to the state-machine rewrite; for
  subsequent research.

### A5. FIFO Pairing Mismatch for Same `(channel,key)` — `src/engine.rs:516-522`

- **Context**: `note_intervals` uses a `Vec` with linear `position()` to find
  the first pending note; dangling `NoteOn` is extended to `total_length`.
- **Location**: On legato or re-strike of the same key, the second `NoteOn` is
  mismatched via FIFO and the second dangling note becomes an EOF ghost; a LIFO
  stack is required.
- **Expected**: Use `HashMap<(ch,key), Vec<start>>` with stack (LIFO) pairing.
- **Rationale**: Affects visual ghost notes and density counts, but is part of
  parsing semantics; to be unified in the state machine; deferred to subsequent
  research.

### A6. Tail-Length Policy for Dangling and Orphan Notes — `src/engine.rs:425-426,534-544`

- **Context**: Dangling `NoteOn` is uniformly extended to `total_length`, where
  `total_length` is taken from the last event regardless of type; orphan
  `NoteOff` is silently ignored; zero-length `(t-start).max(0.0)` is retained.
- **Location**: `src/engine.rs:425` produces an overlong tail if the last event
  is CC/SysEx, and zero duration if the last event itself is `NoteOn`;
  `src/engine.rs:516-530` invisible zero-length notes still contribute to
  density; `src/engine.rs:518` discarding orphans hides truncated-file issues.
- **Expected**: Define an explicit tail policy in the state machine (cut by last
  NoteOff / trailing silence), a zero-length policy, and orphan warnings.
- **Rationale**: The three aspects are interrelated; fixing one in isolation
  would conflict with the others; deferred to subsequent research.

### A7. Same-Tick Ordering and SysEx Discard — `src/engine.rs:386-423`

- **Context**: `flatten` collects tempo/meter and raw events;
  `tempo_changes/meters` are sorted only by tick without deduplication; `SysEx`
  reassembly assumes delimiters have been stripped and `Escape` falls into
  `_ => {}`; `events.sort_by(total_cmp)` stably preserves track order.
- **Location**: Ordering within the same tick is undefined, `0xF7` continuations
  are discarded, and simultaneous `NoteOff`/`NoteOn` may be inverted.
- **Expected**: In the state machine, sort and deduplicate by `(tick, kind)`
  with a secondary key and reassemble SysEx per spec.
- **Rationale**: Low-probability data issue; a fix requires an explicit priority
  table and is best handled in the rewrite; deferred to subsequent research.

### A8. Performance: Linear Scan of Tempo Table and `pending` Scan — `src/engine.rs:505-547`

- **Context**: `seconds_for_tick` linearly scans `tempo_map` on every call (once
  per event and once per measure); `pending` uses linear `position()`.
- **Location**: `O(n·m)` and `O(pending)`, observable with dense polyphony.
- **Expected**: After sorting and deduplication, use a cursor/binary search and
  a `HashMap` stack.
- **Rationale**: One-time cost at load time; typical files have very few tempo
  segments; P3 with no perceptible impact; deferred to subsequent research.

---

## B. Page View — Rendering and Animation

### B1. Zero-Duration Notes Are Invisible (For Subsequent Research) — `src/page_view.rs:424-429`

- **Context**: In `rebuild_cache`, `clip_start>=clip_end` causes a direct
  `continue`; NoteOn/NoteOff on the same tick (common for percussion and
  ornaments) is dropped.
- **Location**: `src/page_view.rs:428` a note that sounds has no pixels.
- **Expected**: Candidate (a) assign a minimum 1 px tick width, or (b) keep
  discarding and document the behavior. Choice deferred to subsequent research
  on whether percussion warrants a dedicated pixel.
- **Rationale**: Audible-but-invisible is information loss, but if zero-length
  notes are all dirty data then discarding is more correct; for subsequent
  research.

### B2. Missing Hysteresis on Barlines — `src/page_view.rs:502-508`

- **Context**: `find_measure` binary-searches only by `start`; a time exactly on
  a barline is assigned to the next measure.
- **Location**: Scrubbing back and forth near a barline causes page-number
  jitter.
- **Expected**: Keep current behavior for normal playback (assigning to the next
  measure on monotonic advance is correct). If revisited, add ± a few ms of
  hysteresis.
- **Rationale**: Musically "barline is the start of the new measure" is correct;
  P3; for subsequent research.

### B3. Dual Source of Truth for Shrink Value — `src/page_view.rs:330-333,448-468`

- **Context**: On page turn, `shrink` is manually set to `0.0`, and
  `play_spring` also calls `reset()+set_value_from(0)`; the seek branch calls
  `pause()` without `reset()`.
- **Location**: The same fact is written in two places; the internal value and
  the manually set `1.0` may diverge (harmless when there is no `cached_prev`).
- **Expected**: Use the spring object as the single source of truth; manual
  assignment only as the initial-frame value with a comment.
- **Rationale**: Currently harmless, but future readers of the spring state
  after `seek` may be misled; P3.

### B4. `SHRINK_INTERVAL_MS=0` Dead Branch — `src/page_view.rs:17,349,448-457`

- **Context**: When `SHRINK_INTERVAL_MS==0`, the `transition_wait` waiting
  branch is never reachable.
- **Location**: Dead code contradicts the "hold visible" comment.
- **Expected**: Keep the constant as a tuning knob and annotate the dead branch
  as enabled only when `SHRINK_INTERVAL_MS>0`.
- **Rationale**: Scaffolding for a tunable parameter; P3.

### B5. Double Spring for Cross-Page Sustained Notes — `src/page_view.rs:413-442`

- **Context**: A sustained note spanning a barline naturally enters two pages
  and is clipped separately, each with independent
  `scale`/`started`/`mass_mult`.
- **Location**: The same physical note is counted and grown twice; `mass_mult`
  is computed inconsistently from each clipped length.
- **Expected**: Keep dual-page clipping (avoiding gaps is correct), but compute
  mass from the original length or document that double-counting is intentional.
- **Rationale**: Few boundary notes; P3 hygiene item.

### B6. Horizontal `measure()` Returns `(0,0)` — `src/page_view.rs:163-168` (`midi_view.rs:43` same)

- **Context**: Horizontal natural size returns 0 and relies entirely on
  `hexpand(true)` in code.
- **Location**: Removing `hexpand` would collapse width to 0; layout contract is
  incomplete.
- **Expected**: Return a sane natural width corresponding to `CONTENT_HEIGHT`
  for the horizontal axis.
- **Rationale**: Currently covered by `hexpand`; P3.

### B7. `NOTE_HEIGHT_RATIO`/`NOTE_AREA_SCALE==1.0` Is a No-Op — `src/page_view.rs:28-30,178-180`

- **Context**: `eff_h==h` and `top==0`; adjacent pitches leave only a hairline
  gap from the difference between `eff_h/127` spacing and `eff_h/128` height.
- **Location**: Tuning knobs nominally exist but currently have no gap
  semantics; readers may expect them to produce a gap.
- **Expected**: Keep the constants but annotate that at `1.0` the gap comes only
  from the spacing difference, or set a default `<1`.
- **Rationale**: Pure tuning clarity; P3.

### B8. Per-Frame Scan and Growth-Spring Cost — `src/page_view.rs:360-500`

- **Context**: `tick` scans both caches each frame to find notes to trigger, and
  on page turn scans all of `eng.notes()`; already mitigated with `imp.growth`
  retention, a 16-channel LUT, and early-break.
- **Location**: Complexity is already acceptable; the remaining cost is multiple
  `queue_draw` callbacks within the same frame.
- **Expected**: Keep as is; add indexing/batching to rebuild only if needed
  later.
- **Rationale**: Files with several thousand notes are already smooth; remaining
  is P3.

### B9. `CachedNote::clone` Shared/Copy Mix — `src/page_view.rs:111-122,330`

- **Context**: `Clone` shares `scale:Rc` and copies `started:Cell`; the old page
  is cloned into `cached_prev`, after which stale springs only touch orphaned
  cells.
- **Location**: Subtle semantics, correct but easy to be "optimized" away.
- **Expected**: Keep a comment stating that sharing is intentional, or unify to
  `Rc<Cell>`.
- **Rationale**: Currently correct; P3.

### B10. `reset()` Omits `growth` Clear and Tick Strong-Reference Note — `src/page_view.rs:152-159,294-307`

- **Context**: `reset()` clears caches/page/shrink/last_elapsed but does not
  explicitly clear the `growth` vector; `add_tick_callback` relies on strong
  capture that detaches on GTK destruction.
- **Location**: `growth` self-heals via `drain` in `tick`; the strong-reference
  comment assumes a single-window model.
- **Expected**: Add `growth.borrow_mut().clear()` in `reset()` and solidify the
  single-window assumption in the comment.
- **Rationale**: P3 hygiene item.

---

## C. Application — Wiring and Semantics

### C1. Seek Loses Timbre (CC/Program Snapshot) — `src/engine.rs:193, application.rs:480-512`

- **Context**: `seek` repositions `next_idx` via `partition_point(t < pos)` and
  replays events exactly at `pos`, but does not replay prior CC/Program.
- **Location**: After a backward seek, notes use stale timbre; `all_notes_off`
  masks stuck notes.
- **Expected**: In the state machine, replay a snapshot of the last CC/Program
  before the seek position, or document the behavior as unsupported.
- **Rationale**: Classic naive-player debt; a fix requires a state snapshot and
  is best handled in the state machine; P3; deferred to subsequent research.

### C2. `GFile.path().unwrap_or_default()` Obscures Cause — `src/application.rs:206-210,386-390`

- **Context**: Non-local files are coerced to `""`; `load_file:67` already
  reports an `error-view` for empty paths, but the call site still uses
  `unwrap_or_default()`.
- **Location**: The error message loses the specific cause.
- **Expected**: Guard at the call site with `if let Some(path)=file.path()` and
  otherwise report the non-local cause directly.
- **Rationale**: Single-line guard; P3.

### C3. `MidiDensityView` `vexpand` Ownership Confusion (Found in Review, Partially Introduced Here) — `src/midi_view.rs:113` / `src/application.rs:150-156` / `ui/window.blp:142,147`

- **Context**: `MidiDensityView::new:113` sets `set_vexpand(true)`; after
  splitting `view_root` into parent
  `Box page/density_placeholder[vexpand true/false]` at `ui/window.blp:142,147`
  and changing to `placeholder.append(child)` at `src/application.rs:150`, the
  outer placeholder's `vexpand` already decides whether to consume remaining
  space.
- **Location**: `MidiDensityView` itself still has `vexpand true`, so whether it
  actually expands is truncated by the parent `Box` with `vexpand false`;
  redundant and misleading (`src/application.rs:150` already removed the
  `density_view.set_vexpand(false)` line).
- **Expected**: Single ownership of the decision: let the placeholder own
  `vexpand`; remove `set_vexpand(true)` in `MidiDensityView::new` or explicitly
  call `density_view.set_vexpand(false)` in `application.rs` with a comment
  "decided by placeholder".
- **Rationale**: P3 readability/layout-contract issue; to be tidied the next
  time `midi_view.rs` is touched; deferred to subsequent research.

---

## D. UI / Style / Docs

### D1. `BAR_WIDTH`/`GAP=2.0` Hardcoded — `src/midi_view.rs:11-13`

- **Context**: Logical pixels that scale with the scale factor; no longer a
  HiDPI issue.
- **Location**: No tuning comment.
- **Expected**: Keep the constants and add a "logical pixels" comment.
- **Rationale**: P3.

### D2. Asymmetric Margins and Spacing — `ui/window.blp:123-130,184`

- **Context**: `view_root` has 24 px margins on all sides + `spacing:12`; the
  full-bleed visualization is inset; `controls_box` has an extra
  `margin-bottom:9` offset.
- **Location**: Edge-to-edge loss and asymmetry.
- **Expected**: Converge margins per visual spec or annotate the inset as
  intentional.
- **Rationale**: P3 pure visual tuning.

### D3. Short-Window Overflow Risk — `ui/window.blp:132-134`

- **Context**: `view_root` vertical stack
  `page(200)+density(96)+controls(~200)+48 margins` just fits the default height
  of 640; in an extremely short window, `Clamp(valign:end)` squeezes the canvas
  first.
- **Location**: No scrolling/compression strategy; needs verification on real
  hardware.
- **Expected**: Verify on real hardware; deferred to subsequent research pending
  runtime confirmation.
- **Rationale**: P3 layout reasoning, not yet confirmed at runtime.

---

## E. By-Design (Not Bugs — Recorded to Prevent Mistaken Fixes)

- **Backward page turn cuts directly**: `page_view.rs:328` only `page==last+1`
  has the kashiwade animation; all other cases (backward by one, forward by N)
  are handled as a seek — intentional, cuts directly.
- **Growth rate tied to length**: `page_view.rs:34-40,439` mass is clamped
  `0.25-4x` by visible length, preserving monotonicity — intentional, retained.
- **Seek while paused stays blank until playback**: `page_view.rs` gated by
  `if playing` — intentional, stays blank with priority on convenience.
- **EOF stays at end**: `engine.rs:233-238` and `application.rs:634-639`
  intentionally do not `re-stop()`; the label and view remain at total duration
  / last page — intentional.

---

## F. Android Port — Upstream Reports and Deferred Follow-ups

The Android build (`android/`, CI `android.yml`) boots, opens MIDI via the
system picker, parses, plays, and sounds through external MIDI destinations (R2
verified on hardware). Items below are filed or to be filed upstream, plus
deferred polish.

### F1. GTK: Content-File Read Crashes on Unattached Threads

- **Context**: `gdk_android_content_file_read` uses the non-attaching
  `gdk_android_get_env()` and dereferences NULL off-thread (`fault addr 0x0`),
  while the per-read path right below it uses the attaching
  `gdk_android_get_thread_env()` guard. Repro: worker-thread blocking read and
  GIO pool-thread async read abort at the same `+72` offset; main-thread open +
  worker-side stream reads work.
- **Location**: Upstream `gdk/android/gdkandroidcontentfile.c:1653`
  (`gdk_android_content_file_read`); the safe guard exists at
  `gdkandroidinit.c:796` (`gdk_android_get_thread_env`) but is not used on the
  open path.
- **Expected**: File a GTK issue with the tombstones; the one-line fix is using
  the guard (or a NULL check) in `gdk_android_content_file_read`. Our workaround
  (`ParseSource::Stream`, open on main thread) stands regardless.
- **Rationale**: Genuine upstream bug; every GTK-on-Android app reading SAF
  content hits it.

### F2. Pixiewood: No Manifest/Activity Customization Hook

- **Context**: The launcher activity (`org.gtk.android.ToplevelActivity`) and
  the rest of the manifest are hardcoded in `generate/manifest.xsl`, and there
  is no way to add permissions, features, services or a custom activity
  subclass. We work around it with a post-generate patch script
  (`android/apply-android-patches.sh`), which must be re-run after every
  `generate` and asserts its own patterns.
- **Location**: Upstream `generate/manifest.xsl`, `pixiewood.xsd` (no
  permission/service/activity elements; cf. open upstream issue #24 asking for
  custom manifest support).
- **Expected**: File a feature request for an activity override (or manifest
  merge hook); link our patch script as the concrete use case (MIDI bootstrap
  subclass + `android.software.midi` feature). Until then, keep the script and
  the `pixiewood.lock` revision pin.
- **Rationale**: Every non-trivial app will need manifest extras; doing it
  upstream removes a whole class of silent-drift failures.

### F3. midir/ndk-context: Panic Instead of Err Without Init

- **Context**: `ndk-context::android_context()` aborts when uninitialized, so
  `midir`'s Android backend can never return its documented `InitError` in that
  state; we contain it with `catch_unwind` in `list_ports` / `open_port`
  (`src/engine.rs:378-406`).
- **Location**: Upstream `ndk-context 0.1` (`expect` at `lib.rs:72`) as surfaced
  through `midir 0.11` (`src/backend/android/mod.rs`).
- **Expected**: Propose upstream either a fallible accessor or documenting the
  panic contract; keep our guard regardless (it also covers future init
  regressions).
- **Rationale**: A library aborting across what looks like a `Result` API is a
  trap for every consumer, not just this app.

### F4. Deferred Android Polish (Not Filed Anywhere Yet)

- **BLE runtime permissions** (`BLUETOOTH_CONNECT`/`SCAN`) for wireless MIDI;
  USB needs none via the MIDI service.
- **Release build**: Gradle release type, signing key management, APK size
  (debug is ~400MB unstripped), `@Keep`/ProGuard rules for the JNI bridge.
- **Lifecycle**: pause/resume/rotation and background behavior are implemented
  via the JNI lifecycle channel (see G6) but still need real-device testing.

---

## G. Built-in FluidSynth

### G1. Re-evaluate the reverb engine when GUGS publishes 2.6 guidance

- **Context**: FluidSynth 2.6.0 changed the default `synth.reverb.engine` from
  FDN to Dattorro and changed `synth.reverb.damp` to 0.2. The GUGS published
  recipe was tuned on FDN. We pin `synth.reverb.engine=fdn` and `damp=0.3` on
  runtime >= 2.6 to keep the documented sound.
- **Location**: `src/synth.rs` (`configure_settings`).
- **Expected**: Follow
  [GeneralUser-GS#20](https://github.com/mrbumpy409/GeneralUser-GS/issues/20)
  when it is answered; only switch engines after an A/B against the GUGS demo
  MIDIs.
- **Rationale**: Changing the engine silently changes the product's sound and
  invalidates the fixed parameter recipe.

### G2. Seek does not restore CC/Program state

- **Context**: `MidiEngine::seek` sends all-notes-off and resumes at the new
  position; it does not replay the last CC/program snapshot. This pre-existing
  limitation (C1) also applies to the built-in synth, where a backward seek can
  leave the previous timbre in place.
- **Location**: `src/engine.rs` (`seek`), `src/synth.rs` (`Reset` only on new
  file/stop).
- **Expected**: Build a channel-state snapshot at load time and replay the state
  at the seek target.
- **Rationale**: Audible wrong-instrument playback after seeking; best handled
  with the state-machine parser work.

### G3. SysEx continuation (`Escape`) is lost

- **Context**: `flatten` handles `TrackEventKind::SysEx` but ignores
  `TrackEventKind::Escape`. FluidSynth needs complete GS SysEx messages (reset,
  master volume, effects), so split messages can be dropped.
- **Location**: `src/engine.rs` (`flatten`, A7 above).
- **Expected**: Accumulate Escape payloads until F7 and emit one `MidiEvent`.
- **Rationale**: Some GS files sound wrong without their SysEx setup; covered by
  the parser state-machine rewrite.

### G4. Android audio focus and background playback policy

- **Context**: `PreludeActivity` pauses the transport and destroys the audio
  driver on `onPause`, recreating it on `onResume`. There is no `AudioManager`
  focus request, notification, media session or background service.
- **Location**: `android/android-java/.../PreludeActivity.java`,
  `src/application.rs` lifecycle channel.
- **Expected**: Request audio focus while playing, pause on focus loss, and
  decide whether background playback needs a foreground service. Keep the
  default "pause when not visible" until then.
- **Rationale**: Mixing with other audio and phone calls; a service is a larger
  product decision.

### G5. Optional suspend-on-idle on desktop

- **Context**: FluidSynth keeps rendering silence while paused/stopped, which
  keeps PipeWire/PulseAudio and the audio device awake. Android already suspends
  on background.
- **Location**: `src/synth.rs` (`SuspendAudio`/`ResumeAudio`).
- **Expected**: After a generous idle timeout, delete the audio driver; recreate
  it on the next play. Do not add a user setting.
- **Rationale**: Battery/CPU on laptops; resume latency must stay acceptable.

### G6. Android lifecycle verification

- **Context**: The JNI bridge and driver suspend/resume are implemented but only
  build-verified; background/foreground, screen-off, rotation, headset plug and
  low-memory behavior need device testing.
- **Location**: `PreludeActivity`, `src/application.rs` tick loop.
- **Expected**: Run the Android checklist in the release notes on real hardware;
  add audio-focus handling if needed.
- **Rationale**: Unverified platform behavior can regress silently.

---

## H. Independent Review — 2026-12-12

Source-only review at `858fec6`. No runtime profiling or device testing was
done. Severity comes from the code paths, not from measured failure rates.
Entries that duplicate A–G are cross-referenced, not restated. The list is not
ordered by implementation cost.

### H1. Zero tempo makes the measure loop allocate without bound — `src/engine.rs:723-735`

- **Context**: `end_time` is clamped with `.max(current_time)` and the loop
  exits only when `current_time > total_length + 5.0`. With
  `us_per_quarter == 0`, time never advances. Each pass appends one measure, so
  the loop never exits and the vector grows until memory runs out.
- **Location**: `src/engine.rs:723` (clamp), `:726` (push), `:735` (exit). This
  is A1, but A1 describes a hang and does not mention memory growth.
- **Expected**: Reject `us_per_quarter == 0`; cap the measure count; check
  cancellation more often than every 4096 measures.
- **Rationale**: A small malformed file can spin a worker thread and exhaust
  memory. The loader thread keeps the UI alive, so the failure is quiet until
  the process is killed.

### H2. A failed synth leaves `has_output()` true and playback silent — `src/engine.rs:496-537,562-568` / `src/application.rs:853,885-895`

- **Context**: The `SynthEvent::Error` branch sets `synth_ready` to false but
  keeps `self.synth = Some(...)`. `has_output()` checks only `synth.is_some()`.
  `send_event` then drops every event because the worker is not ready. The tick
  loop also starts the synth once, guarded by `synth_attempted`.
- **Location**: `src/engine.rs:496-537` and `:562-568`; `src/application.rs:853`
  and `:885-895`.
- **Expected**: Clear the handle or add an explicit failed state; make
  `has_output()` false; retry with backoff; show a persistent status instead of
  a transient toast.
- **Rationale**: The transport advances while no audio leaves the app. There is
  no automatic retry. Without a second port to switch through, a restart is the
  only recovery.

### H3. A failed or removed port desyncs the UI from the real output — `src/application.rs:78-90,451-486,573-576,616-636`

- **Context**: `open_port` drops both the synth and the old port before it
  attempts the new connection. If the attempt fails, no output remains. In the
  other direction, `select_output` falls back to row 0 when the current port is
  gone, but the `updating` guard suppresses `selected_notify`, so the engine
  keeps the dead port.
- **Expected**: Open the new port first and swap only on success; roll back on
  failure; when falling back to row 0, call `open_synth` so the engine matches
  the row.
- **Rationale**: The dialog can show "GeneralUser GS" while events go to a
  removed device, or show a port that was never opened. Refresh and device
  unplug reproduce it.

### H4. External MIDI state survives file changes and seeks — `src/engine.rs:281-307,579-598`

- **Context**: `all_notes_off` sends only CC 123 and CC 120. `reset_output`
  resets the built-in synth only. Pitch bend, program, bank, volume, pan and
  effect state stay on external devices. `seek` also has no channel snapshot
  (C1, G2).
- **Expected**: Send CC 121, centre pitch bend, and reset program/bank (or a
  GM/GS reset) when the output target changes or a file starts. Replay the
  channel snapshot on seek.
- **Rationale**: A previous file can leave the next one transposed, quiet, or on
  the wrong instrument. The symptom is hard to attribute.

### H5. Desktop "Open with Prelude" does not pass the file — `data/top.vikasmi.Prelude.desktop.in:4,12` / `src/main.rs`

- **Context**: The desktop entry declares `MimeType=audio/midi;audio/x-midi;`
  but `Exec=prelude` has no `%f` or `%U`. The app has no `open` handler and
  `main` ignores its arguments.
- **Expected**: Use `Exec=prelude %f`, set `handles_open`, connect `open`, or
  parse the first argument as a file path.
- **Rationale**: Double-click and "Open with" launch an empty window. The MIME
  declaration promises behaviour the app does not implement.

### H6. Input has no size limit and non-UTF-8 paths fail — `src/engine.rs:141` / `src/application.rs:109-131,169-198`

- **Context**: Local files go through `std::fs::read`, with no size check.
  Android SAF content accumulates in a `Vec` with no cap. Paths are converted
  with `to_string_lossy()` before `fs::read`, so a non-UTF-8 name becomes a
  replacement-character path.
- **Expected**: Keep `PathBuf` end to end; cap file size and event count before
  parsing; reject early with a clear error.
- **Rationale**: Large or hostile files can exhaust memory. Valid Linux files
  with non-UTF-8 names fail as "not found".

### H7. Idle resource use and 20 ms event quantisation — `src/application.rs:25,856-997,885` / `src/page_view.rs:296-305`

- **Context**: The 50 Hz timeout never stops, the page view ticks every frame
  while visible, and the synth loads the SoundFont on the first tick and then
  renders silence through the audio driver (G5). Events are delivered only on
  the 20 ms tick.
- **Expected**: Stop or slow the loop when stopped/idle; use an event-driven
  transport; open the synth lazily or suspend it on idle. If accurate timing
  matters, use a shorter interval or a lookahead scheduler.
- **Rationale**: An open, idle window keeps waking the CPU and the audio device.
  The tick also sets a hard 20 ms ceiling on event timing.

### H8. Dragging the density strip floods the MIDI port — `src/application.rs:462-471` / `src/engine.rs:281-300`

- **Context**: Every drag update calls `seek`, and every `seek` calls
  `all_notes_off`. On an external port that is 16 channels × 2 CC messages × 3
  bytes = 96 bytes per motion event. At 60 Hz this is about 5.8 kB/s, above the
  31250 baud DIN MIDI limit (about 3.1 kB/s at 10 bits per byte).
- **Expected**: Move only the preview during the gesture, send one `seek` and
  one `all_notes_off` on release, and throttle intermediate updates. The seek
  scale already uses this rule.
- **Rationale**: The port lags, note-offs churn, and the device backlog grows
  even though the user only moved the pointer.

### H9. Reaching EOF does not silence the outputs — `src/engine.rs:308-341`

- **Context**: `tick` sets the state to `Stopped` at the end of the event list
  and never calls `all_notes_off`. A file that ends with a NoteOn (a truncated
  file is the common case) leaves the note ringing.
- **Expected**: Send `all_notes_off` on the transition to EOF, as `pause` and
  `stop` already do.
- **Rationale**: An unattended app can sustain a note indefinitely.

### H10. Paging and overview geometry are hard-coded — `src/page_view.rs:25` / `src/midi_view.rs:11-13,64-77,207-209`

- **Context**: `MEASURES_PER_PAGE` is 1, so the view flips once per measure
  (about 2 s at 120 BPM 4/4, under 1 s for fast pieces). The density strip is
  300 bins × 4 px = 1200 px of virtual content; a 480 px window (about 432 px of
  content) shows roughly 36% of it. The drag mapping uses the 1200 px total, not
  the widget width.
- **Expected**: Choose measures per page from available width; fit the density
  strip to the widget or add zoom; make the scrub distance match what the user
  sees.
- **Rationale**: The score view is always mid-flip on fast music, and the strip
  cannot show the whole file or reach a position in one screen-width drag.

### H11. The installed GSettings schema is dead — `data/top.vikasmi.Prelude.gschema.xml.in` / `ui/window.blp:5-6`

- **Context**: The schema declares `window-width` 800, `window-height` 600 and
  `window-maximized`, but no code uses `gio::Settings`. The window uses 480 ×
  640 from the Blueprint file. Output port, volume and position are also not
  persisted.
- **Expected**: Either wire the schema to real state or remove it, and make the
  Blueprint default and the schema default agree.
- **Rationale**: Two conflicting defaults and an unused schema mislead readers.
  Users lose the window size and output choice on every launch.

### H12. There are no tests, fixtures, fuzzing, or runtime smoke — `package.nix:80-84`

- **Context**: The repository has zero `#[test]` functions. `cargo test` in the
  Nix check phase passes without running a case. CI compiles and packages, but
  never launches the app. The planned parser state-machine rewrite has no
  oracle.
- **Expected**: Add small SMF fixtures (format 0/1/2, zero tempo, same-tick
  events, legato, Escape continuation, empty file) and assert on the event
  stream, measure map and note intervals. Add a fuzz target and a launch smoke
  test. This needs an explicit decision against the current "no tests" rule.
- **Rationale**: Every correctness claim in A–C is currently checked by ear
  only. Regressions are invisible until a user reports them.

### H13. Accessibility and motion preferences are unimplemented — `src/page_view.rs:218` / `src/midi_view.rs:107`

- **Context**: Both custom widgets implement the `GtkAccessible` interface but
  expose no role, name or value. The score and the strip are invisible to a
  screen reader. The strip has no keyboard focus or accessible action. Springs
  ignore `gtk-enable-animations`. Note colours are derived from the accent with
  unchecked contrast. Icon-only buttons rely on tooltips.
- **Expected**: Set an accessible role, name and value; announce the position;
  respect the reduced-motion setting; provide a keyboard scrub path; verify
  contrast in light, dark and high-contrast themes; give buttons accessible
  names.
- **Rationale**: Screen-reader, keyboard-only, low-vision and motion-sensitive
  users cannot use the core view.

### H14. Distribution is incomplete despite three package formats — `flatpak/top.vikasmi.Prelude.yml:70,74` / `.github/workflows/build.yml:29-34` / `flake.nix:12`

- **Context**: The Flatpak manifest references `cargo-sources.json` and
  `cargo/config`, and neither is committed. macOS is unsigned and not notarised;
  the Windows installer has no signing step. The CI matrix covers only
  `windows-x64`, `linux-x64` and `macos-arm64`; Nix declares only
  `x86_64-linux`. Android releases use a throwaway debug key (F4). AppStream
  metadata has no screenshots.
- **Expected**: Commit the generated Cargo sources or ship the `meson dist`
  archive; add signing/notarisation; decide on arm64 and Intel macOS coverage;
  use a real Android release key; add screenshots.
- **Rationale**: Users on the advertised platforms cannot install, update or
  trust the artifacts. The Flatpak path does not build from the repository as
  committed.

### H15. Documentation and i18n scaffolding have drifted — `TODOS.md` / `po/LINGUAS` / `src/*.rs`

- **Context**: Line references throughout this file are anchored at `fa0bcce`.
  `po/LINGUAS` and `po/POTFILES.in` are empty and no gettext dependency exists,
  so the i18n "skeleton" extracts no strings. The Rust sources carry no SPDX
  headers.
- **Expected**: Re-anchor references when the parser work lands; wire gettext or
  remove the claim; add SPDX identifiers.
- **Rationale**: Readers cannot tell which entries are still live. The i18n
  claim suggests a capability that is not present.

### H16. Product scope gaps (confirm, do not assume defects)

- **Context**: The app has no volume/mute, loop, tempo, transpose, track list,
  playlist, recent files or session restore. The info sheet shows only the file
  name and length. Seek while paused leaves the canvas blank by design.
- **Expected**: Record which of these are deliberate scope decisions and which
  are planned. The blank paused-seek canvas in particular reads as a bug to a
  new user.
- **Rationale**: Without a decision record, absence is indistinguishable from an
  oversight, and the "minimal player" scope keeps getting re-litigated.

**Suggested first pass**: H1–H3 (failure containment), then H6 and H9
(input/output correctness), then H5 and H8 (desktop entry and MIDI bandwidth),
then H12 (test oracle, before the parser rewrite), then H7, H10, H11 (resource
and layout), then H13–H15 (accessibility, distribution, docs).
