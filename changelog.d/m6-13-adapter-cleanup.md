### Fixed
- Remote debugging: a debug adapter and its paused program no longer keep running on the host after the connection is lost and the debug session cannot resume; they end after 5 minutes, or at once when the debugger was stopped during the break (SPEC-0322) (#PR)
