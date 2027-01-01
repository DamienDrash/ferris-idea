### Buttons of a row in Settings that give or take rights (SPEC-0126 behaviours 3 and 4, SPEC-0278 behaviour 8).
### protected: bundled texts only

rights-use = Use
rights-leave = Stop Using
rights-enable = Enable
rights-disable = Disable
rights-grant = Grant Permissions
rights-withdraw = Withdraw Permissions
rights-revoke-network = Revoke Network Access
rights-remove = Remove
rights-keep = Keep

# The question of a plugin's row, on the note line.
rights-remove-plugin = Remove { $plugin } and its permissions? Press Delete again or Remove; Esc keeps it

# "Approve with the keyboard" asks in its row (SPEC-0388 behaviours 48 and 51).
rights-approval-exposes = Exposes: two key presses approve an agent’s request; a key held or typed by mistake can grant it
rights-keep-off = Keep Off
rights-turn-on = Turn On: { $choice }

# Buttons of the AI Assistant page (SPEC-0138 v12 behaviour 1a). $file is a path, $reason an error of the system.
rights-ai-sign-in = Sign in…
rights-ai-sign-in-plan = Sign in with your plan…
rights-ai-sign-out = Sign out
rights-ai-connect = Connect…
rights-ai-install = Install Claude Code…
rights-ai-update = Update in Terminal
rights-ai-check = Check again
rights-ai-replace-token = Replace Token…
rights-ai-remove-token = Remove Token
rights-ai-details = Details
rights-ai-open-terminal = Open in terminal
rights-ai-find-agents = Find Agents on This Computer…
rights-ai-edit-config = Edit Agent Configuration
rights-ai-create-config = Create the File
rights-ai-config-missing = { $file } does not exist yet. It says which agents may start and with which rights. Create the File writes one that starts none; Esc leaves it.
rights-ai-config-failed = { $file } was not created: { $reason }
rights-ai-person-only = Only you can press this button, not a program

# An option that lowers security asks in its row (SPEC-0388 behaviour 48). $setting is its label, $exposes one of these sentences.
rights-exposes-ai = Exposes: questions and attached code go to the chosen service
rights-exposes-mcp-http = Exposes: any program on this computer that can read the token may call the IDE
rights-exposes-window = Exposes: agents and scripts with that right can do everything you can do in the window
rights-exposes-force-push = Exposes: commits on a remote branch can be replaced by yours
rights-exposes-classic-kex = Exposes: SSH connections to Azure DevOps run without protection against future quantum computers
rights-exposes-proxy-command = Exposes: a program runs for the connection that Ferris IDEA cannot hold to its rules; each use is logged
rights-exposes-ptrace = Exposes: processes in this project’s container may trace each other
rights-exposes-sudo = Exposes: programs in this project’s container may raise their privileges
rights-turn-on-now = Turn On
rights-is-on = { $setting } is on. { $exposes }

# The badge of a row that lowers security, why two of them are on by default, and the question before an address is taken (SPEC-0388 behaviours 47, 48 and 52). $exposes is one of the sentences, $address the address typed.
rights-lowers-security = Lowers security
rights-why-force-push = On by default. Why on: a rebased branch of your own cannot be pushed otherwise; the lease refuses when someone else pushed in between, and protected branches are never force pushed
rights-why-classic-kex = On by default. Why on: that service offers no newer key exchange, so clone, fetch and push over SSH to it would fail; it is used for Azure DevOps hosts only
rights-exposes-endpoint = Exposes: questions and attached code go to this address
rights-exposes-endpoint-key = Exposes: questions, attached code and the API key you typed go to this address
rights-exposes-completion-endpoint = Exposes: the code around the caret goes to this address at every pause in typing
rights-exposes-report-address = Exposes: a problem report you send goes to this address
rights-exposes-at = { $exposes }: { $address }
rights-not-this-address = Do Not Use
rights-use-this-address = Use This Address

# The page Permissions & Access (SPEC-0388 behaviours 54 to 63): the plain name of each right and what it allows. The names are quoted in two of the sentences: “Use Git remotes” and “Change the repository”
rights-name-write = Change files
rights-name-vcs-write = Change the repository
rights-name-vcs-history = Rewrite Git history
rights-name-trust = Trust the project
rights-name-secret-read = Read secret files
rights-name-run = Start programs
rights-name-debug = Debug
rights-name-terminal-read = Read the terminal
rights-name-http = Send HTTP requests
rights-name-remote = Use Git remotes
rights-name-ssh = Reach SSH hosts
rights-name-ports = Forward ports
rights-name-ui = Operate the window
rights-name-settings = Change your settings
rights-name-quit = Quit
rights-name-agents = Drive other agents
rights-name-recent-projects = Read recent projects
rights-name-vault = Store credentials
rights-name-ticket-write = Change tickets
rights-name-portfolio = Read the portfolio
rights-name-audit-read = Read the audit log
rights-means-write = Create, change, move and delete files of the project.
rights-means-vcs-write = Commit, branch, switch, merge, stash, pull and push. Pushing is also allowed by “Use Git remotes”.
rights-means-vcs-history = Rebase, reset, change or drop commits, delete branches, undo pushed or older work.
rights-means-trust = Mark the project as trusted, so that its own code may run.
rights-means-secret-read = Read files that commonly hold secrets (.env, keys, credentials) and the private values of the HTTP client.
rights-means-run = Start run configurations and commands on this computer.
rights-means-debug = Start debug sessions.
rights-means-terminal-read = Read the output of the terminal tabs, with secrets masked.
rights-means-http = Send requests through the HTTP client.
rights-means-remote = Fetch, pull and push. Pushing is also allowed by “Change the repository”.
rights-means-ssh = Browse, read and write files on your SSH hosts.
rights-means-ports = Make a port of a remote project’s host reachable on this computer only.
rights-means-ui = Read the interface, click, type and press keys in it.
rights-means-settings = Change settings, keymap, theme and plugin grants; they hold for every project.
rights-means-quit = Quit Ferris IDEA or close a project’s window.
rights-means-agents = Start the agents you configured, prompt and stop them, read their output, answer their permission requests.
rights-means-recent-projects = See the folders of the other projects you opened recently.
rights-means-vault = Store, generate, list and remove entries of the vault, never read a value; you approve each use.
rights-means-ticket-write = Create tickets, comment on them and move them along; closing one still needs your confirmation.
rights-means-portfolio = Read the main figures of every project of your portfolio.
rights-means-audit-read = Read a server’s audit log, which names people and the addresses they came from.

