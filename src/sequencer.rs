//! Deadline-accurate MIDI event dispatcher.
//!
//! The sequencer owns the parsed event stream and the transport state machine
//! (play/pause/stop/seek) and runs on its own thread. It sleeps until the next
//! event's deadline and dispatches exactly at that instant, isolated from UI
//! thread load and free of any polling granularity. The GTK main thread sends
//! commands and reads transport state back through lock-free atomics, so no
//! GTK object and no MIDI connection ever crosses a thread boundary.
//!
//! This is the fix for the "irregular swing" reported on Android: dispatch used
//! to happen on the 20 ms GTK tick on the UI thread, where UI work both delayed
//! it and quantised it to 20 ms steps. The audio side is deliberately untouched
//! (see the plan): FluidSynth hands events to its render thread over a lockfree
//! ring buffer, so making dispatch precise here is the whole fix.

use std::sync::atomic::{AtomicI64, AtomicU8, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use midir::{MidiOutput, MidiOutputConnection};

use crate::engine::{MidiEvent, State, encode_event};
use crate::synth::{SynthCommand, SynthHandle};

const MIDI_CLIENT_NAME: &str = "prelude";

/// Fallback wait when there is no event deadline (stopped/paused or between
/// the last event and EOF). Commands interrupt it, so this only has to be long
/// enough to never spin; it is a safety net, not a poll interval.
const IDLE_WAIT: Duration = Duration::from_secs(3600);

/// `State` discriminants used on the wire between the sequencer and the UI.
const STATE_STOPPED: u8 = 0;
const STATE_PLAYING: u8 = 1;
const STATE_PAUSED: u8 = 2;

fn state_to_u8(state: State) -> u8 {
    match state {
        State::Stopped => STATE_STOPPED,
        State::Playing => STATE_PLAYING,
        State::Paused => STATE_PAUSED,
    }
}

fn u8_to_state(value: u8) -> State {
    match value {
        STATE_PLAYING => State::Playing,
        STATE_PAUSED => State::Paused,
        _ => State::Stopped,
    }
}

/// Monotonic reference point shared by the sequencer and the UI thread so an
/// `Instant` anchor can travel as a signed nanosecond count that fits in an
/// atomic. Initialised exactly once; `Instant` is `Copy + Sync`, and both sides
/// measure against the same point, so the arithmetic is consistent.
fn epoch() -> &'static Instant {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    EPOCH.get_or_init(Instant::now)
}

/// Lock-free transport state published by the sequencer and read by the UI
/// thread's tick loop.
///
/// Ordering contract: the sequencer stores `anchor_nanos` / `parked_elapsed`
/// *before* storing `state`, so a reader that observes a new `state` also
/// observes the matching position value (Release/Acquire pairs).
pub(crate) struct TransportState {
    /// [`State`] discriminant (see [`state_to_u8`]).
    state: AtomicU8,
    /// While Playing: the playback anchor as nanoseconds relative to
    /// [`epoch`], so the reader can derive a fresh elapsed time without
    /// polling the sequencer. Signed: an anchor legitimately precedes the
    /// epoch whenever the song position exceeds the app's uptime (the anchor
    /// is `now - position`). Ignored in every other state.
    anchor_nanos: AtomicI64,
    /// While Stopped/Paused: the frozen position as `f64` bits. Ignored while
    /// Playing.
    parked_elapsed: AtomicU64,
}

impl TransportState {
    fn new() -> Self {
        Self {
            state: AtomicU8::new(STATE_STOPPED),
            anchor_nanos: AtomicI64::new(0),
            parked_elapsed: AtomicU64::new(0.0_f64.to_bits()),
        }
    }

    /// Publish the Playing anchor. Call before flipping `state` to Playing.
    fn publish_playing(&self, start: Instant) {
        // Keep the sign: clamping a pre-epoch anchor to zero would make the
        // reader report the app uptime as the playback position (the slider
        // snapped back whenever the song position exceeded the app's uptime).
        let epoch = *epoch();
        let nanos = if start >= epoch {
            start.saturating_duration_since(epoch).as_nanos() as i64
        } else {
            -(epoch.saturating_duration_since(start).as_nanos() as i64)
        };
        self.anchor_nanos.store(nanos, Ordering::Release);
    }

