# Download History Implementation Plan

> **For agentic workers:** Executed natively in this session. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Keep finished, failed, and cancelled downloads in a `history.json` file so the Downloads list survives restarts and flags moved or deleted files.

**Architecture:** `history.rs` reads and writes the JSON file under a static mutex. `download.rs` appends a record when each job ends. The frontend loads records at startup and renders them with the same row builder as live jobs.

**Tech Stack:** Rust (serde, serde_json, tauri), vanilla JS frontend.

**Spec:** `docs/superpowers/specs/2026-12-26-download-history-design.md`

## Global Constraints

- The app never deletes, moves, or relocates video files.
- Records are only written when a job ends, never while it's active.
- Colours come only from `src/theme.css`.

## Review Focus

1. A history file that is corrupt or unreadable: the app still starts with an empty list. Test: `load` returns empty on bad JSON.
2. Two jobs finishing at the same moment: both records are saved. Test: two appends produce two records.
3. Retry of a history record: the old record is removed, so no duplicates. Covered in frontend step, verified by hand.
4. A record whose file was never written (no path): not flagged as missing. Test: `missing` is false when path is None.

## File Structure

- Create: `src-tauri/src/history.rs` (record type, load/append/remove, missing check, tests).
- Modify: `src-tauri/src/download.rs` (serialize items and options, write records on job end).
- Modify: `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs` (new commands).
- Modify: `src/main.js`, `src/style.css` (history rows, missing badge, remove action).

## Tasks

### Task 1: History storage

**Files:** Create `src-tauri/src/history.rs`; modify `src-tauri/src/lib.rs` (add `mod history;`).

**Interfaces:**
- Produces: `pub struct Record`, `pub struct HistoryRecord` (Record + `missing: bool`), `pub fn append(app: &AppHandle, record: Record) -> Result<(), String>`, `pub fn load(app: &AppHandle) -> Vec<HistoryRecord>`, `pub fn remove(app: &AppHandle, id: u64) -> Result<(), String>`, `pub fn missing_for(path: Option<&str>) -> bool`, `pub fn read_file(path: &Path) -> Vec<Record>`, `pub fn write_file(path: &Path, records: &[Record]) -> Result<(), String>`.

- [ ] **Step 1: Write failing tests** in `history.rs` for: bad JSON loads as empty; two appends keep both records (via `write_file`/`read_file` on a temp path); `missing_for(None)` is false; `missing_for(Some(nonexistent))` is true.
- [ ] **Step 2: Run** `cargo test history` — expect FAIL (functions missing).
- [ ] **Step 3: Implement** the types and functions. Records are sorted newest first in `load`. `append` reads, pushes, and writes under `static LOCK: Mutex<()>`.
- [ ] **Step 4: Run** `cargo test history` — expect PASS.

### Task 2: Write records when jobs end

**Files:** Modify `src-tauri/src/download.rs`.

**Interfaces:**
- Consumes: `history::append`, `history::Record`.
- Produces: `QueueItem` and `Options` derive `Serialize` (in addition to `Deserialize`/`Clone`). `QueueItem` gains `channel: Option<String>` and `thumbnail: Option<String>`.

- [ ] **Step 1:** Add the two `Option` fields to `QueueItem` and derive `Serialize` on `Options` and `QueueItem`.
- [ ] **Step 2:** In `run_job`, after each outcome (done, failed, cancelled), build a `Record` and call `history::append`. Ignore errors with `let _ =`, so a write failure never breaks a download.
- [ ] **Step 3:** `cargo test` — all tests pass.

### Task 3: Commands

**Files:** Modify `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs`.

- [ ] **Step 1:** Add `load_history(app) -> Vec<HistoryRecord>` and `remove_history(app, id: u64) -> Result<(), String>`. Register both in `invoke_handler`.
- [ ] **Step 2:** `cargo build` — succeeds.

### Task 4: Frontend

**Files:** Modify `src/main.js`, `src/style.css`.

**Interfaces:**
- Consumes: `load_history` (returns records with `missing`), `remove_history`.

- [ ] **Step 1:** Key every row by `j<jobId>` for live jobs and `h<recordId>` for history rows. `jobs` map keys and `removeRow` use these keys.
- [ ] **Step 2:** On init, call `load_history`, create a row per record (status from record, `missing` flag set), show the queue card when any exist.
- [ ] **Step 3:** Missing rows show badge "File moved or deleted" (warning colour) and only "Remove from list". Failed and cancelled history rows show "Remove from list" (failed also keeps Retry). Done rows with a file keep Open file and Show in folder.
- [ ] **Step 4:** Retry on a history row calls `remove_history` for the old record before starting the new download.
- [ ] **Step 5:** `node --check src/main.js` passes.

### Task 5: Verification

- [ ] **Step 1:** `cargo test` passes.
- [ ] **Step 2:** Manual check by the user: finish a download, close the app, reopen, and confirm the row is there; move the file and confirm the missing badge; remove the row.
