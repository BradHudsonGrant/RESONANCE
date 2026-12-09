# 0041: Analysis takes the CPU the machine can spare

Date: 9 December 2026. Status: accepted. Follows [ADR 0002](0002-model-runtime.md).

## Context

An analysis job took one track at a time. Its beat model ran on every core for about a third of each track, and the rest of the track ran on one thread. On a 16-core laptop that kept about 4 cores busy, and a library of 430 house tracks would have taken 108 minutes with most of the machine idle ([#312](https://github.com/BradHudsonGrant/RESONANCE/issues/312)). Until the GPU route lands ([#212](https://github.com/BradHudsonGrant/RESONANCE/issues/212)), the CPU is all most users have.

## Decision

- A job analyses several tracks at once. Each worker has its own beat-model session on 2 threads, so nothing is shared between workers but the queue, the report and the library lock. Sessions are opened as workers start and kept for the next pass.
- How many workers run is decided every 2 s from what the machine is doing: the CPU that other programs use, the CPU the app uses, and the free memory. The rule is `analysis_workers` in `crates/core/src/analysis_pace.rs`. It keeps 1 core and 2 GB free, counts what a worker costs from what the running ones use, adds one worker at a time while they are busy, and drops to what fits as soon as another program needs the room. It never runs fewer than 1 worker, nor more than half the cores.
- The machine is measured with `sysinfo`, already used by the benchmark command, in `crates/api/src/load_gauge.rs`. Where it can't measure, the job runs one track at a time.
- On the GPU the model still runs one track at a time, as ADR 0002 says.
- Pausing, Mix backing off and cancelling work as before. Workers report one at a time, so a paused job holds them all.
- Every track a job is on shows as analysing, and the job's progress counts the stage each has reached. The activity line names the track taken first.
- `resonance analyse --workers N` fixes the count, to compare counts.

## Costs

8 workers hold about 14 GB on 6-minute tracks. A machine with less free memory runs fewer. One worker alone is slower than before, since its model has 2 threads instead of every core, so a single track takes about 50% longer. Results are identical to one at a time, apart from the order rows are written in.

## What would change it

The GPU route, which runs the model one track at a time while the spectrum passes run on the CPU, or a measurement on a machine where more than half the cores pay off.
