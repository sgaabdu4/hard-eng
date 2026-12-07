"""PreToolUse hook entry (Claude Code and Antigravity). Python compiles a script it runs from source on every call, so the checks live in command_guard, which Python loads compiled."""

from command_guard import decision, respond

if __name__ == "__main__":
    raise SystemExit(respond(decision))