# The page Permissions & Access: headings, counts, the words of a cell for screen readers, taking rights back. $project is a folder name, $right one of the names, $file the file that was written
rights-group-files = Files and code
rights-group-run = Run
rights-group-network = Network
rights-group-ide = The IDE itself
rights-group-other = Other data
rights-page-scope = IDE · { $file }, one entry per project; settings.toml for the two switches; nothing in a project can grant a right
rights-page-intro = What agents may do in each project. Click a tick or press Space on it to withdraw the right. A right is granted where an agent asks for it, not here.
rights-page-count = { $count } of { $total } granted
rights-page-shown = Projects { $first } to { $last } of { $total }
rights-page-earlier = Earlier projects
rights-page-later = Later projects
rights-cell-granted = { $right }, { $project }, granted
rights-cell-not-granted = { $right }, { $project }, not granted
rights-page-nothing = “{ $right }” is not granted in { $project }. A right is granted where an agent asks for it
rights-page-withdrawn = “{ $right }” withdrawn from agents in { $project }, saved in { $file }
rights-page-returned = “{ $right }” given back to agents in { $project }
rights-page-withdraw-all = Withdraw All…
rights-page-withdraw-all-in = Withdraw All…: { $project }
rights-page-withdraw = Withdraw
rights-page-own-program = Only you can change rights here, not a program
rights-page-unreadable = The rights cannot be read: { $reason }
rights-page-all-ask = { $count ->
    [one] Withdraw 1 right of agents in { $project }?
   *[other] Withdraw { $count } rights of agents in { $project }?
}
rights-page-all-withdrawn = { $count ->
    [one] 1 right withdrawn from agents in { $project }, saved in { $file }
   *[other] { $count } rights withdrawn from agents in { $project }, saved in { $file }
}
rights-page-all-returned = { $count ->
    [one] 1 right given back to agents in { $project }
   *[other] { $count } rights given back to agents in { $project }
}

# Under the table of Permissions & Access (SPEC-0388 behaviours 61 and 62): where agents may push, and their rights on database connections. $connection is the name of a connection, $rights a list of the four names
rights-page-push = { $count ->
    [0] Agents may push in none of { $total } projects
   *[other] Agents may push in { $count } of { $total } projects
}
rights-page-kept-in = Kept in { $file }
rights-page-db = Database connections
rights-page-db-none = No agent has rights on a database connection.
rights-db-read-schema = Read the structure
rights-db-read-data = Read data
rights-db-modify-data = Change data
rights-db-modify-schema = Change the structure
rights-page-db-row = { $connection } in { $project }: { $rights }
rights-page-db-remove = Remove
rights-page-db-remove-in = Remove the rights on { $connection } in { $project }
rights-page-db-withdrawn = Rights on { $connection } withdrawn from agents in { $project }, saved in { $file }
rights-page-db-returned = Rights on { $connection } given back to agents in { $project }

# Under them the paired devices, such as a phone (SPEC-0388 behaviour 62a), and what each may do. $device is the name the device gave itself, $rights a list of the nine names, $folders a list of folder names
rights-device-view = Read the project
rights-device-edit = Change files
rights-device-run = Start programs and terminals
rights-device-debug = Debug
rights-device-vcs-write = Change the repository
rights-device-push = Push and pull
rights-device-ports = Forward ports
rights-device-agents = Use the agent tools
rights-device-ui = Operate the window
rights-page-devices = Paired devices
rights-page-devices-none = No device is paired.
rights-page-device = { $device }: { $rights }
rights-page-device-folders = May open only: { $folders }
rights-page-device-nowhere = May open no project
rights-page-devices-help = The rights of a device hold for the device, not for one project. The list of devices is where you take them back or remove a device.
rights-page-devices-open = Devices…
rights-page-devices-unreadable = The list of paired devices cannot be read: { $reason }

# The filter of Settings for what lowers security, the state of each row, its help and a search without a hit (SPEC-0388 behaviours 37 and 38). $count is the number of rows, $project a folder name, $query the text typed.
rights-filter-lowers = Lowers security ({ $count })
rights-state-on = On
rights-state-off = Off
rights-state-empty = Empty
rights-state-granted = Granted in { $project }
rights-filter-lowers-help = Everything that lowers security, on or off, and the rights agents hold. Choose a row to go to its setting
rights-filter-lowers-none = Nothing that lowers security matches "{ $query }"
