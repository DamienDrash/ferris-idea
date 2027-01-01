### Настройки › Външен вид и поведение › Външен вид (SPEC-0131, SPEC-0337, SPEC-0369).
### needs native review

settings-appearance-theme = Тема
settings-appearance-sync-with-os = Синхронизиране със системата
settings-appearance-sync-themes = тъмна: { $dark } · светла: { $light }
settings-appearance-compact-mode = Компактен режим
settings-appearance-compact-mode-hint = по-ниски редове и лента с инструменти според компактните стойности на темата
settings-appearance-startup-animation = Анимация при стартиране
settings-appearance-startup-animation-hint = докато { -product } стартира; при „Намаляване на движението“ логото е неподвижно
settings-appearance-button-names = Имена на бутоните
settings-appearance-button-names-hint = имена и клавиши под иконите в страничните ленти, думи до Запазване, Изпълнение, Дебъгване и Спиране
settings-appearance-previews = Преглед до кода
settings-appearance-previews-hint = бутонът в горната лента, клавишите му и записите в менюто за Markdown, JSON, CSV и SVG; изключено: всеки файл се отваря като код
settings-appearance-sync-note = При синхронизиране със системата избраната тема става темата за своя вид (светъл или тъмен)
settings-appearance-editor-scheme = Цветова схема на редактора
settings-appearance-editor-scheme-hint = ←/→ или Enter избира; редакторите, конзолите и сравненията я следват, прозорецът запазва темата
settings-appearance-scheme-same-as-theme = Като темата

settings-appearance-language = Език
settings-appearance-language-hint = ←/→ или Enter избира; преведените текстове се сменят веднага
settings-appearance-language-scope = Прозорецът е преведен, но някои текстове все още са на английски, например части от съобщенията за грешки и това, което съобщават програмите и сървърите
settings-appearance-language-system = Системен ({ $name })
settings-appearance-language-share = { $name } · преведени { $share } % от подготвените текстове
settings-appearance-language-review = { $name } · преведени { $share } % от подготвените текстове, нужна е проверка
settings-appearance-language-override = { $value } е зададено в променливата на средата FERRIS_IDEA_LANG и се използва вместо тази настройка

## The frame of the dialog (SPEC-0388 behaviours 1, 1a).

settings-title = Настройки
settings-search = Търсене
settings-reset-page = Нулиране на страницата…
settings-close = Затваряне
dialog-close-first = Първо затворете диалога

## Buttons of the dialogs that had none before (SPEC-0275 behaviour 28e).

dialog-attach = Прикачване
dialog-do-refactor = Изпълнение на рефакторинга
dialog-stash = Скътване (stash)

## Settings › Appearance & Behavior › Keymap (SPEC-0105 behaviours 4, 18, 19). $keys is a shortcut, $action an action's name.

settings-keymap-change = Промяна…
settings-keymap-restore = Възстановяване
settings-keymap-recording = Натиснете клавишната комбинация (Escape отказва)
settings-keymap-press = Натиснете клавиш…
settings-keymap-added = { $keys } е добавена към { $action }
settings-keymap-added-shared = { $keys } е добавена към { $action }; използва се и от { $others }
settings-keymap-taken = ; macOS я взема за себе си ({ $what }), затова няма да пристигне
settings-keymap-restored = { $action }: вградените комбинации са възстановени
settings-keymap-removed = { $action }: комбинациите са премахнати
settings-keymap-help = Промяна… или Enter добавя комбинация · Премахване или Delete маха всички · Възстановяване или Shift+Delete връща вградените · ←/→ водят до бутоните

## Settings › Editor › Code Style and numbers with − and + (SPEC-0150 behaviour 2).

settings-decrease = Намаляване: { $field }
settings-increase = Увеличаване: { $field }
settings-style-columns = колони
settings-style-spaces = Интервали
settings-style-tabs = Табулации
settings-style-width = Отстъп за { $language }
settings-style-tab-width = табулация { $n }
settings-style-help = − и + или стрелките наляво и надясно променят числото, интервал или Enter превключва между табулации и интервали. Файл .editorconfig има предимство за своите файлове; Reformat Code и Tab използват тези стойности.

## A text or number typed into a field and not saved yet (SPEC-0388 behaviour 17). $field is the label.

settings-unsaved = ● не е приложено
settings-unsaved-name = { $field }: не е приложено

settings-agents-cap-offered = Предложено е ограничение на времето за агенти без прозорец

settings-mcp-http-failed = Включено, но не работи: { $reason }. За нов опит го изключете и включете отново.

# The last change of a switch in the status line (SPEC-0388 behaviour 18). $setting is its label.
settings-switch-now-on = { $setting } вече е включено (беше изключено)
settings-switch-now-off = { $setting } вече е изключено (беше включено)
