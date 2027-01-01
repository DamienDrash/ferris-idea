### The build tool windows (Maven, Gradle, npm …), the dependency analyzer, Spring and the hierarchy (SPEC-0100, SPEC-0089).

build-missing = Could not find { $missing } ({ $module })
build-not-resolved = { $module } is not resolved yet: reload the build tools window first
build-not-found-mark = (not found)
build-not-found-part = · not found
build-before-sync = Before Sync
build-after-sync = After Sync
build-before-build = Before Build
build-after-build = After Build
build-before-run = Before Run
build-trigger-on = { $task }: runs { $when }
build-trigger-off = { $task }: no longer runs { $when }
build-press-shortcut = Press the shortcut for { $task } (Escape cancels)
build-shortcut-runs = { $keys } runs { $task }
build-shortcut-runs-also = { $keys } runs { $task }; also used by { $others }
build-no-shortcut = No shortcut assigned
build-analyzer-needs = The dependency analyzer needs a Maven or Gradle module
build-resolving-before = Resolving { $module } before the analysis…
build-unresolved = { $module } could not be resolved; see the problems
build-diagram-needs = The dependency diagram needs a Maven or Gradle module
build-linked = Linked { $file }
build-select-module = Select a module to unlink
build-unlinked = Unlinked { $module } ({ $folder }); "+" links its build file again
build-downloading-sources = Downloading sources…
build-resolving = Resolving dependencies…
build-reading = Reading…
build-no-files = No build files in this project
build-analyzer = Dependency Analyzer
build-conflicts =
    { $n ->
        [one] { $module } · { $n } conflict
       *[other] { $module } · { $n } conflicts
    }
build-no-conflicts = No version conflicts
build-versions = { $chosen } · { $count } versions
build-all-dependencies = All Dependencies
build-artifacts =
    { $n ->
        [one] { $n } artifact
       *[other] { $n } artifacts
    }
build-paths =
    { $n ->
        [one] { $chosen } · { $n } path
       *[other] { $chosen } · { $n } paths
    }
build-conflict-part = · conflict
build-profiles = Profiles
build-dependencies = Dependencies

## Spring
spring-needs = Needs ({ $count })
spring-needed-by = Needed by ({ $count })
spring-no-bean = No bean of the project
spring-missing = { $kind }: no bean
spring-beans =
    { $n ->
        [one] { $n } bean
       *[other] { $n } beans
    }
spring-beans-of = { $listed } of { $all } beans
spring-tests-hidden = · { $count } in tests not listed
spring-type-to-filter = Type to filter
spring-filter = Filter: { $text }
spring-kind = Kind: { $kind }
spring-kind-all = All
spring-reading = Reading beans…
spring-tests = Tests
spring-no-match = No bean matches the filter
spring-none = No Spring beans found in the project's Java sources
spring-test-mark = test

## Hierarchy
hierarchy-callers-of = Callers of { $name }
hierarchy-callees-of = Callees of { $name }
hierarchy-class-of = Class { $name }
hierarchy-supertypes-of = Supertypes of { $name }
hierarchy-subtypes-of = Subtypes of { $name }
hierarchy-method-of = Method { $name }
hierarchy-callers = Callers
hierarchy-callees = Callees
hierarchy-class = Class
hierarchy-supertypes = Supertypes
hierarchy-subtypes = Subtypes
hierarchy-legend = + defines the method · - inherits it · ! must define it
hierarchy-calls =
    { $n ->
        [one] { $place }  ({ $n } call)
       *[other] { $place }  ({ $n } calls)
    }
