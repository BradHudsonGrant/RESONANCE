# 0037: Save writes the file

Date: 8 December 2026. Status: accepted. Changes when files are written in [ADR 0019](0019-writing-tags-into-files.md).

## Context

Saving a suggestion wrote the file, but a batch edit and a picked cover were kept in the library until Write edits was pressed. The app had two kinds of saved, and it was easy to think a file had changed when it hadn't. A batch edit also had nothing in the journal, so it couldn't be undone.

## Decision

- Suggestions, edits and covers are saved the same way. The file is written, the library takes the value, and both are one operation in the journal. Undo puts both back.
- A file that can't be written keeps its old value in the library too, and the app says which file and why.
- Fields with no frame in the file's format, such as the mix, are kept in the library. They are in the journal and can be undone.
- `WriteRule` in `crates/core` is Always, the default, or Ask each time. Ask shows what would change in each file before anything is saved. It doesn't ask when no file would change.
- Undoing a save leaves the file with a new size and time. The save before it takes those on, so saves to the same file can be undone one after the other.
- Edits that were waiting when the library is first opened with this version are listed once. Settings shows how many are left and can write them. Undoing that write leaves them waiting again, as they were.

## Why Always is the default

Every write is checked against the decoded audio, recorded and can be undone, so asking first protects nothing that Undo doesn't. Ask each time is there for anyone who wants to see each change.

## What follows from it

- A batch edit takes as long as writing its files. The sheet stays open until it ends.
- A track whose file is missing can't be edited until it is relinked.

## What would change it

Libraries on drives slow enough that a batch edit has to run as a job.
