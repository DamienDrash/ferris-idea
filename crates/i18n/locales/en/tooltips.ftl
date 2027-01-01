### The tooltips of the buttons (SPEC-0294). The id is the name of the button in crates/ui/src/tooltip.rs, where
### agents read the English texts; a test compares. The key follows the title by itself.

## Main toolbar

tip-main-menu-button = Main Menu
    .detail = Alt opens it too
tip-overview-button = Overview
    .detail = All projects and tasks, and what waits for you
tip-project-widget = Recent Projects
    .detail = Click to open or switch projects
tip-branch-widget = Git Branches
    .detail = Click for branches and Git actions
tip-save-button = Save All
tip-show-as = Show This File As
tip-run-widget = Run/Debug Configurations
tip-run-button = Run
tip-stop-button = Stop
tip-debug-button = Debug
tip-run-more = More Actions
    .detail = Profile, run or debug the current file
tip-search-everywhere-button = Search Everywhere
tip-settings-button = Settings

## Tool window header

tip-tool-window-options = Options
    .detail = Move or resize the window
tip-tool-window-hide = Hide
tip-project-view-chooser = Choose View
    .detail = Project or Project Files
tip-project-new = New
tip-project-locate = Select Opened File
    .detail = Shows the file of the active tab in the tree
tip-project-expand-all = Expand All
tip-project-collapse-all = Collapse All
tip-tool-window-more = More Tool Windows
    .detail = Every tool window, also those without a button

## Debug toolbar

tip-debug-rerun = Rerun
tip-debug-resume = Resume Program
tip-debug-pause = Pause Program
tip-debug-stop = Stop
tip-debug-step-over = Step Over
tip-debug-step-into = Step Into
tip-debug-step-out = Step Out
tip-debug-run-to-cursor = Run to Cursor
tip-debug-view-breakpoints = View Breakpoints…
tip-debug-mute-breakpoints = Mute Breakpoints
tip-debug-more = More
    .detail = Force steps, Smart Step Into, Reset Frame and more
tip-debug-console-up = Up the Stack Trace
tip-debug-console-down = Down the Stack Trace
tip-debug-console-wrap = Soft-Wrap
tip-debug-console-end = Scroll to the End
tip-debug-console-clear = Clear All
tip-debug-fragment = Code Fragment Mode
    .detail = Several statements; Enter starts a new line, ⌘↩ evaluates

## Run toolbar

tip-run-rerun = Rerun
tip-run-stop = Stop
tip-run-scroll-end = Scroll to End
    .detail = Follows new output while on
tip-run-soft-wrap = Soft-Wrap
tip-run-clear = Clear
    .detail = Empties the console of this tab, not the run
tip-run-window-more = More
    .detail = Copy Command Line, Open Run Configuration
tip-show-passed = Show Passed
tip-test-rerun-failed = Rerun Failed Tests
    .detail = Runs only the tests that failed in the last run
tip-test-sort = Sort
    .detail = As run, alphabetically or by duration
tip-test-expand-all = Expand All
tip-test-collapse-all = Collapse All
tip-test-history = Test History
    .detail = The last 10 runs of this configuration
tip-run-tab-close = Close Tab

## Find usages toolbar

tip-find-usages-rerun = Rerun Find Usages
tip-find-usages-stop = Stop
tip-find-usages-previous = Previous Occurrence
tip-find-usages-next = Next Occurrence
tip-find-usages-expand = Expand All
tip-find-usages-collapse = Collapse All
tip-find-usages-group = Group by File
tip-find-usages-group-kind = Group by Usage Kind
tip-find-usages-group-module = Group by Module
tip-find-usages-group-package = Group by Package
tip-find-usages-group-structure = Group by Class and Method
tip-find-usages-show-read = Show Read Access
tip-find-usages-show-write = Show Write Access
tip-find-usages-show-imports = Show Import Statements
tip-find-usages-group-dirs = Directory Structure
tip-find-usages-flatten-modules = Flatten Modules
tip-find-usages-export = Export to Text File
tip-find-usages-preview = Preview Source
tip-find-usages-close = Close
tip-find-usages-hide = Hide

## Todo toolbar

tip-todo-previous = Previous Occurrence
tip-todo-next = Next Occurrence
tip-todo-filter-all = Show All
    .detail = Shows the items of every pattern
tip-todo-filter-todo = Show todo Only
    .detail = Shows only the items of the pattern todo
tip-todo-filter-fixme = Show fixme Only
    .detail = Shows only the items of the pattern fixme
tip-todo-group-modules = Group by Modules
tip-todo-group-packages = Group by Packages
tip-todo-flatten = Flatten Packages
tip-todo-expand = Expand All
tip-todo-collapse = Collapse All
tip-todo-preview = Preview Source

## Find bar

