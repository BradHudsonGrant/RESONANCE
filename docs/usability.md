# Usability tasks

Six tasks that cover what a DJ does in the app before a mix: add music, fix tags, analyse, build a playlist, find a track and undo a mistake. They say whether the app can be used without being shown how, and the v0.7.0 overhaul ([ADR 0036](adr/0036-one-library-with-modes.md), [journey.md](design/journey.md)) is checked against them.

No run of this script has been timed. It is a fixed set of tasks to work through on a build, by someone who hasn't used the app where possible, and to note where they needed help.

## How to run it

- Run the desktop app on the start library below, at 1440 by 900, in the dark theme.
- Read each task out as written. Don't name a button, a menu, a mode or a key, and don't point.
- Note where the person looks first, what they try, and anything they say about it. Note each time they need help.
- A task is finished when its finish line is true. If they give up, note what they last tried and set up the start state of the next task.
- The tasks run in order, and each one says what it starts from, so any one can also be run on its own after a reset.

Needing help is the same for every task: the person asks how to do something in the app, is told or shown anything, or gives up. A question about the task itself (which tracks, what "fix" means) is answered with the task's own words and doesn't count.

## Start library

The tracks come from `fixtures-local/`, about 10 to 50 real files copied with `just fixtures-local <music folder>`. Saving tags writes into the files, so the tasks work on a copy of them, never on `fixtures-local/` itself. Everything lives under `target/usability/`, which git ignores.

Reset, from the repository root in PowerShell, with the app closed:

```powershell
Remove-Item -Recurse -Force target/usability -ErrorAction SilentlyContinue
New-Item -ItemType Directory target/usability | Out-Null
Copy-Item -Recurse fixtures-local target/usability/music
```

That is the start state of task 1: an empty library and a folder of music. For any later task, also read the folder in and open the app:

```powershell
just scan target/usability/music target/usability/data
just identify target/usability/data
just app target/usability/data
```

Then set up the task's start state in the app as the task says. Provider keys, if the build asks for any, are entered in Settings before the person sits down, so no task depends on them.

## Tasks

### 1. Add a folder

- **Start:** the reset above, then `just app target/usability/data`. The library is empty.
- **Say:** "Your music is in the folder `target/usability/music` in this project. Get it into the app."
- **Finished when:** every track in the folder is in the library.

### 2. Fix the tags on 10 tracks

- **Start:** the library from task 1. Before the person sits down, make a playlist called To tag with 10 tracks that say Needs tags. If fewer than 10 do, fill it with tracks that have no genre or no label.
- **Say:** "The 10 tracks in the playlist To tag have missing or wrong tags. Fix them, and make sure the files have the new tags too."
- **Finished when:** none of the 10 tracks says Needs tags, and the files hold the saved tags (check one in another player or with `just scan` into a new data folder).

### 3. Analyse them and check one grid

- **Start:** the library from task 2. None of the 10 tracks in To tag has been analysed.
- **Say:** "Get the tempo and key for the tracks in To tag. Then pick one of them and make sure its beats line up."
- **Finished when:** all 10 tracks have a tempo and a key, and the person has looked at one track's grid against its waveform and either kept it or corrected it, so that track doesn't say Check the grid.

### 4. Build a playlist of 8

- **Start:** the library from task 3. Every track is read in; most are analysed.
- **Say:** "Make a playlist called Friday with 8 tracks of your choice, in the order you'd play them."
- **Finished when:** a playlist called Friday holds 8 tracks in the order the person chose, and it is still there after the app is closed and opened again.

### 5. Find a track by key and tempo

- **Start:** the library from task 4. Before the person sits down, pick one analysed track that is the only one in the library with its key and a tempo within 2 BPM of its own, and note its key and tempo, rounded to a whole BPM.
- **Say:** "Find the track in this library that is in <key> at about <tempo> BPM." Give the key the way the app shows it.
- **Finished when:** that track is selected, found by key and tempo, not by scrolling through the whole library.

### 6. Undo a tag change

- **Start:** the library from task 5. Before the person sits down, change the title of one track in To tag to Wrong title, save it, and leave that track selected.
- **Say:** "The title of the selected track was changed by mistake. Put it back the way it was, without typing the old one."
- **Finished when:** the track and its file have their old title again.

## What to write down

For each run: the date, the build (the version and the commit), who ran it (someone new to the app, or not) and, for each task, finished or not, each time help was needed and why, and anything said that points at a name or a place in the app. Keep the runs here, one section each, newest first. Screenshots, if any, come from `just synthetic-library` only, never from the tracks above.

## Runs

None yet.
