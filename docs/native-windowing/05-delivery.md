# Milestones, evidence and release gates

Page 5 of 6 · [Plan overview](README.md)

The following time boxes are planning estimates for one engineer with access to an interactive Windows desktop. Review them after the first demonstrations. The native default depends on observed parity. It has no calendar deadline.

| Order | Deliverable | Exit evidence |
| --- | --- | --- |
| First two days | Inventory the host and implement the geometry fixtures. Save current host results for a lightweight example and one text-heavy view. | Reproducible baseline and all side/midpoint cases pass headlessly. |
| Remainder of first week | Demonstrate the owned-window rule using winit's directional drag-resize on a press. Prototype the armed utility against an external fixture and two real programs. | Eight side positions work on both paths. Record border reach, constrained targets, focus and cancellation. |
| Next iteration, roughly 1–2 weeks | Introduce the neutral attachment and factory seams. Create one native Win32 window, draw through softbuffer and wake it from a worker. Expand the utility matrix independently. | The same example opens on either host. Resizing repaints during the drag. Close, reopen and shutdown release resources. |
| Following iterations | Migrate multi-window service, public consumers, input, IME, accessibility, controls, materials and optional GPU presentation. | Feature matrix and real-device checks below pass. Document remaining differences and keep affected applications on compatibility. |
| One opt-in release cycle | Invite downstream users to select native Windows, collect reproducible regressions, then change the Windows default. | Representative applications pass on both hosts. A clean consumer graph and a tested rollback accompany the release. |

## Measuring live resize

Instrument the current `frame_interval`, redraw, surface-resize and present paths before changing scheduling. Use the same release profile, machine, monitor, presenter, example, starting dimensions and repeated drag trace. Compare current winit, the new policy on winit and native Win32. Measure CPU work separately from time blocked waiting for presentation. Record requested, visible, allocated and last-presented sizes. Some surfaces must match the visible size exactly. Reuse CPU allocation capacity independently and bound retained memory after shrinking.

Try repeated 10-second diagonal sweeps, a sustained idle minute and rapid reversals on 60 Hz and a higher-refresh monitor where available. Report median and p95 input-to-present submission, missed refresh intervals, allocations, peak bytes, CPU while idle and time to the final full-quality frame. Submission timestamps measure only part of visible latency. Use a filmed pointer/frame sequence if making claims about end-to-end response. Capture input ordering during the same run. Coalesce superseded dimensions and pointer motion between semantic events. Preserve every release, key, wheel delta and gesture transition.

Proposed gates are zero idle redraws after settling in a static scene, zero content relayouts for tab reveal alone, final client bounds correct after every drag, and p95 input-to-submit within one refresh interval in the lightweight scene. Investigate any sustained pacing or allocation regression against the matched baseline. A heavier scene may reuse a cached frame while resizing, provided native controls stay aligned and the release frame redraws at full quality.

### Programmatic Windows baseline

Build the probe once and run each mode separately on the same monitor. The default run issues a ten-second diagonal sweep with reversals, restores the original size, waits for a matching frame, then measures one minute of idle. Add `--quick` for a two-second sweep and one second idle.

```powershell
cargo build -p liminalkit-windowing --example resize_probe --features win32-host --release --locked
target/release/examples/resize_probe.exe --winit --csv=winit.csv
target/release/examples/resize_probe.exe --winit-corners --csv=winit-corners.csv
target/release/examples/resize_probe.exe --win32 --csv=win32.csv
```

The worker issues the same stream of Win32 size requests at approximately 60 Hz. Each mode draws through softbuffer. Add `--text` for the order register with Latin and Thai fallback text, or `--hz=75` to change the request cadence. The probe matches a request to a completed presenter submission using outer dimensions and agreement between the current client size and presented buffer size. It reports p50 and p95 request-to-submit time, separate wall times for resize, draw and present, gaps above 1.5 reported refresh intervals, CPU pixel-buffer capacity changes, peak retained buffer bytes and process CPU during idle. CSV rows include the raw sizes and timestamps. Capacity changes cover the application's pixel vector. The comparison exercises OS resize scheduling and presentation. Physical drag timing, transient chrome and compositor display latency need separate runs.