    /// Publish a frozen position. Call before flipping `state` away from
    /// Playing.
    fn publish_parked(&self, elapsed: f64) {
        self.parked_elapsed
            .store(elapsed.to_bits(), Ordering::Release);
    }

    fn publish_state(&self, state: State) {
        self.state.store(state_to_u8(state), Ordering::Release);
    }

    /// Current transport state (reader side).
    pub(crate) fn read_state(&self) -> State {
        u8_to_state(self.state.load(Ordering::Acquire))
    }

    /// Current position in seconds. While Playing it is derived from the
    /// published anchor (fresh at call time, no sequencer poll needed);
    /// otherwise it is the frozen value. `total` clamps both cases so the
    /// position never runs past the song length.
    pub(crate) fn read_elapsed(&self, total: f64) -> f64 {
        if self.read_state() == State::Playing {
            let now = Instant::now()
                .saturating_duration_since(*epoch())
                .as_nanos() as i64;
            let elapsed = now.saturating_sub(self.anchor_nanos.load(Ordering::Acquire));
            Duration::from_nanos(elapsed.max(0) as u64)
                .as_secs_f64()
                .clamp(0.0, total)
        } else {
            let value = f64::from_bits(self.parked_elapsed.load(Ordering::Acquire));
            if value.is_finite() {
                value.clamp(0.0, total)
            } else {
                0.0
            }
        }
    }
}

/// Commands the UI thread sends to the sequencer. Every transport mutation and
/// output swap travels this single channel, so the sequencer applies them in
/// order and remains the sole producer of synth-worker commands (events plus
/// AllNotesOff/Reset/audio-suspend), which keeps their relative order sound.
pub(crate) enum SequencerCommand {
    /// Swap in a freshly parsed song: reset the transport to Stopped and reset
    /// the current output.
    Load {
        events: Arc<Vec<(f64, MidiEvent)>>,
        total_length: f64,
    },
    Play,
    Pause,
    Stop,
    Seek(f64),
    /// Suspend/resume the built-in synth's audio driver (the Android
    /// background/foreground bridge). Forwarded verbatim to the synth worker.
    SetAudioActive(bool),
    /// Replace the active output. The sequencer silences on the old output
    /// (and pauses it when moving to the built-in synth, see `set_output`),
    /// drops it, then installs the new one. A `Port` is opened on the
    /// sequencer's own thread: `MidiOutputConnection` is `!Sync`, and keeping
    /// it on a single thread avoids cross-thread questions across the
    /// platform backends. `reply` (when present) receives Ok/Err so the UI
    /// can toast a failure; the built-in synth needs no reply (it cannot fail
    /// here).
    SetOutput(OutputSpec, Option<Sender<Result<(), String>>>),
    /// Stop playback, tear the output down and exit the thread.
    Shutdown,
}

/// Which output to install. A `Synth` carries the already-spawned worker handle
/// (its `Sender` is `Send`, so it may cross from the UI thread); a `Port`
/// carries the name to open locally.
pub(crate) enum OutputSpec {
    Synth(SynthHandle),
    Port(String),
}

/// Handle for the UI thread: send commands, never touch the sequencer's
/// internals.
pub(crate) struct SequencerHandle {
    tx: Sender<SequencerCommand>,
}

impl SequencerHandle {
    /// Send a command, ignoring a dead channel (the sequencer only dies on
    /// shutdown, after which the UI is going away too).
    pub(crate) fn send(&self, command: SequencerCommand) {
        let _ = self.tx.send(command);
    }
}

/// Spawn the sequencer thread. Returns the command handle plus the shared
/// transport state the UI reads. Initialises [`epoch`] eagerly so the anchor
/// arithmetic has a fixed reference from the first playback.
pub(crate) fn spawn() -> (SequencerHandle, Arc<TransportState>) {
    let _ = epoch();
    let (tx, rx) = mpsc::channel();
    let transport = Arc::new(TransportState::new());
    let transport_for_thread = Arc::clone(&transport);
    let debug = std::env::var_os("PRELUDE_MIDI_DEBUG").is_some();

    let started = std::thread::Builder::new()
        .name("prelude-sequencer".to_string())
        .spawn(move || {
            let mut sequencer = Sequencer {
                rx,
                events: Arc::new(Vec::new()),
                total_length: 0.0,
                next_idx: 0,
                start: None,
                parked: 0.0,
                state: State::Stopped,
                output: Output::None,
                transport: transport_for_thread,
                debug,
            };
            sequencer.run();
        });

    if let Err(error) = started {
        // The sequencer is essential for playback. Log loudly; `rx` was moved
        // into the (never-started) closure and is dropped, so every later send
        // fails and playback silently does nothing — the same degradation as a
        // crashed synth worker, which the UI already tolerates.
        eprintln!("prelude: failed to start the sequencer thread: {error}");
    }

    (SequencerHandle { tx }, transport)
}

