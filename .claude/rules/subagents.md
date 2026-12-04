# Running subagents

- Tell a subagent with a long run: never end your turn while the run is going; poll it from a foreground loop under 9 minutes and repeat. A plain `nohup … &` lets it stop early and never resume.
- SendMessage to a still-running workflow agent starts a second copy. Prevent early stops instead of relying on it.
- Full model runs wait for all changes and review fixes. Rule text: before the first review, run the Writing Great Skills Reader and one Claude and one Codex case.
- Agents can stall with no error. Keep an on-disk handover note current, and watch transcripts early for interrupts, session-limit messages or 20+ minutes with no writes. On a stall, start a fresh agent in the same worktree from that note. Do not impose a token budget or planned handover point.
