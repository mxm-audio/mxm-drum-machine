# AGENTS.md — plugins/mxm-drum-machine

Parent: [`../AGENTS.md`](../AGENTS.md)

# Purpose

The nice-plug CLAP shell and editor for `mxm-drum-machine`: sixteen MIDI-addressed slots selecting
from an append-only pool of machine-specific drum circuits. All 94 admitted models render in the
permanent framework and are owner listening-approved as of 2026-09-20. New circuits may append only
as complete, evidence-backed and individually auditable rows.

The measurements, history and reasoning behind every rule below are in [NOTES.md](NOTES.md); read
the linked section before changing what a rule governs.

# Ownership

Owns `Cargo.toml`, `README.md`, `control-map.json`, `src/`, `presets/`, `tests/` and `host-tests/`;
the licence is the repository's `LICENSE`. It owns
CLAP/parameter identity, parameter smoothing, host event translation, telemetry and editor.
DSP and model behavior belong to [`../../crates/mxm-drum-machine-dsp/AGENTS.md`](../../crates/mxm-drum-machine-dsp/AGENTS.md).
**What it shares with mxm-model-drums is mxm-kit's `mxm-drum-shell`** (2026-10-26): the slot names'
rules and the host's note names, Resample's capture thread, bank and state machine, the pack's
writer, the signals, and the editor's Resample, Export, name box and Kit card cell. Here are what only this machine
knows: its slots as the names read them (`slot_names.rs`, `DrumSlots`), its capture
(`capture.rs`, `Capturer`) and its one-shots (`pack.rs`, `OneShots`); the rules below hold for both.

# Local Contracts

## Identity, outputs and MIDI ([NOTES.md](NOTES.md#identity-and-current-implementation-status))

- Product name: `mxm-drum-machine`; permanent CLAP id `dk.mxm.mxm-drum-machine`.
- No audio input. Configuration 0 is stereo main `L+R` plus sixteen mono outputs `Slot 01`…`Slot 16`;
  configuration 1 is stereo compatibility. Main is port 0 in both; auxiliary IDs stay 1…16 in
  declaration order. A name is not identity, and port names carry no model name.
- **Hosts do not report which outputs are patched**: switching-jack normalling (a patched output
  leaving `L+R`) is impossible and must not be attempted.
- **The plugin reports which outputs its slots are routed to** (`src/outputs.rs`, mxm-kit's
  `mxm_drum_shell::outputs`; the MXM CLAP extension `dk.mxm.outputs-in-use/1` and VST3 interface
  `IOutputsInUse`, one source for both, 2026-11-20): each output a playing slot's Output sends
  to, named after its slots, whatever configuration is active, so a host can give it a track (the
  owner, 2026-11-19); and, asked, which Outputs to set to `L+R` to take one back to main, which a
  host sets when that track is deleted (2026-11-20). The other way round still holds: the host
  never tells it which outputs it listens to.
- Each slot's MIDI channel defaults to `Kit` (notes 36–51 on every unclaimed channel); channel
  1…16 makes the slot chromatic and claims the channel. A pitched model plays at concert pitch via
  `ModelId::chromatic_reference_key`, a noise voice around note 60. Kit slots ignore notes on a
  claimed channel; slots may share a chromatic channel and layer.
- A hit's owner has two lifetimes: NoteOff and CC123 end its per-note expression but leave the
  tail; NoteChoke matched against the owner terminates the tail. CC120 is global panic and CC123
  releases expression globally, regardless of claims.
- The selector offers every available model. ID 0 stays a legacy silence value for old state but is
  not offered; IDs 95…255 are safe unavailable values. Init is the brief's sixteen-slot mixed
  assignment, distinct from the nine audition presets but **in their key layout** (the README's
  table; the owner, 2026-10-27), so a beat written for one plays the same drums on the other:
  `INIT_MODELS` in `params.rs`, held by `init_fills_only_completed_rows_of_the_final_kit`.

## Slot names ([NOTES.md § Slot names](NOTES.md#slot-names-2026-10-14))

- **Each slot is called something**: the name typed over it, or else the one made up from its
  model's kind (`bd1`, `sn1`, `ch1`, the DSP's `made_up_names`). An empty typed name follows the
  model again (`slot_names`).
- **Typed names are the song's**: the persistent field `slot-names`, never in a kit, its capture,
  fingerprint or dirty comparison. **A kit load and Init empty them** (`Instrument::patch_replaced`);
  changing one slot's model keeps its name.
