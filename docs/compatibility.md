# Compatibility

What stays stable between omg versions, so scripts and saved state keep working.

## JSON output

Every command that prints JSON follows output schema **1**. `omg status` and `omg doctor --json` report it as `output_schema`. Plain `omg doctor` is a report for people, with plain lines after its JSON; scripts should use `--json`.

Within one output schema:

- fields may be added, and new values may appear in fields that hold a category, kind, tier or outcome;
- fields are never removed or renamed, and never change type;
- an unknown size or time is `null`, never `0`;
- paths are display strings and are not a way to address a file.

Removing or renaming a field raises the output schema. Scripts should ignore fields they do not know.

`omg scan` prints its suggestion summary to standard error. Scripts that parse its JSON must not merge standard error into it, or must pass `--no-suggest`.

`omg clean` prints a selection with a `fingerprint`; only `--confirm` with that exact fingerprint deletes anything, and a changed selection gets a new fingerprint.

## Configuration

`config.toml` is strict TOML: unknown keys are an error rather than being ignored. Within a major version keys are not removed and never given another meaning.

## Catalog

Signed catalogs use `schema_version = 1`. Tiers stay `info` and `review` and the action stays `info`; a catalog never grants deletion. A catalog with another schema version is refused, and the current one stays active.

A rule of the kinds `tool_sessions`, `tool_caches` or `tool_logs` must carry a `[rules.store]` table (`roots`, `patterns`, `target`, `min_age_days`, `min_bytes`) and no other kind may. Roots start with `~/.`, `{data}/`, `{config}/`, `{cache}/` or `$NAME/` and must resolve inside the home folder; patterns use `*` and `?` only, one per level. The kind `ai_tool_sessions` was replaced by `tool_sessions` (rule id `dev.ai-tool.session` kept, so existing ignores still apply). Category `unrecognized` (kind `unrecognized_store`) is new and is never suggested. Categories `duplicates` (kind `superseded_copies`) and `old_downloads` (kind `old_installers`) are new and are never suggested. A catalog may hold up to 128 rules (was 64). JSON findings carry the rule's `store` when it has one. Kinds `go_modules`, `xcode_archives`, `android_avd`, `conda_envs`, `jetbrains_old_versions`, `app_leftovers` and `fast_growing` are new, with the new categories `developer_data`, `app_leftovers` and `growth` (never suggested). Findings of project output may carry `activity` (`source`, `build`, `git`: Unix seconds or absent). `omg unexplained` prints `{"items": [{"path", "allocated", "unexplained"}]}`. Kinds `old_media`, `duplicate_files`, `agent_worktrees`, `app_data_caches` and `app_data_items` are new, with the new categories `old_media`, `duplicate_files`, `agent_worktrees`, `app_data` (never suggested) and `app_caches` (suggested). Findings of `old_media`, `duplicate_files` and `large_file` say how long the item has been unchanged in `explanation`.

## Index

The index is a SQLite database at schema 15. A newer omg migrates an older index forward on open. An older omg refuses an index newer than it knows and changes nothing; `omg doctor` shows `schema` and `schema_supported`. The index is a cache: moving the state folder aside and scanning again is always safe, but loses the deletion history and trend samples.