One sequential release run on Windows build 26300, Core i7-13700H, with the host reporting a 75 Hz display, produced the following lightweight results at a 60 Hz request cadence.

| Host | Matched sizes | Request-to-submit p50 / p95 | Long gaps / maximum | Final size submitted | Idle frames / process CPU |
| --- | ---: | ---: | ---: | ---: | ---: |
| winit | 349 / 600 | 3.90 / 8.87 ms | 21 / 1,461 ms | 3.29 ms | 0 / 15.63 ms |
| winit with corner policy | 389 / 600 | 5.84 / 23.32 ms | 115 / 2,391 ms | 5.03 ms | 0 / 31.25 ms |
| Win32 | 594 / 600 | 3.78 / 6.89 ms | 23 / 54 ms | 3.37 ms | 0 / 46.88 ms |

Each run had one observed pixel-buffer capacity change and peaked at 2,048,000 retained bytes. Latency percentiles include only matched requests. The winit modes use the same path for the scripted sizing workload, so their large run-to-run spread calls for repeated measurements before attributing any difference to a host or promoting the default.

Two short runs of the text register at a 75 Hz request cadence showed the same sensitivity to run conditions. The first order was winit, winit with corner policy, then Win32. The second order was reversed.

| Host | First run matches | Repeat matches | Repeat p95 |
| --- | ---: | ---: | ---: |
| winit | 148 / 150 | 150 / 150 | 5.42 ms |
| winit with corner policy | 2 / 150 | 149 / 150 | 7.15 ms |
| Win32 | 1 / 150 | 148 / 150 | 7.29 ms |

The first native text run submitted the initial and final frames with no intermediate size. The repeat submitted nearly every size. Retain both runs when evaluating scheduling changes.

Paired forward/reverse `--quick` runs (2 s sweep + 1 s idle, Windows 11 Build 26300, 75 Hz display, 1 CPU buffer capacity change and 2,048,000 peak retained bytes in every run, 0 idle frames in every run) confirmed comparable matched-frame latency and similar cross-thread `SWP_ASYNCWINDOWPOS` gap variance across both hosts:

| Workload | Host | Forward matched / p50 / p95 | Reverse matched / p50 / p95 |
| --- | --- | ---: | ---: |
| Lightweight (60 Hz, 120 reqs) | winit | 47 / 2.11 / 5.69 ms | 53 / 2.87 / 14.52 ms |
| Lightweight (60 Hz, 120 reqs) | winit-corners | 41 / 2.30 / 9.45 ms | 46 / 2.45 / 5.75 ms |
| Lightweight (60 Hz, 120 reqs) | Win32 | 25 / 2.20 / 4.54 ms | 58 / 2.28 / 7.25 ms |
| Text register (75 Hz, 150 reqs) | winit | 55 / 2.95 / 5.69 ms | 53 / 3.24 / 8.10 ms |
| Text register (75 Hz, 150 reqs) | winit-corners | 56 / 3.81 / 6.35 ms | 61 / 3.74 / 7.39 ms |
| Text register (75 Hz, 150 reqs) | Win32 | 49 / 3.42 / 4.24 ms | 15 / 4.75 / 17.58 ms |

## Default-switch checklist

Run workspace tests and clippy with the project's supported feature combinations. Exercise CPU alone, GPU success and fallback, accessibility, native children, service mode and two simultaneous windows with different DPI. Test sleep/resume, monitor removal and display scaling changed during a drag. With Narrator, traverse two windows, activate a control and close the focused window. With a composition IME, place the candidate window at the caret and commit once. Keep raw event traces and a short pass/fail table with OS build and hardware. A green cross-build covers compilation only.

Retain a documented build selection for the compatibility host through the opt-in cycle. Before promotion, deliberately build that fallback and run the same example. If migration breaks a required input or assistive technology path, keep the affected configuration on winit, file the smallest reproducer and rerun both hosts after repair.