- **Every write of the names goes through the dirty-only GUI transaction**: it raises
  `names_written`, and the editor's frame sends the transaction (`slot_names::announce`), which marks
  the host's state dirty and makes the wrapper read the note names again. Never a full
  `set_state`, which would take the plugin's lock.
- **`filter_state` makes the field canonical before any restore**: cut or padded to `SLOT_COUNT`,
  each name trimmed, without control characters and at most `NAME_CHARS` characters; a state
  without the field empties the names; malformed data empties them, never refusing the state.
- **The host is told** through the nice-plug fork's note-name capability (`slot_names::HostNames`):
  each Kit slot whose model plays, on its key (`FIRST_KEY` + slot) and note port 0, on channel -1
  while no slot claims a channel and otherwise on each unclaimed one. A chromatic slot names nothing.
- **The name box** stands at the top left of its slot's cell on the Kit card, about eight letters wide
  (`mxm_drum_shell::editor::name_width`, measured from the font) and cut beyond; a slot with nothing to call it shows
  its number. It is a cursor stop (`SLOT_NAME_KEYS`): double-click or OPEN types, Enter keeps,
  Escape (BACK) cancels, and the hover says the whole name, the slot and its note or channel.
- **A click on a slot's waveform, or OPEN with the cursor on it, selects the slot and strikes
  it**, to hear it while editing (the owner, 2026-10-26; Enter rather than a key of its own, [NOTES.md
  § Hearing a slot](NOTES.md#hearing-a-slot-from-the-editor-2026-10-26)): at `AUDITION_VELOCITY`,
  through `Signals::request_audition`, which `process` strikes at its next buffer's first sample
  as a hit on that slot (a buffer of no frames leaves it for the next; `reset` drops it); the editor's GUI task wakes a host that let the plugin sleep (nice-plug's
  process wake). The waveforms are cursor stops (`SLOT_WAVE_KEYS`), as the name boxes are. Held by
  `a_click_or_open_on_a_slots_waveform_selects_and_strikes_it` and
  `a_slot_asked_to_be_heard_is_struck_at_the_next_buffer`.

## Drums ([NOTES.md § Implemented drums](NOTES.md#implemented-drums-deliberate-behavior))

- **Quick repeated strikes continue from live state: never reset phase/state on NoteOn.**
- A route reaches what the collection's modulation standard reaches (the DSP's `FULL_SCALE`,
  held by its `conformance`). One amount serves every target, so the host reads it as a percentage
  of its target's reach, and `routing_checks`' pair-by-pair readings do not apply: a **recorded
  deviation** (2026-10-07), as model-drums' (`a_route_amount_travels_what_every_pair_is_offered`).
- **A hit is its own velocity**: no accent bus or control. Notes landing on one slot at one sample
  reduce to one strike at the **winning owner's own** velocity (`ArbitrationResult::owner_strike`).
- Model behaviour, shared sources and calibration belong to the DSP crate; fidelity remains
  hardware-unverified.

## Parameter surface ([NOTES.md § Parameters](NOTES.md#parameter-and-routing-surface))

- **mxm-model-drums' scheme: the host holds what the panel can show at once** (the owner,
  2026-09-30, for this machine; done 2026-10-07). A slot is `model`, twenty general controls
  `c01`…`c20` (host name `Control k`), `level`, `pan`, `mute`, `solo`, `choke_group`, `output`,
  `midi_channel` and four route slots `route<r>_{source,target,amount}`; kit-wide are `master`,
  `lfo{1,2,3}_{rate,shape,sync}` and `resample` (`params::slot_ids`, `GLOBAL_IDS`;
  `the_ids_are_complete_unique_and_651`). Nested arrays add `_<slot>`, one-based.
- **The controls are the named ones of before, mechanically** (the owner, 2026-10-07): `params::control`
  holds which is which — model-drums' common seven first (Tune, Decay, Tone, Attack, the velocity
  response, the pitch drop, its time), then Body, Noise, Noise decay, Character. Each keeps its
  range, default, unit, smoothing and path into the DSP; every kit sounds bit-identical
  ([NOTES.md § the move](NOTES.md#the-move-to-general-controls-and-route-slots-2026-10-07)).
  Controls 12–20 mean nothing on any model: never read, never drawn.
- **A model shows only the controls its code reads, under its own names** (the owner, 2026-10-07:
  honest controls; decided from the code, never from renders). `editor::controls` is the table —
  each model's knobs, names and help, a control that waits on another saying so — held to the DSP's
  `ModelId::capabilities` (`each_model_shows_exactly_the_controls_its_code_reads`). A general name
  stays where honest; one that misleads names what the control does (*Soft hits*, *Gain*, *Snappy
  decay*, …). The table and the reasons: [NOTES.md § Each model's controls](NOTES.md#each-models-controls-2026-10-07).
- **IDs are free to change during pre-alpha** (the owner, 2026-10-07), a recorded deviation from
  `../AGENTS.md`'s *Permanent identifiers* until the first release; nothing migrates old IDs ("There
  are no saved projects - we are in pre alpha", 2026-09-30). Changing Model never changes the host
  parameter inventory; every default is zero, the reference sound.
- Output is stepped `L+R`, `1`…`16`; MIDI channel `Kit`, `Ch 1`…`Ch 16`; Choke group `Off`, `1`…`16`.
- **Choke group is a kit setting** (presets and Init carry it): Init and the audition kits `Off`,
  the creative kits grouped as a real kit (the owner, 2026-10-07).
  **Output, MIDI channel and `resample` are instance settings**, excluded from preset capture, apply,
  Init, completeness, identity baseline and dirty comparison through
  `mxm-preset::Instrument::is_instance_setting`. `master` is global.
- Mute and Solo are post-circuit: circuits keep running; with any Solo on, only unmuted soloed slots
  sound, so Mute wins.
- Model stores 0…255; the editor maps the available catalogue onto the grouped `mxm-ui` caret
  selector. An unavailable ID displays `Unavailable N` and renders silence.
- Exactly three kit LFOs, never per slot; `sync` is one button snapping Rate to a division; no valid
  tempo means the free Rate.
- **Four route slots a drum**: source `Off`, LFO 1–3, Wheel, Pressure, Velocity, Random; target
  `Off`, `Control 1`…`20`, `Level`, `Pan` (`routes::RouteTarget`). A route is in use when neither is
  Off; switching its source off keeps its target and amount; two on one source and target add; one
  aimed at a control the model does not read (12–20 on every model) does nothing.
  `Routes::routing_from` fills the DSP's unchanged per-slot grid; an in-use route at settled zero
  leaves its per-sample list. Controls, routes and the shell's
  DSP engine are boxed, so no host thread's stack overflows.
- The 3,227-parameter surface's IDs (`pitch_N`…, `route_<target>_<source>_{on,amount}_N`) and the
  older `lfo{1,2,3}_division` and unsuffixed route IDs are gone; their history is in
  [NOTES.md](NOTES.md#the-surface-before-2026-10-07).

## Interface ([NOTES.md § Interface](NOTES.md#interface))

- The editor implements [`../../docs/briefs/mxm-drum-machine.md`](../../docs/briefs/mxm-drum-machine.md).
  No standalone Routes card: each knob's routes are rows under it, over the selected slot's four
  route slots, as model-drums' editor draws them (`route_stack`): `‹ modulate ›` offers the sources
  not on it while a slot is free, adding takes a free slot (one aimed at that knob first) in one
  bracketed gesture, removing switches the source off. **Only a shown knob offers sources**; a route
  already aimed at a control the model does not show is drawn under `<name> (unused)`, removable,
  never offered more. **`‹ modulate ›` is a cursor stop** (`modulate_key`, slot and target; the
  owner, 2026-11-05): MENU opens its list, ↑ ↓ and Enter pick. Each LFO row is Rate, Sync, then
  six **drawn** shapes.
- Output is the last card: Level/Pan, Output, Choke group, MIDI channel, then **All slots**
  (`binding::set_together`), which is not a parameter and stores nothing.
- **Kit-wide controls sit in the app bar**: Master, then Resample and Export samples, sized from the
  widest label (`mxm_drum_shell::editor::pair_width`) and the last thing a narrow bar folds into `…`
  (`mxm_drum_shell::editor::menu_items`). The button reads "Export samples", never "Export pack".
- **The panel names a control by its model's name, the host by its number** (`Axis::name`); route
  rows read their knob's name (Level, not *Amplitude*). An Off or unavailable id keeps the eleven
  general controls, disabled. **No engineering prose in editor copy**; the model's description is
  the selector's hover text, in the sound's words.
- **The Kit card is the slots** (the owner, 2026-11-28; [NOTES.md § The Kit card](NOTES.md#the-kit-card-2026-11-28)):
  an even `tree` grid of sixteen cells, **4 × 4 at every width**, its floor and ceiling alike
  (`mxm_drum_shell::kit::column`); it decides `MINIMUM`. Each cell is mxm-kit's
  `mxm_drum_shell::kit`, which mxm-model-drums draws too: its slot's waveform with the name box,
  Mute, Solo and **the slot's model selector inside it**, each on a plate of the cell's fill no
  larger than its words; the fill flashes with the slot's peak and the selected slot is outlined.
  What is this machine's is `editor/kit.rs`: the strike its trace renders, the signature, and the
  selector's list grouped by machine. There is no Model card. A cell is as wide as its top row
  (`cell_width`); the model is a caption under the waveform (`selector_sublabel_cut`), **a name
  longer than the cell ending in "…"**, the whole name in its hover and accessible name, and
  Init's sixteen read whole (`inits_model_names_read_whole_in_their_cells`); its controls stand
  from its edges (the shell's `a_cell_holds_its_controls_whole_and_apart_at_its_narrowest`,
  `every_slots_mute_and_solo_line_up`).
- Selection is transient editor state and never moves a control; a model chosen or Solo selects
  its slot, the waveform's click strikes it (*Slot names*, above). Durable edits are bracketed
  gestures through one binding module.
- The waveforms render in the editor, never on the audio thread and never on the editor's frame
  (`mxm_ui::offthread`, two at a time), from the actual DSP model, cached per slot by their sound's
  signature; never a decorative curve.
  Every card body is a `mxm_ui::tree` with computed floors; the one declared number is the
  shell's `kit::TRACE_BAND`.
- **The room the cards leave holds a faint grid and a made-up circuit, nothing else** (mxm-ui's
  `paging::sheets`, `show_with_sheets`; the owner, 2026-11-29: *"Remove the diagrams, keep the
  blueprint grids"*, and *"fake electronic circuits ... As faint as the grid"*).
- An original interface: no pads, step-key row, hardware layout, product colours or typography.

## Presets ([NOTES.md § Presets](NOTES.md#presets-and-the-audition-kits), [§ creative kits](NOTES.md#the-fifty-creative-kits))

- Nine factory audition kits, one source machine each, named with a numeric source token and no
  manufacturer names (`README.md` maps them), on one fixed role map: 1–5 Kick/Snare/low/mid/high
  drum; 6–8 pitched percussion; 9 Rim; 10 Clap; 11/12 closed/open hat; 13 Cymbal; 14 Cowbell; 15
  Clave; 16 auxiliary. A missing role is muted, never filled. All 94 models appear exactly once.
- **Fifty creative kits follow** (`src/preset/creative.rs`, *Percussion*), on the same map, named in
  original words without machine numbers. A key moves only what its model shows, never a *Gain*;
  every closed hat chokes its open hat (the owner, 2026-10-07). The design is the table; an ignored
  generator writes the files, and the default suite compares them in memory and renders the bank.
- Kits never carry Output or MIDI channel. Routes are sparse: a route not in use stores nothing, an
  in-use one its source and target, and its amount when nonzero; an omission loads as the default.
  Kits carry Controls 12–20, at zero.

## Resample and the sample pack ([§ Resample](NOTES.md#resample-is-an-instance-setting-and-the-capture-happens-at-activation), [§ pack](NOTES.md#the-sample-pack--packrs))

- `resample` is off in Init and every kit; no kit engages it. `Resample::activate` runs in `activate`,
  never in `process`; a failed capture leaves the instrument live.
- **One capture per engage**: nothing re-renders while engaged, because installing a kit cuts
  sound. To change a frozen kit: off, edit, on. Tune, Decay and Soft hits (Controls 1, 2 and 5)
  stay live as playback controls; Tune, a key and bend only on a model that has Tune, as live.
- **Export writes the kit heard, under its name**: the patches its kit was captured from and the
  kit's name then (`mxm_drum_shell::capture::Heard`, the engage `Signals::frozen` names), Tune and Decay
  as set now, never an edit or a kit loaded since; a pack is struck at full strength, so Soft hits,
  a velocity curve, cannot reach it. **An activation keeps a kit at its rate whose patch has not
  moved** and captures one that has, as a state restored between two activations.
- Running toggles go to the shell's `CaptureWorker` (`mxm_drum_shell::capture`), one thread per instance joined in its
  `Drop`. **Never use nice-plug's `AsyncExecutor::execute_background`; `task_executor` stays a no-op.**
- `Resample::service` (the shell's, from `process`) is a pointer swap with no allocation, lock or drop. The shell's `CaptureBank` hands kits
  over by ownership and keeps two retired slots. Only a kit carrying the current engage number
  (`Resample::engagement`) and rate installs; the worker abandons overtaken renders.
- A test standing in for the worker stops it first (`plugin.resample.worker = None`).
- `pack.rs` writes 24-bit WAV one-shots and a manifest through mxm-kit's `mxm-audio-file`, never
  `mxm-audio-file-decode`. Files stop before the mix: unity gain, centred, Tune and Decay applied
  (`the_mix_cannot_change_an_exported_byte`). A pack's rate is fixed (`mxm_drum_shell::editor::PACK_SAMPLE_RATE`),
  whatever the host runs at; the capture that plays follows the host.
- **Export requires Resample's kit installed**: disabled, with its reason, while Resample is off or
  still recording (`mxm_drum_shell::editor::export_blocked`), and refused by the capture thread too
  (`mxm_drum_shell::capture::EXPORT_NOT_READY`), as the parameters may not be what will play. It runs on the
  capture thread through the shell's `Gate`, and picks its folder through `mxm_ui::offthread`.
- **The capture thread stops for teardown at every step**: between chunks of a render and of a
  one-shot, and every mebibyte of a pack's files (`pack::write_until`, the staging removed). What
  a teardown can wait for is one mebibyte written. **A pack is written one slot at a time**, each
  one-shot's buffer reserved fallibly (`PackError::Allocation`), as a slot read slowly can be long. A kit named for a Windows device (`CON`, `AUX`,
  `COM1`, …) takes `-kit` (`pack::slug`).
- **A capture thread that could not start is said** (`Signals::capture_unavailable`): Resample
  stays live and correct, and Export is disabled with why.
- **A test writes its packs under the build's own folder** (`pack::tests::scratch`), never on C:;
  nothing may resolve the real pack root inside one (`mxm_drum_shell::pack::root_under`). An existing pack is never
  overwritten, and each write stages in a directory of its own (the shell's `pack`) whose
  rename takes the name, so two instances exporting at once write two whole packs.

## Realtime ([NOTES.md § Realtime](NOTES.md#realtime))

- Host tempo is read once per block (ID 53, synced LFOs). No allocation, locks, formatting, logging,
  I/O or blocking in `process()`.
- Event groups use fixed arrays, built only where an event is due, bounded at 256 NoteOns and 256
  other events; past a bound only an order-independent result survives. Note ownership is
  `mxm_part_routing`'s `EventGroup` and `PartState`, with this plugin's laws (`NoteLaws`) and flood
  response passed in, and order-independent; same-offset controller events keep host order. Output selectors apply before
  triggers; buffers are capped at 64 samples between event checks.
- Smoothers advance once per rendered sample; a still engine rests instead (the DSP's
  `Engine::rest`) to the next event or the internal block's edge, when no event is due and
  `settled` finds every smoother a sample reads at rest. A smoother `next_frame` or the routes come
  to read joins `settled` in the same change
  (`a_parameter_gliding_where_a_sample_reads_keeps_the_kit_from_resting`,
  `a_still_engine_rests_what_rendering_every_sample_makes`); telemetry publishes once per internal block;
  `ProcessStatus::Tail` while any circuit is active, otherwise `Normal`, its length the longer of
  seven seconds and what the frozen hits have left to read (`Engine::frozen_tail_frames`).

# Work Guidance

- Implement one evidence-backed drum at a time; complete its DSP tests, parameters, editor
  capability explanation and listening status before adding the next selector entry.
- Keep manufacturer/model references in documentation, never product labels, preset names or
  parameter values.
- Do not add an internal sequencer, sample import, generic effect rack or a universal pitch engine.
- The editor uses `mxm-ui` controls; do not create a plugin-local dropdown or styling system.

# Verification

```bash
cargo test -p mxm-drum-machine
cargo clippy -p mxm-drum-machine --all-targets
cargo xtask bundle mxm-drum-machine --release
clap-validator validate "target/bundled/mxm-drum-machine.clap"
cargo test -p mxm-drum-machine-host-tests      # through MXM Player, against that bundle
```

**A change that must not move the sound** is proved with the same-sound harness, run before and
after and compared (`cargo test -p mxm-drum-machine --lib same_sound_digests -- --ignored
--nocapture`), and with the host test's recorded kit render. The recorded-kit fixture, the editor's
standard and tree checks, review pictures
(`MXM_PICTURES=after cargo test -p mxm-drum-machine --lib tree_pictures -- --ignored`) and the full
coverage list: [NOTES.md § Verification evidence](NOTES.md#verification-evidence). Hardware
fidelity, real multi-output DAW restoration, Linux and macOS remain unverified. *Since the split
(2026-10-06):* CI builds and tests Windows, macOS and Linux when started by hand, and Linux and macOS are checked later, together (root `AGENTS.md`, *Verification*).

# Child DOX Index

No child AGENTS.md files. This document covers the plugin.