tip-fif-case = Match Case
tip-fif-words = Words
tip-fif-regex = Regex
tip-fif-close = Close
tip-find-case = Match Case
tip-find-words = Words
tip-find-regex = Regex
tip-find-prev = Previous Occurrence
tip-find-next = Next Occurrence
tip-find-close = Close
tip-find-replace-toggle = Show Replace Field
tip-find-history = Recent Searches
tip-find-clear = Clear
tip-find-newline = New Line
tip-find-filter = Search In Selection, Comments, String Literals
tip-find-more = More
tip-replace-preserve-case = Preserve Case
tip-replace-exclude = Exclude
tip-fif-pin = Pin Window (Open in Find Window)
tip-fif-preview = Preview
tip-fif-filter = Comments and String Literals
tip-fif-newline = New Line
tip-ew-scope = Include Non-Project Items
tip-ew-preview = Preview
tip-ew-filter = Filter
tip-ew-find-window = Open in Find Window
tip-ew-case = Match Case
tip-ew-words = Words
tip-ew-regex = Regex
tip-ew-right-split = Open in Right Split

## Git log toolbar

tip-git-log-regex = Regex
tip-git-log-case = Match Case
tip-git-log-filter-remove = Remove This Filter
tip-git-log-clear-filters = Clear All Filters
tip-git-log-branch-new = New Branch…
tip-git-log-branch-checkout = Checkout Selected Branch
tip-git-log-branch-fetch = Fetch
tip-git-log-branch-expand = Expand All
tip-git-log-branch-collapse = Collapse All
tip-git-log-branch-favorite = Mark/Unmark as Favorite
tip-git-log-branch-only-favorites = Show Only Favorites

## Commit toolbar

tip-commit-tool-refresh = Refresh
tip-commit-tool-rollback = Rollback…
tip-commit-tool-diff = Show Diff
tip-commit-tool-group = Group By
tip-commit-tool-expand = Expand All
tip-commit-tool-collapse = Collapse All
tip-commit-tool-options = Commit Options
tip-commit-tool-changelists = Changelists

## Database toolbar

tip-database-new = New Data Source…
tip-database-edit = Data Source Properties…
tip-database-refresh = Refresh
tip-database-ddl = Show DDL
    .detail = The selected table or view as SQL in a read-only tab
tip-database-speed-search = Speed Search
    .detail = Type in the tree to find a name; ↑/↓ next match, Esc closes
tip-database-console = New Query Console
    .detail = A console bound to the selected connection
tip-database-table-data = Edit Data
    .detail = The selected table's rows in a data editor
tip-database-doc = Quick Documentation
    .detail = Columns, keys and indexes of the selection, from what the tree read
tip-database-filter = Filter Schemas
    .detail = Show only the schemas of the connection's schema filter, or all
tip-database-collapse = Collapse All

## Sql toolbar

tip-sql-cancel = Cancel Running Statement
    .detail = Asks the database to end the statement that runs now
tip-sql-tx = Transaction Mode
    .detail = Auto commits every statement; Manual keeps one transaction open until Commit or Rollback
tip-sql-commit = Commit
    .detail = Commits the console's open transaction
tip-sql-rollback = Rollback
    .detail = Rolls the console's open transaction back
tip-sql-history = History
    .detail = Statements run on this connection, newest first; a click puts one at the caret

## Services toolbar

tip-services-first = First Page
tip-services-previous = Previous Page
tip-services-next = Next Page
tip-services-last = Last Page
tip-services-pin = Pin Tab
tip-services-close = Close Tab
tip-services-view-table = Table View
tip-services-view-tree = Tree View
    .detail = One node per row, its columns as children
tip-services-view-text = Text View
    .detail = The page as a plain-text table to copy
tip-services-more = More
    .detail = Toolbar actions that do not fit the window

## Terminal toolbar

tip-terminal-new-tab = New Tab
tip-terminal-tab-close = Close Tab
tip-terminal-tab-ai = Shared with the AI chat
tip-terminal-search-case = Match Case
tip-terminal-search-prev = Previous Occurrence
tip-terminal-search-next = Next Occurrence
tip-terminal-search-close = Close

## Problems toolbar

tip-problems-hide = Hide
tip-problems-ai-attach = Attach the selected problem, else all listed, to the AI chat
tip-problems-group = Group by Inspection
tip-problems-sort-name = Sort by Name
    .detail = Otherwise by severity, then line
tip-problems-show-warnings = Show Warnings
tip-problems-show-weak = Show Weak Warnings
tip-problems-quick-fixes = Show Quick Fixes
    .detail = Opens the selected problem and its context actions
tip-problems-preview = Open Editor Preview
    .detail = Shows the code of the selected problem next to the list

## Other tool windows

tip-debug-watch-remove = Remove Watch
tip-build-tools-reload = Reload All Projects
tip-build-tools-execute = Execute Build Command
    .detail = Runs a Maven goal or Gradle task line in the selected module
tip-build-tools-offline = Toggle Offline Mode
    .detail = Maven -o, Gradle --offline: only the local caches are used
