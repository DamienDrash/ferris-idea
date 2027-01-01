### The project cockpit: tiles, portfolio and agent register (SPEC-0351).
### $path is a file, $why the sentence of the system.

## Tiles
b2-cockpit-tests = Test health
b2-cockpit-build = Build health
b2-cockpit-coverage = Coverage
b2-cockpit-inspections = Inspections
b2-cockpit-dependencies = Dependency vulnerabilities
b2-cockpit-git = Git
b2-cockpit-delivery = Delivery (DORA)
b2-cockpit-flow = Flow
b2-cockpit-agents = Agents
b2-cockpit-databases = Databases
b2-cockpit-pulls = Open pull requests
b2-cockpit-computing = Computing the cockpit…
b2-cockpit-not-enough = Not enough data
b2-cockpit-not-enough-why = Not enough data: { $why }
b2-cockpit-no-value = no value
b2-cockpit-green = { $n } % green
b2-cockpit-lines = { $n } % of lines
b2-cockpit-problems = { $n } problems
b2-cockpit-affected = { $n } affected
b2-cockpit-commits = { $n } commits
b2-cockpit-per-week = { $n } / week
b2-cockpit-done-wip = { $done } done, WIP { $wip }
b2-cockpit-sessions = { $n } sessions
b2-cockpit-success = { $n } % success
b2-cockpit-waiting = { $n } approvals waiting
b2-cockpit-open = { $n } open
b2-cockpit-statements = { $statements } statements, { $slow } slow
b2-cockpit-hints = Hints
b2-cockpit-values = Values
b2-cockpit-definition = Definition
b2-cockpit-sources = Sources
b2-cockpit-source-read = { $kind }: { $path } (read at { $time })
b2-cockpit-source-newest = { $kind }: { $path } (newest { $day })

## Customize
b2-cockpit-none = None
b2-cockpit-min = Min
b2-cockpit-max = Max
b2-cockpit-not-number = { $name }: `{ $text }` is no number
b2-cockpit-below-zero = { $name }: { $text } is below 0
b2-cockpit-above-hundred = { $name }: { $text } is above 100
b2-cockpit-not-whole = { $name }: { $text } is no whole number
b2-cockpit-budget-no-number = the budget's amount `{ $text }` is no number
b2-cockpit-week = Week
b2-cockpit-month = Month
b2-cockpit-no-budget = no budget
b2-cockpit-per-week-budget = { $amount } { $currency } per week
b2-cockpit-per-month-budget = { $amount } { $currency } per month
b2-cockpit-budget-title = Budget (informs only; it never stops an agent)
b2-cockpit-budget = Budget: { $saved }
b2-cockpit-apply = Apply
b2-cockpit-remove = Remove
b2-cockpit-place = { $title }, place { $at } of { $of }
b2-cockpit-order = Order
b2-cockpit-threshold-on = Threshold on { $name }: { $bound }
b2-cockpit-thresholds = Thresholds
b2-cockpit-apply-thresholds = Apply Thresholds
b2-cockpit-days = { $n } days
b2-cockpit-period = Period
b2-cockpit-customize = Customize
b2-cockpit-tiles = Cockpit tiles

## Export
b2-cockpit-saved-pdf =
    { $pages ->
        [one] Saved the cockpit as PDF ({ $pages } page) to { $path }
       *[other] Saved the cockpit as PDF ({ $pages } pages) to { $path }
    }
b2-cockpit-write-failed = Could not write { $path }: { $why }
b2-cockpit-no-pdf = No PDF: { $why }
b2-cockpit-nothing = Nothing to export yet
b2-cockpit-copied = Copied the cockpit as { $format }
b2-cockpit-saved = Saved the cockpit as { $format } to { $path }
b2-cockpit-copy-csv = Copy as CSV
b2-cockpit-copy-markdown = Copy as Markdown
b2-cockpit-save-csv = Save as CSV…
b2-cockpit-save-markdown = Save as Markdown…
b2-cockpit-save-pdf = Save as PDF…

## Portfolio
b2-cockpit-h-green = Green share
b2-cockpit-h-coverage = Coverage %
b2-cockpit-h-affected = Affected deps
b2-cockpit-h-deploys = Deploys / week
b2-cockpit-h-throughput = Throughput
b2-cockpit-h-wip = WIP
b2-cockpit-h-blocked = Blocked
b2-cockpit-h-sessions = Agent sessions
b2-cockpit-h-budget = Budget %
b2-cockpit-h-slow = Slow statements
b2-cockpit-h-prs = Open PRs
b2-cockpit-h-other-blocked = Blocked by other projects
b2-cockpit-portfolio = Portfolio
b2-cockpit-project = Project
b2-cockpit-computing-cell = Computing…
b2-cockpit-row-computing = { $name }: computing
b2-cockpit-row-hints = { $name }: { $hints } hints
b2-cockpit-add-project = Add This Project
b2-cockpit-no-projects = No projects yet: Add This Project lists the open one
b2-cockpit-empty-values = Empty values

## Agent register
b2-cockpit-no-data = no data
b2-cockpit-of-decided = { $rate } % of { $decided }
b2-cockpit-r-agent = Agent
b2-cockpit-r-sessions = Sessions
b2-cockpit-r-median = Median turn
b2-cockpit-r-p90 = 90% turn
b2-cockpit-r-errors = Error turns
b2-cockpit-r-tools = Tool calls
b2-cockpit-r-success = Success
b2-cockpit-r-cost = Cost
b2-cockpit-d-runtime = Runtime
b2-cockpit-d-turns = Turns
b2-cockpit-model-line = Model { $model }: success { $rate }, cost { $cost }
b2-cockpit-no-record = No agent has a record in the period
b2-cockpit-measured-from = Measured from
b2-cockpit-register = Agent register
