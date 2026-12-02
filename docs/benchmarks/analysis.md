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
