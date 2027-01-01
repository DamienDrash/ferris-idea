### The agents of the AI Chat window: states, notes, the start of Claude Code and the choice of model (SPEC-0348, SPEC-0363).
### $name, $agent: an agent; $why: the sentence of the system or the agent.

## States
b2-agents-working = Working
b2-agents-needs-approval = Needs approval
b2-agents-needs-input = Needs input
b2-agents-idle = Idle
b2-agents-done = Done
b2-agents-failed = Failed
b2-agents-unknown = Unknown

## Notes
b2-agents-session-folder = its session folder: { $why }
b2-agents-no-settings = no settings folder is known, so no agent is configured
b2-agents-started-in-mode = { $id } started in { $mode }, which asks before changes; choose another under Mode
b2-agents-mode-switch-failed = { $id } could not be switched to { $mode }: { $why }
b2-agents-no-model-name = `{ $model }` is no model name
b2-agents-claude-code-failed = Starting Claude Code failed: { $why }
b2-agents-nothing-starts = Nothing can be started: { $why }
b2-agents-not-configured = `{ $agent }` is not in agent-host.toml
b2-agents-start-failed = Starting { $agent } failed: { $why }
b2-agents-checking = Checking Claude Code…
b2-agents-token-error = The Claude Agent's sign-in token: { $why }
b2-agents-answer-unsaved = The answer was not saved: { $why }
b2-agents-claude-agent-failed = Starting Claude Agent failed: { $why }
b2-agents-added = Added { $name } as `{ $id }` to { $file }
b2-agents-add-failed = Adding { $name } failed: { $why }
b2-agents-turn-undone = Turn { $turn } undone: { $files } file(s) put back
b2-agents-undo-refused = Undo refused: { $why }

## The start of Claude Code in a terminal
b2-agents-mode-asks = Asks before changes
b2-agents-mode-edits = Edits without asking
b2-agents-mode-plans = Plans only
b2-agents-mode-button = Mode: { $words } ({ $mode })
b2-agents-mode-for-claude = Mode for Claude Code
b2-agents-model = Model
b2-agents-model-for-claude = Model for Claude Code (empty: its default)
b2-agents-model-empty = empty: Claude Code's default

## A configured agent in words
b2-agents-headless = Headless CLI, runs one prompt
b2-agents-terminal-agent = Terminal agent, in a confined terminal
b2-agents-acp = ACP agent
b2-agents-no-network = no network
b2-agents-https = HTTPS to { $hosts }
b2-agents-without = without { $features }
b2-agents-tools = tools: { $kinds }
b2-agents-budget = budget { $amount }

## What an agent wrote, read into words
b2-agents-log-error = Error
b2-agents-log-warning = Warning
b2-agents-log-info = Info
b2-agents-log-debug = Debug
b2-agents-log-trace = Trace
b2-agents-models-more = { $n } models: { $shown } and { $more } more
b2-agents-models =
    { $n ->
        [one] { $n } model: { $shown }
       *[other] { $n } models: { $shown }
    }
b2-agents-data-fields =
    data from the agent ({ $n ->
        [one] { $n } field
       *[other] { $n } fields
    })
b2-agents-data-items =
    data from the agent ({ $n ->
        [one] { $n } item
       *[other] { $n } items
    })
b2-agents-confined-tab = Agent { $id } (confined)
b2-agents-no-acp = No other ACP program was found on this computer.

## Modes and models
b2-agents-default = Default
b2-agents-mode-value = Mode: { $value }
b2-agents-mode-of-agent = Mode of the agent
b2-agents-model-name = Model: { $name }
b2-agents-model-of-agent = Model of the agent
b2-agents-model-header = Model: { $header } ⓘ
b2-agents-model-set-by = Model: set by { $agent } ⓘ
b2-agents-model-not-chosen = The agent answers with another model than the one chosen
b2-agents-plan-model-set = { $agent } cannot use the model it is set to: your plan with its provider does not include it. Choose a model your plan includes in the agent's own settings (see Model: set by), then start the agent again.
b2-agents-plan-model-named-set = { $agent } cannot use the model { $model }: your plan with its provider does not include it. Choose a model your plan includes in the agent's own settings (see Model: set by), then start the agent again.
b2-agents-plan-model-choose = { $agent } cannot use the model it is set to: your plan with its provider does not include it. Choose a model your plan includes under Model.
b2-agents-plan-model-named-choose = { $agent } cannot use the model { $model }: your plan with its provider does not include it. Choose a model your plan includes under Model.
b2-agents-modes = Modes
b2-agents-models-list = Models
b2-agents-close = Close
b2-agents-no-choice = { $agent } does not offer a model choice to Ferris IDEA; it uses the model from its own settings. A change there applies to the next session.
b2-agents-no-choice-at = { $agent } does not offer a model choice to Ferris IDEA; it uses the model from its own settings ({ $place }). A change there applies to the next session.
b2-agents-reported-last = It reported { $model } last.
b2-agents-open-settings = Open { $name } settings
b2-agents-copy-path = Copy path
