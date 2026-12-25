# Schedule, hosts and models

Use the section of the host that runs the coordinator. An unattended run cannot answer prompts: allow the script, git and network access in the project's permissions, then prove it with one manual run.

## T3 Code

- Start: a new thread on the main checkout (Local), never a new worktree, on the `coordinator` model.
- Schedule check, each run before `probe`: call `list_scheduled_tasks`, also in scheduled runs, and use only tasks of this thread with the prompt `"Run the trello-coordinator skill."`. With `"schedule": "manual"`, delete them all. Else keep exactly one, titled `timer`, enabled, every `timing.everyMinutes`; delete the others with `delete_scheduled_task`. Tell the owner once when you make or change it.
- Workers: `delegate_task` with `isolation: "worktree"`, `target.providerInstanceId` (the role's `provider`, else your own), `target.model` and `clientRequestId` `card<N>-r<round>`. Follow up with `t3_thread_send`. A builder after a planner gets no `isolation`; its brief names that worktree.
- Run state: the worker in `t3_thread_list` with `includeSubagents: true`, read once a run, never polled. Going: `status` `running`, `starting`, `queued` or `preparing`, or an entry in `pendingBackgroundTasks`. `status: interrupted` is not going. `running` with no such entry and no new message or file change for 20 minutes is not going. `waitingForInput: true` waits on a person. Resume with `t3_thread_send`, `mode: "auto"`, or `"restart"` for a hung turn. Record a returned `taskId`. Cancel with `task_cancel`.

## Claude Code

- Schedule: in a session, `/loop <everyMinutes>m Run the trello-coordinator skill.` Unattended, an OS timer runs `claude -p "Run the trello-coordinator skill."` from the repository root. With `"manual"`, stop both.
- Workers: subagents with the role's model, each in its own worktree. Claude models only.
- Run state: none that a new session can read. Use the 20-minute rule in [workers](workers.md#follow).

## Codex

- Schedule: an OS timer runs `codex exec "Run the trello-coordinator skill." < /dev/null` from the repository root. With `"manual"`, remove it.
- Workers: Codex subagents with the role's model, continued from handover notes. OpenAI models only.
- Run state: as for Claude Code.

## On-demand trigger

T3 Code only, when `probe` reports `scheduleConfigured: false` or the owner asks for a start button. When `trigger.installed` is true, ask the owner once whether to use it instead of the timer. On yes, run `<trigger.register> --project <main checkout> --thread <thisThreadId>`, set `"schedule": "manual"` and delete the timer. Else set `"schedule": "timer"`. Once `schedule` is set, do not ask again.

## Roles and models

- `roles` in `trello.json` sets each worker's model, for the host that runs the coordinator. It overrides the project's general model rule for these workers.
- Without `roles`, use this host's models: the strongest for coordinator, planner and reviewer, a middle one for builder, the fastest for lookup, and the computer-use model to check signed-in screens.
- A role's model that this host lacks: say so and stop that role's work. Never use another model in its place. Edit `roles` before you move the coordinator to another host.
