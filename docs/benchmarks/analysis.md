# Analysis

The analysis budget is in [architecture.md](../architecture.md#performance-budgets). These are the numbers behind it.

## 26 November 2026, spectral front end ([#186](https://github.com/BradHudsonGrant/RESONANCE/issues/186))

Machine: ROG Zephyrus G16, Core Ultra 9 285H, Windows 11 Pro. Release build, one thread.

Method: six minutes of stereo test signal (a 220 Hz tone with a click every half second) pushed through `FrontEnd` in 8,192-sample pieces: mono mix, resampling to 44.1 kHz where needed, the 2,048-sample STFT and the median-filter split.

| Source rate | Frames  | Time  |
| ----------- | ------- | ----- |
| 44.1 kHz    | 31,008  | 6.7 s |
| 48 kHz      | 31,008  | 7.5 s |

About 50 times faster than real time on one core. Almost all of it is the two medians, 63 million of them for six minutes of audio.

Test signals separate cleanly: a 1 kHz sine is 0.9997 harmonic and a click train every half second is 1.0000 percussive.

## 2 December 2026, the library job

Machine as above. Dev build, with `resonance-analysis` and every dependency at `opt-level = 3`.

Method: 50 real tracks scanned and identified into a fresh library, then `resonance analyse`. Each track is decoded once and runs the beat model, key, bar features and phrases in turn. Time per track is the gap between consecutive `phrases` rows in `analysis_run`. The run was stopped after 27 tracks, which covers every result table.

| Tracks | Mean length | Mean per track | Median | Fastest | Slowest |
| ------ | ----------- | -------------- | ------ | ------- | ------- |
| 27     | 5.6 min     | 179 s          | 141 s  | 52 s    | 702 s   |

About 1.9 times faster than real time, far slower than the front end alone. Speeding it up is [#202](https://github.com/BradHudsonGrant/RESONANCE/issues/202). The TensorRT cache stayed empty, so the beat model ran on CUDA or the CPU; the run did not record which. Key and bar features each make their own pass through the spectral front end, so a shared pass is the first thing to try. There is still no budget for analysis.

## 3 December 2026, the app while a track analyses ([#205](https://github.com/BradHudsonGrant/RESONANCE/issues/205))

Machine as above, 16 logical cores. Release build.

Method: a fresh library with one real 6-minute MP3 and a generated 3-minute WAV, served by `resonance serve`. A script times `track_analysis` and `accept_and_write` on the WAV and a 200-row `tracks` page, plus a fixed 25 ms JavaScript loop in a separate process. That loop stands in for the UI. It runs these 20 times idle, then in a loop for as long as `analyse` runs on the MP3. The busy samples are split at the point the beat grid lands: the beat model ran for the first 74 to 75 s of each track.

Median and worst time in ms, before any change:

| Command            | Idle      | Beat model | After the model |
| ------------------ | --------- | ---------- | --------------- |
| `track_analysis`   | 0.9 / 1.2 | 0.8 / 4.4  | 0.7 / 1.8       |
| `tracks` page      | 0.6 / 0.7 | 0.5 / 4.2  | 0.5 / 1.2       |
| `accept_and_write` | 0.4 / 0.7 | 0.4 / 1.5  | 0.3 / 0.9       |
| 25 ms loop         | 26 / 28   | 24 / 66    | 24 / 56         |

The job used 252 s of CPU in 205 s, about 1.2 cores on average, so it never kept the machine busy. Commands answered as fast as when idle.

Tried, one at a time:

- The job and the ONNX Runtime threads below normal priority. Medians unchanged. The worst times moved from 4.4 to 1.7 ms during the model and from 1.8 to 7.5 ms after it, so the change is noise. 208 s for the track.
- The same, with ONNX Runtime capped at one thread fewer than the cores. Medians unchanged, worst times 1.1 to 2.5 ms, 25 ms loop at worst 60 ms. 207 s for the track.

Neither helped measurably, so both were reverted. On this machine the core does not slow the app while a track analyses, so the next place to look is the UI. `accept_and_write` here had no proposals to save, so it times the command and not a file write.

## 3 December 2026, time per track ([#202](https://github.com/BradHudsonGrant/RESONANCE/issues/202))

Machine as above. Release build.

`resonance analyse` now prints where the beat model runs and the time spent in each stage. The model ran on the CPU: TensorRT and CUDA both failed to load because the CUDA 13 libraries (`cublas64_13.dll` and others) are not installed.

Trace of one 4.4-minute MP3 at 48 kHz, before any change, 101.9 s in all:

| Step | Time | Share |
| --- | --- | --- |
| Decoding | 0.2 s | 0% |
| Spectrum for the beat grid | 31.6 s | 31% |
| Beat model, with its log-mel input | 5.1 s | 5% |
| Grid refinement | 0.03 s | 0% |
| Spectrum for the key | 31.8 s | 31% |
| Key from the spectrum | 0.03 s | 0% |
| Spectrum and time pass for the bars | 33.2 s | 33% |
| Bar features and phrases | under 0.1 s | 0% |

The spectrum is what the front end benchmark above measured at 50 times faster than real time, yet here each pass took 32 s. The front end was fed 8,192 samples at a time in that benchmark, and a whole track at once in the job. The STFT dropped each 512-sample hop from the front of a buffer holding the whole track, so every frame moved the rest of the track along.

Tried, one at a time:

1. Drop the hops a push has used in one go at the end of the push. Each spectrum pass fell to about 4 s. A test checks that a whole track in one push gives the same frames as the same track in pieces.
2. Read the spectrum once and feed the beat grid, key and bar features from it. They all used the same 44.1 kHz mono spectrum and median split, and only the bar chroma needs the key's tuning, so each frame keeps its chroma peaks until the tuning is known. A test checks that the key and bar features come out identical to separate passes. The track took 10.1 s: 9.8 s for the spectrum, the model and the time pass, and well under 0.1 s for each later stage.

Method as in "the library job" above, on the 50 fixture tracks and then on 100 tracks of a real house library, stopped after 100. Time per track is the gap between consecutive `phrases` rows.

| Build | Tracks | Mean length | Mean per track | Median | Fastest | Slowest |
| --- | --- | --- | --- | --- | --- | --- |
| Before, dev build (2 December) | 27 | 5.6 min | 179 s | 141 s | 52 s | 702 s |
| Change 1 | 46 | 5.5 min | 24.2 s | 25.4 s | 0.2 s | 51.5 s |
| Changes 1 and 2 | 46 | 5.5 min | 13.3 s | 13.8 s | 0.2 s | 30.0 s |
| Changes 1 and 2, house library | 100 | 6.2 min | 14.8 s | 15.2 s | 7.6 s | 20.9 s |

The 0.2 s fixture track has no beat grid, so nothing after the model runs. The house run had the browser UI open on the same library.

Both changes are kept. A track now analyses about 25 times faster than real time on the CPU, and 1,000 tracks take about 4 hours instead of 50. That sets the budget. The model is now about a third of each track; running it on the GPU is [#212](https://github.com/BradHudsonGrant/RESONANCE/issues/212).

## 4 December 2026, accuracy and throughput at the end of M5 ([#222](https://github.com/BradHudsonGrant/RESONANCE/issues/222))

Machine as above, with an RTX 5090 Laptop GPU (24 GB). Release build.

Method: the 50 fixture tracks (47 distinct recordings, 4.3 hours of audio) scanned and identified into a fresh library, then `resonance analyse` with the beat model already in place. Throughput is wall-clock time for the whole run. CPU time and peak working set come from the process, and GPU memory from `nvidia-smi` every half second. Accuracy compares the analysed BPM and key with the files' own BPM and key tags, read-only from the library. The key score is the MIREX weighted score: 1 for the same key, 0.5 a fifth away, 0.3 relative, 0.2 parallel, 0 otherwise. BPM uses MIREX Accuracy 1 (within 4%) and Accuracy 2 (also at double, half, triple or a third).

Throughput:

| Beat model on | Recordings | Wall clock | Per recording | Faster than real time | CPU time | Cores busy | Peak working set | Peak GPU memory |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| CPU | 47 | 602 s | 12.8 s | 26 times | 2,854 s | 4.7 | 2.27 GB | none |
| CUDA, TensorRT | not run | | | | | | | |

CUDA and TensorRT both failed to load: the CUDA 13 libraries are not installed on this machine, so the GPU columns stay empty. By stage the run spent 587 s finding beats, 10 s decoding and under 5 s on key, bars and phrases together. The beat model on the GPU is [#212](https://github.com/BradHudsonGrant/RESONANCE/issues/212) in v0.7.0, and these numbers are the CPU baseline it will be measured against.

Accuracy:

| | References | Result |
| --- | --- | --- |
| BPM within 0.1 | 9 | 8 |
| BPM within 0.5 | 9 | 9 |
| BPM Accuracy 1 and 2 | 9 | 9 and 9 |
| Key, same | 24 | 10 (42%) |
| Key, fifth | 24 | 6 |
| Key, relative | 24 | 0 |
| Key, parallel | 24 | 4 |
| Key, other | 24 | 4 |
| Key, MIREX weighted score | 24 | 0.575 |

46 of the 47 recordings got a beat grid and a key. The other is the 0.2 s fixture, which has no beats. Tuning was within 10 cents of concert pitch on 39 of 46 tracks, median -0.9 cents, range -36.7 to +48.4.

Only the tags the files already carry serve as references, so the sample is small: 9 BPM tags and 24 key tags, whose source is not known. No downbeat references exist on the fixtures, so downbeat accuracy is not reported. The CLI has no switch for the median split or the tuning correction, so the key was measured as shipped only, with both on.

Tempo is reliable on this material. Key is not yet: 42% exact and 0.575 weighted, and all 4 parallel answers are on minor references. [ADR 0031](../adr/0031-key-profiles-and-tuning.md) names this measurement as the reason to look again at the profiles. Measuring against references of known source and trying other profiles or a permissively licensed key model is [#223](https://github.com/BradHudsonGrant/RESONANCE/issues/223).

## 8 December 2026, selecting a track while the library is analysed ([#260](https://github.com/BradHudsonGrant/RESONANCE/issues/260))

Machine as above, with the beat model on the CPU. Release core, the UI from the dev server in Edge.

Method: 10 MP3s of 4 to 8 minutes, none analysed, with a job analysing them all. Each run waits until the job starts a track, lets it work for 3 s, then clicks a track near the end of the table. The time runs from the click until the Analysis tab shows the result.

| Run | The job reaches it after | Shown after |
| --- | --- | --- |
| 1 | 13.2 s | 30.3 s |
| 2 | 14.3 s | 28.1 s |
| 3 | 16.1 s | 27.0 s |

The selected track was always the next one taken, and only one job ran. The wait is the rest of the track the job is on plus the analysis of the selected one. Before, it was the analysis of every track ahead of it. Stopping the track in progress would save up to 16 s of that and throw its work away, so the job finishes it.

## 9 December 2026, several tracks at once ([#312](https://github.com/BradHudsonGrant/RESONANCE/issues/312))

Machine as above: 16 cores and 63.4 GB of memory, with the beat model on the CPU. Release builds, nothing else running.

Method: 430 tracks of a real house library scanned and identified into a fresh library, then copied once for each run so every run starts from the same queue. Each run is `resonance analyse` for 180 s, then stopped. Tracks are the `phrases` rows in `analysis_run`. Cores busy is the process's CPU time over wall-clock time, sampled each second, and memory is the peak working set.

| Run | Tracks in 180 s | Per track | Cores busy | Peak working set |
| --- | --- | --- | --- | --- |
| Before: one track, the model on every core | 12 | 15.1 s | 4.3 | 1.96 GB |
| 1 worker, the model on 2 threads | 8 | 22.6 s | 1.5 | 1.96 GB |
| 8 workers | 32 | 5.6 s | 12.0 | 14.26 GB |
| As many as are spare, first rule | 30 | 6.0 s | 12.4 | 24.56 GB |
| As many as are spare, kept rule | 30 | 6.0 s | 10.7 | 14.20 GB |

The first rule allowed one worker per core less one, and counted 1.2 GB a worker. It grew to more than 8 workers, which finished no more tracks and held 24.6 GB. A worker holds about 1.8 GB on these tracks, so the kept rule counts 2 GB a worker and allows at most half the cores. It starts at one worker and adds one every 2 s while the machine has room, so the 180 s include about 14 s of that.

The library now analyses 2.5 times faster on an idle machine: about 43 minutes for these 430 tracks instead of 108. How the count falls when another program takes the CPU is covered by the rule's tests and was not measured here.
