### Какво става с работещите агенти, когато прозорецът на проекта им се затвори (SPEC-0393, поведение 5).
### needs native review

close-agents-one = В { $project } още работят агенти
close-agents-many = Агенти още работят в { $n } проекта
close-agents-kept = Те могат да продължат без прозорец. Заявките им те чакат; междувременно нищо не се разрешава.
close-agents-keep = Агентите да продължат
close-agents-stop = Спиране на агентите и затваряне
close-agents-cancel = Отказ

quit-agents = { $count ->
    [one] 1 агент още работи. Изходът го спира.
   *[other] { $count } агента още работят. Изходът ги спира.
}
quit-agents-stop = Спиране на агентите и изход

close-agents-from-now-on = Отсега нататък винаги така
close-agents-four-hours = Спиране на всеки агент след 4 часа работа
close-agents-no-limit = Ограничението на времето не можа да се зададе, затова нищо не беше затворено
close-agents-no-folder = Няма папка за настройките
close-agents-on-host = На другия компютър още работят агенти
close-agents-end = Приключва с прозореца:
