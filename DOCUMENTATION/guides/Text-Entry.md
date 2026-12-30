# Text entry and modal routing

[Documentation](../README.md) / Guides

A game can bind a physical key to movement. An editor needs the text the
user actually entered, which may take several keystrokes. Let the operating
system combine them and keep the unfinished text in a separate preview.

From the [development checkout](../Getting-Started.md#use-the-development-branch),
keep the default `desktop` feature and add `text` to draw the preview.

```bash
cargo run --locked --features text --example text_entry
```

Type a few letters. F8 appends a test paste containing ` paste`. It leaves
your clipboard alone. If you use an input method editor (IME), start
composing another character and move focus away before confirming it. Only
the temporary text should disappear. F12 exits.

Open [the editor](../../examples/text_entry/main.rs) at `update`. A
`Preedit` event replaces the current preview. A `Commit` appends to the
document once. A `Cancel` drops the preview. Turning physical key events into
characters as well can insert the same character twice. To check composition
and missing glyphs without an IME or window, run the example's test.

```bash
cargo test --locked --features text --example text_entry preedit_fallback
```

To add an editor to your own application, register `WindowControls` as an
Application Resource, call `set_text_input(true)` while the editor owns focus,
and read the `FrameText` System parameter in FrameUpdate. The input types
also work with defaults disabled when injecting events in headless tests.

Desktop applies the request after the logical frame. A newly opened editor
starts native collection on the next frame. Opening it leaves earlier
physical keys unchanged.

For Display/Menu overlays, see [overlay cancellation and routing](Desktop-Overlay.md#cancellation-and-routing).
`InteractionChanged` cancels editor input without reporting a native focus loss.

`TextEvent` carries committed UTF-8, paste, IME preedit with optional byte
selection endpoints, logical editing commands and cancellation. The application
owns its document, grapheme segmentation, undo, supported-glyph policy and length
limit. Preedit is temporary and must not be appended to the document. Repeated
native editing keys remain occurrences; physical repeats never invent characters.
Debug formatting of semantic input redacts user text.

The complete text batch is limited to 1024 events and 64 KiB, with at most
16 KiB per event. These are UTF-8 byte counts, including preedit snapshots.
Selection endpoints must be UTF-8 character boundaries; reversed selections are
accepted. Invalid batches reject BeginFrame before time, physical input or
Systems change. Desktop buffer errors stop the runner rather than truncate a
commit. Limits bound payloads, not allocator metadata or native event storage.

## Ordering and ownership

Use `FrameText::ordered()` as the single dispatch stream for a modal editor.
It includes raw physical input, even keys without action bindings, and semantic
text in source order. `ModalKeyboard<Scope>` pairs presses and releases with the
scope that accepted the press. Dispatch only its returned deliveries. Changing
scope returns cancellation releases and quarantines held keys until release;
no buffered key is replayed into gameplay. Repeats and unmatched releases are
suppressed. On raw `InputEvent::FocusLost` or `InputEvent::InteractionChanged`,
call `focus_lost()` to cancel owners and forget keys whose releases may never
arrive. Pointer capture continues to use its existing API.

Process a mode-changing physical event immediately, then interpret subsequent
semantic events using the resulting scope. Thus open/type/close within one frame
has deterministic behavior for text already being collected. On close, clear
application preedit immediately, disable native entry and ignore subsequent text
until the editor reopens. Do not dispatch the same physical snapshot separately
to gameplay. FixedUpdate precedes FrameUpdate: for modal applications, collect
routed gameplay intents in FrameUpdate and apply those intents in the following
fixed tick. Existing FixedInput-based systems do not become modal automatically.

Focus loss cancels composition and discards all semantic content in that frame;
FrameText contains a single Cancel. Desktop ignores subsequent text while
unfocused. Closing native text collection delivers Cancel on the following
frame. A World transition that skips FrameUpdate discards that frame's text.
FrameText is empty in fixed ticks, Startup and rendering stages. Text is never
retained for fixed-step replay.

Before processing each frame, call `router.begin_frame(&input)` with the
`FrameText` parameter and dispatch any returned cancellation releases to their
original owners. After a skipped or interrupted FrameUpdate or a World change,
the router discards old ownership. Keys down before the new batch remain
quarantined until release. A key released during the gap can start a fresh
gesture immediately, including a key without an action binding.

When `input.delivery_interrupted()` is true, clear the old IME preedit and its
temporary caret before handling new text. Refresh the preview even if the
resumed frame is empty. This marker also appears on `FrameInput`. It leaves
the committed document and current event budget untouched. See the
[modal regression](../../tests/text_entry.rs) and the
[preview update](../../examples/text_entry/main.rs).

## Paste and headless injection

Clipboard access is explicit and application-owned. After obtaining authorized
clipboard text, call `WindowControls::paste_text(String)`: the desktop adapter
queues it for the next frame while text entry is enabled. This API does not
install Ctrl+V or read the clipboard automatically. Applications may use their
platform clipboard service or menu action. Headless hosts inject the same
`TextEvent::Paste` directly.

Use `FrameRequest::new(...).with_text(&events)` for tests. Without markers,
semantic events follow all physical input. To interleave them, place
`InputEvent::Text { index }` in the physical event slice: indices must enumerate
the entire semantic slice exactly once, in ascending order. Markers count toward
the physical event cap as well. Invalid or duplicate markers reject the frame.
Desktop produces this ordering automatically.

## Background file IO

For a runnable receiver and its frame-delivery limits, see
[commands from another thread](Entities-and-Resources.md#receive-commands-from-another-thread).

Keep paths, document bytes and save policy in the application. A bounded worker
can use `std::sync::mpsc::sync_channel` for requests and completions:

1. Start one worker outside Systems. Give requests a never-reused job ID, the
   issuing World generation and an owned validated snapshot. Cap snapshot bytes
   before cloning and include queued, worker-owned and completion payloads in
   the total memory budget. A capacity-one queue still permits one queued job
   plus one executing job.
2. From FrameUpdate use `try_send`, never blocking `send`. On Full retain the
   unsaved draft and show busy status; on Disconnected show a worker failure.
   Do not spawn a thread for each save or retry in an unbounded loop.
3. The worker performs file IO on its owned data and returns a bounded result
   (job ID, generation, success or structured failure). The application chooses
   temporary-file, flush, rename and durability policy. Never send raw ECS World
   access, renderer handles or mutable document references across threads.
4. In FrameUpdate drain at most a fixed number of completions with `try_recv`.
   Apply only results matching the current generation and pending job ID. A
   stale completion is discarded; it must not mark a new document as saved.
5. On World replacement mark outstanding jobs cancelled and reject stale results.
   Cancellation is cooperative: a filesystem write already started may still
   finish. Generation filtering prevents stale state changes, not external IO.
   If a save must finish before leaving, the application gates its transition.
6. On shutdown close the request channel and drain/drop the completion receiver
   before joining the worker outside the frame loop. A bounded completion send
   can otherwise block shutdown. Report worker panics and IO failures explicitly;
   do not silently discard unsaved drafts or log note contents.

The runtime does not own note paths, privacy rules, document validation or an
async executor. This pattern keeps file work outside the frame thread and World
state changes on the frame thread.

## Native probe

The [preview code](../../examples/text_entry/display.rs) leaves the stored
document and IME preedit untouched. It places the caret at the original UTF-8
selection endpoint before replacing unsupported characters for display. It
shows at most 120 scalar values on each side. Try Cyrillic `U+0448`, kana `あ`
and an `e` followed by a combining acute accent. A missing glyph displays
a replacement symbol. Move focus away during preedit and check that only the
temporary composition disappears. The example never prints document contents.
Backspace removes one Unicode scalar, so it can remove just the accent from
a combining sequence. For a caret that follows the rendered text, read about
[shaped clusters and text geometry](../rendering/Text.md#text-on-application-owned-surfaces).
The optional `--acceptance` argument checks a fixed external automation sequence;
it is not needed for ordinary manual input.