/// The output currently driving dispatch. Held only on the sequencer thread.
/// The display name lives on the UI side (`OutputKind`); dispatch only needs
/// the connection itself.
enum Output {
    None,
    Synth(SynthHandle),
    Port(MidiOutputConnection),
}

struct Sequencer {
    rx: Receiver<SequencerCommand>,
    events: Arc<Vec<(f64, MidiEvent)>>,
    total_length: f64,
    next_idx: usize,
    /// Playback anchor: the event at song time `t` is due at `start + t`.
    /// Only `Some` while Playing.
    start: Option<Instant>,
    /// Position while not Playing (Paused/Stopped).
    parked: f64,
    state: State,
    output: Output,
    transport: Arc<TransportState>,
    debug: bool,
}

impl Sequencer {
    fn run(&mut self) {
        loop {
            // Park at EOF once every event has been dispatched. This mirrors
            // the old `tick()`: stay at Stopped/elapsed=total ("stay at the
            // end"); replay-from-end rewinds in `play()`.
            if self.state == State::Playing && self.next_idx >= self.events.len() {
                self.park_at_eof();
            }

            let wait = self.deadline_delay();
            match self.rx.recv_timeout(wait) {
                Ok(SequencerCommand::Shutdown) => {
                    // Silence and reset before the output is dropped below.
                    self.stop();
                    break;
                }
                Ok(command) => self.handle(command),
                Err(RecvTimeoutError::Timeout) => {
                    if self.state == State::Playing {
                        self.dispatch_due();
                    }
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }

        // Tear the output down so a synth worker shuts down cleanly and a MIDI
        // port closes.
        self.tear_down_output();
    }

    /// How long to wait for the next command before the next event is due.
    fn deadline_delay(&self) -> Duration {
        // `start` is always Some while Playing; the guard only rules out a
        // wait of 0 (which would spin) if that invariant is ever broken.
        if self.state != State::Playing || self.start.is_none() {
            return IDLE_WAIT;
        }
        match self.events.get(self.next_idx) {
            Some(&(t, _)) => self
                .due_instant(t)
                .saturating_duration_since(Instant::now()),
            // No events left: EOF is handled at the top of the loop.
            None => IDLE_WAIT,
        }
    }

    /// Wall-clock instant at which the event at song time `t` must fire.
    fn due_instant(&self, t: f64) -> Instant {
        let offset = Duration::from_secs_f64(t.max(0.0));
        match self.start {
            Some(start) => start.checked_add(offset).unwrap_or_else(Instant::now),
            None => Instant::now(),
        }
    }

    /// Dispatch every event whose deadline has passed. Called from the run loop
    /// when the wait expires; a command that arrives first preempts it.
    fn dispatch_due(&mut self) {
        let Some(start) = self.start else {
            return;
        };
        let elapsed = Instant::now()
            .saturating_duration_since(start)
            .as_secs_f64();

        while self.next_idx < self.events.len() {
            let due_time = self.events[self.next_idx].0;
            if due_time > elapsed {
                break;
            }
            if self.debug {
                let late_ms = Instant::now()
                    .saturating_duration_since(self.due_instant(due_time))
                    .as_secs_f64()
                    * 1000.0;
                eprintln!("prelude-seq: t={due_time:.4}s dispatch_late={late_ms:.3}ms");
            }
            // Clone before the send: `send_event` needs `&mut self` (the port
            // connection) and indexing borrows `self.events`. The old UI-thread
            // tick cloned into a `due` Vec the same way.
            let event = self.events[self.next_idx].1.clone();
            self.send_event(&event);
            self.next_idx += 1;
        }
    }

    fn handle(&mut self, command: SequencerCommand) {
        match command {
            SequencerCommand::Load {
                events,
                total_length,
            } => self.load(events, total_length),
            SequencerCommand::Play => self.play(),
            SequencerCommand::Pause => self.pause(),
            SequencerCommand::Stop => self.stop(),
            SequencerCommand::Seek(position) => self.seek(position),
            SequencerCommand::SetAudioActive(active) => self.set_audio_active(active),
            SequencerCommand::SetOutput(spec, reply) => {
                if let Some(reply) = reply {
                    let _ = reply.send(self.set_output(spec));
                } else {
                    let _ = self.set_output(spec);
                }
            }
            // The run loop breaks on Shutdown before reaching here; kept for
            // exhaustiveness.
            SequencerCommand::Shutdown => {}
        }
    }

    // ── Transport ────────────────────────────────────────────────

    fn load(&mut self, events: Arc<Vec<(f64, MidiEvent)>>, total_length: f64) {
        self.events = events;
        self.total_length = total_length;
        self.next_idx = 0;
        self.start = None;
        self.parked = 0.0;
        self.state = State::Stopped;
        self.transport.publish_parked(0.0);
        self.transport.publish_state(State::Stopped);
        self.reset_output();
    }

    /// Anchor song position `pos` against the monotonic clock: the anchor is
    /// `now - pos`, so the event at song time `t` is due at `anchor + t`.
    /// `Instant - Duration` panics when `pos` exceeds the clock reading
    /// (reachable on a freshly booted device: uptime of minutes plus a long
    /// song seeked past it); that position simply does not exist in the clock
    /// domain yet, so fall back to starting from 0.
    fn anchor_at(&mut self, pos: f64) -> Instant {
        match Instant::now().checked_sub(Duration::from_secs_f64(pos)) {
            Some(start) => start,
            None => {
                self.parked = 0.0;
                self.next_idx = 0;
                Instant::now()
            }
        }
    }

    fn play(&mut self) {
        if self.events.is_empty() || self.state == State::Playing {
            return;
        }

        // Rewind when starting from the end of the file: without this, pressing
        // play at EOF would anchor start = now - total and hit EOF again
        // immediately, appearing completely unresponsive.
        if self.total_length > 0.0 && self.parked >= self.total_length {
            self.parked = 0.0;
            self.next_idx = 0;
        }

        // Anchor playback on the current position — independent of how long we
        // were paused or whether we sought while paused.
        let start = self.anchor_at(self.parked);
        self.transport.publish_playing(start);
        self.start = Some(start);
        self.state = State::Playing;
        self.transport.publish_state(State::Playing);
    }

    fn pause(&mut self) {
        if self.state != State::Playing {
            return;
        }
        self.all_notes_off();
        // Snap to frame precision instead of freezing at the last dispatch
        // value, and advance next_idx past the skipped span so resume doesn't
        // burst-play the unheard events.
        let position = self
            .start
            .map(|start| {
                Instant::now()
                    .saturating_duration_since(start)
                    .as_secs_f64()
                    .min(self.total_length)
            })
            .unwrap_or(self.parked);
        self.next_idx = self.events.partition_point(|(t, _)| *t <= position);
        self.parked = position;
        self.start = None;
        self.state = State::Paused;
        self.transport.publish_parked(position);
        self.transport.publish_state(State::Paused);
    }

    fn stop(&mut self) {
        self.start = None;
        self.parked = 0.0;
        self.next_idx = 0;
        self.state = State::Stopped;
        self.all_notes_off();
        self.reset_output();
        self.transport.publish_parked(0.0);
        self.transport.publish_state(State::Stopped);
    }

    fn seek(&mut self, position: f64) {
        // clamp() lets NaN through and Duration::from_secs_f64 panics on it.
        if !position.is_finite() {
            return;
        }
        let position = position.clamp(0.0, self.total_length);
        self.all_notes_off();
        self.parked = position;
        self.next_idx = self.events.partition_point(|(t, _)| *t < position);

        match self.state {
            State::Playing => {
                let start = self.anchor_at(position);
                self.transport.publish_playing(start);
                self.start = Some(start);
            }
            // Paused/Stopped: nothing to anchor — play() re-anchors from the
            // frozen position. Publish it so the UI shows the new spot.
            State::Paused | State::Stopped => {
                self.start = None;
                self.transport.publish_parked(position);
            }
        }
    }

    fn park_at_eof(&mut self) {
        self.parked = self.total_length;
        self.start = None;
        self.state = State::Stopped;
        self.transport.publish_parked(self.total_length);
        self.transport.publish_state(State::Stopped);
    }

    // ── Output ───────────────────────────────────────────────────

    fn set_output(&mut self, spec: OutputSpec) -> Result<(), String> {
        // Pause + silence on the outgoing output only when moving to the
        // built-in synth: its SoundFont loads asynchronously, so playback must
        // be deferred (the UI sets pending_play) until the worker is ready,
        // or events would burst into the uninitialized synth. A MIDI port is
        // installed synchronously, so playback simply continues on it (this
        // matches the previous behaviour); otherwise just silence.
        let pause_for_synth = self.state == State::Playing && matches!(spec, OutputSpec::Synth(_));
        if pause_for_synth {
            self.pause();
        } else {
            self.all_notes_off();
        }
        self.tear_down_output();

        match spec {
            OutputSpec::Synth(handle) => {
                self.output = Output::Synth(handle);
                Ok(())
            }
            OutputSpec::Port(name) => match Self::open_port(&name) {
                Ok(connection) => {
                    self.output = Output::Port(connection);
                    Ok(())
                }
                Err(error) => {
                    // The outgoing output is already torn down. Stop a running
                    // transport so the UI does not claim Playing with no
                    // output; an idle transport stays idle.
                    if self.state == State::Playing {
                        self.pause();
                    }
                    Err(error)
                }
            },
        }
    }

    /// Open a midir connection to the named output port. Runs on the
    /// sequencer's thread. The `catch_unwind` mirrors the old
    /// `MidiEngine::open_port` panic guard (midir aborts instead of returning
    /// Err when no Android context was handed to it).
    fn open_port(name: &str) -> Result<MidiOutputConnection, String> {
        let midi = match std::panic::catch_unwind(|| MidiOutput::new(MIDI_CLIENT_NAME)) {
            Ok(Ok(midi)) => midi,
            Ok(Err(error)) => {
                return Err(format!("Failed to create MIDI output: {error}"));
            }
            Err(_) => {
                return Err("MIDI output is unavailable on this device".to_string());
            }
        };

        let ports = midi.ports();
        let port = ports
            .iter()
            .find_map(|p| {
                midi.port_name(p)
                    .ok()
                    .and_then(|n| (n == name).then_some(p))
            })
            .ok_or_else(|| format!("Port not found: {name}"))?;

        midi.connect(port, "prelude-output")
            .map_err(|error| format!("Failed to connect to port: {error}"))
    }

    /// Tear the current output down: an outgoing synth worker is told to shut
    /// down explicitly (its handle drop would also close the command channel),
    /// then the output is cleared. A MIDI port just closes on drop.
    fn tear_down_output(&mut self) {
        if let Output::Synth(handle) = &self.output {
            handle.send(SynthCommand::Shutdown);
        }
        self.output = Output::None;
    }

    fn set_audio_active(&mut self, active: bool) {
        if let Output::Synth(handle) = &self.output {
            handle.send(if active {
                SynthCommand::ResumeAudio
            } else {
                SynthCommand::SuspendAudio
            });
        }
    }

    fn send_event(&mut self, event: &MidiEvent) {
        match &mut self.output {
            Output::Synth(handle) => {
                handle.send(SynthCommand::Event(event.clone()));
            }
            Output::Port(connection) => {
                if let Err(error) = connection.send(&encode_event(event)) {
                    eprintln!("prelude: MIDI send error: {error}");
                }
            }
            Output::None => {}
        }
    }

    fn all_notes_off(&mut self) {
        match &mut self.output {
            Output::Synth(handle) => {
                handle.send(SynthCommand::AllNotesOff);
            }
            Output::Port(connection) => {
                for channel in 0..16u8 {
                    for control in [123u8, 120u8] {
                        let event = MidiEvent::ControlChange {
                            channel,
                            control,
                            value: 0,
                        };
                        if let Err(error) = connection.send(&encode_event(&event)) {
                            eprintln!("prelude: MIDI send error: {error}");
                        }
                    }
                }
            }
            Output::None => {}
        }
    }

    fn reset_output(&mut self) {
        if let Output::Synth(handle) = &self.output {
            handle.send(SynthCommand::Reset);
        }
    }
}
