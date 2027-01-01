### Decisions in the Services tool window: running a script of a request file, writing, committing and rolling back data.
### protected: bundled texts only

## The response handler of a request file runs only after the person approved it.
services-asks-script = The response handler { $name } did not run. Scripts from request files run only after you approve them for this project; read it first.
services-asks-approve = Approve and Run
services-asks-not-from-keyboard = Keys sent by a program cannot approve. Press Space or Enter on the keyboard or click.

## The buttons that write to the database or give changes up
services-asks-submit = Submit
services-asks-submit-count = Submit ({ $n })
services-asks-revert = Revert
services-asks-commit = Commit ({ $n })
services-asks-rollback = Rollback
## The tab Schema Diff asks before a statement that loses data goes into the script.
services-asks-loses = data loss
services-asks-loss-title = Data loss question
services-asks-loss = Include? This loses data — { $what }
services-asks-loss-changes = the statements change data
services-asks-include = Include
services-asks-include-key = Include (Enter)
services-asks-cancel = Cancel
services-asks-cancel-key = Cancel (Esc)
