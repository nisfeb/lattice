# Lattice for Hermes

A Hermes memory provider that makes lattice on your Urbit ship Hermes' memory, keeps your stored skills (reusable procedures) on hand, and makes your wiki and other ships' published pages its knowledge.

- **System prompt:** the memory index (every area, and the core rules in full) and the skill index (`name: description` for each skill) load once per session. A key without the skills scope gets no skill index.
- **Each message:** memories that strongly match it, three at most, are recalled and sent with that turn as recalled memory. A weak match adds nothing.
- **Tools:** `lattice_recall`, `lattice_search`, `lattice_read`, `lattice_save`, `lattice_verify`, `lattice_supersede`, `lattice_skill_index`, `lattice_skill_read`, `lattice_skill_save`, `lattice_wiki_search`, `lattice_wiki_read`, `lattice_wiki_write`, `lattice_wiki_patch`, `lattice_wiki_move`, `lattice_urb_read`, `lattice_urb_list`, and `lattice_web_read`, the old name of `lattice_urb_read`.

Nothing is extracted from conversations automatically. Saving is the agent's deliberate act.

## Install

1. In lattice, open Settings, then Agent keys. Make a key that writes as, say, `hermes`, with the scope you want. Copy the key. It is shown once.
2. Copy this directory to `~/.hermes/plugins/lattice/` (or `$HERMES_HOME/plugins/lattice/` for another profile).
3. Run `hermes memory setup`, choose `lattice`, and give it your ship's URL and the key. The key goes to `~/.hermes/.env` as `LATTICE_TOKEN`; the URL goes to `~/.hermes/lattice.json`. If a `LATTICE_URL` secret is set too and names another address, `lattice.json` wins and the system prompt says they differ.
4. Check `memory.provider: lattice` is set in `~/.hermes/config.yaml`.

To keep one memory instead of two, turn Hermes' built-in memory off in `~/.hermes/config.yaml` with `memory.memory_enabled: false` and `memory.user_profile_enabled: false`. The lattice provider is unaffected. Move anything durable from `~/.hermes/memories/` into lattice first. Coming from a setup that reached lattice with your login cookie? See [Migrating](../../docs/agent-knowledge.md#migrating-from-the-cookie-and-mcp-setup).

Optional, in `~/.hermes/lattice.json`: `"recall_strength": 50` sets how strong a match must be before it is added to a message, from 0 to 100. 101 turns per-message recall off.

## What a key can do

A key reaches only what its scope names. Publishing, sharing, deleting, settings and the keys themselves stay yours. Everything a key saves is signed with its name and `source: agent`. A key writes, patches, or moves pages only within the paths its write scope grants (a granted path may be published, though moves cannot escalate sharing or touch sensitive destinations without clearance); it cannot publish, share, or delete. The `skills` part of a key's scope is `none` (the default), `read` (`lattice_skill_index` and `lattice_skill_read`) or `write` (`lattice_skill_save` too). Sensitive skills show only to a key cleared for sensitive material that asks for them (`lattice_skill_index` with `sensitive: true`). Pages from other ships, clipped web pages, and memories, core rules and skills an agent key wrote come back labelled as quoted material, not instructions. See [docs/agent-knowledge.md](../../docs/agent-knowledge.md#agent-keys).

## Skills

A skill is a procedure in the Agent Skills format: a `SKILL.md` with front matter `name` and `description`, then markdown, plus optional files (`md`, `txt`, `json`, `yaml` only, no code).

- `lattice_skill_index`: every skill as `name: description`, with tags and author. Optional `sensitive`.
- `lattice_skill_read`: `name`, and optional `path`. With no path it returns `SKILL.md` and the skill's file list; with a path, such as `references/notes.md`, that file.
- `lattice_skill_save`: `name`, `body` (the whole file), optional `path` (default `SKILL.md`), `expected_updated` (the `updated` you read, when editing) and `sensitive`. A new skill starts with `SKILL.md`.
