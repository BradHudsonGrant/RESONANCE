# Analysis

There is no budget for analysis yet. These are the numbers to compare against as the analysers land.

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