tip-build-tools-skip-tests = Toggle 'Skip Tests' Mode
    .detail = Maven -DskipTests: tests are compiled but not run
tip-build-tools-expand = Expand All
tip-build-tools-collapse = Collapse All
tip-build-tools-sources = Download Sources and Documentation
    .detail = Fetches the sources and Javadoc of the Maven and Gradle libraries
tip-build-tools-analyze = Analyze Dependencies
    .detail = Conflicts and every library of the selected module with the paths that bring it in
tip-build-tools-diagram = Show Dependencies Diagram
    .detail = Draws the resolved tree; Export keeps it as Mermaid, SVG or PNG
tip-build-tools-link = Link Build File
    .detail = Reads a pom.xml or Gradle build file, also in an ignored folder
tip-build-tools-unlink = Unlink Module
    .detail = Leaves the selected module and the modules inside it out of the project
tip-build-sync = Sync Build Changes
    .detail = The build file changed: read the project model again and resolve its dependencies
tip-build-sync-dismiss = Hide Until the Next Change
tip-endpoints-reload = Refresh
tip-hierarchy-close = Close
tip-hierarchy-sort = Sort Alphabetically
tip-hierarchy-expand = Expand All
tip-hierarchy-collapse = Collapse All
tip-hierarchy-refresh = Refresh
tip-structure-inherited = Show Inherited Members
tip-structure-anonymous = Show Anonymous Classes
tip-structure-lambdas = Show Lambdas
tip-er-close = Close Diagram
tip-plugin-panels-refresh = Refresh
tip-notifications-clear-all = Clear All
    .detail = Removes every notification from the list

## Editor tabs

tip-tab-close = Close
tip-problem-indicator = Problems
    .detail = Click to open the Problems tool window
tip-problem-previous = Previous Highlighted Error
tip-problem-next = Next Highlighted Error

## Status bar

tip-status-caret = Go to Line:Column…
    .detail = Caret line and column
tip-status-line-separator = Line Separator
    .detail = How lines of this file end
tip-status-encoding = File Encoding
    .detail = The encoding the file is read and saved in
tip-status-indent = Indentation
    .detail = Indent of this file
tip-status-file-type = File Type
    .detail = The language the file is treated as; click to override it
tip-column-mode-widget = Column Selection Mode
    .detail = Click to turn it off
tip-overwrite-mode-widget = Overwrite Mode
    .detail = Click to turn it off
tip-python-interpreter-widget = Python Interpreter
    .detail = Click to choose another

## Run and Debug name what they start

tip-start-run = Run '{ $name }'
tip-start-debug = Debug '{ $name }'
tip-start-nothing = Nothing to run in the current file

## Tickets

tip-tickets-refresh = Refresh
    .detail = Reads the tickets of this project again
tip-tickets-show-closed = Show Closed
    .detail = Lists done, cancelled and failed tickets too
tip-tickets-view-list = List
    .detail = Shows the tickets as a list
tip-tickets-view-board = Kanban
    .detail = Shows the tickets as a Kanban board with a column per state
tip-tickets-view-scrum = Scrum
    .detail = Shows the backlog, the iteration, its burndown and the velocity
tip-tickets-view-gantt = Gantt
    .detail = Shows the schedule by the critical path method
tip-tickets-view-eisenhower = Eisenhower
    .detail = Shows the open tickets by importance and urgency
tip-tickets-view-flow = Flow
    .detail = Shows the cumulative flow diagram: the tickets per state and day
tip-tickets-view-todo = To do
    .detail = Shows the open tickets as a checklist beside their Gantt bars
tip-tickets-view-scrumban = Scrumban
    .detail = Shows an iteration as a Kanban board beside the backlog it pulls from
tip-tickets-view-lean = Lean
    .detail = Shows flow, the value stream, cycle times and the Kaizen board
tip-tickets-view-roadmap = Roadmap
    .detail = Shows the epics and milestones on a timeline by month or quarter
tip-tickets-export = Export
    .detail = Copies or saves the board shown as CSV or Markdown
tip-tickets-stages-open = Stages…
    .detail = Joins adjacent columns of the Kanban board into named stages with one limit
tip-tickets-swimlanes = Swimlanes
    .detail = Groups the board's cards by assignee or kind
tip-tickets-new = New
    .detail = Writes a new ticket
tip-tickets-edit = Edit
    .detail = Changes the selected ticket's fields

## Cockpit

tip-cockpit-refresh = Refresh
    .detail = Computes the cockpit again; fetches connected pull requests
tip-cockpit-export = Export
    .detail = Copies or saves the cockpit as CSV or Markdown
tip-cockpit-portfolio-toggle = Portfolio
    .detail = Shows the main values of every project of your portfolio instead of the tiles
tip-cockpit-register-toggle = Agents
    .detail = Shows what was measured of each agent in this project instead of the tiles
tip-cockpit-customize = Customize
    .detail = Chooses the tiles, their order, the period and the thresholds
