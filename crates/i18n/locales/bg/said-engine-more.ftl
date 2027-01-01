### Errors of containers, remote and databases without a row before (SPEC-0369 behaviour 14)
### needs native review

said-engine-login-refused = { $a }: входът е отказан. Ferris IDEA използва само вашите SSH ключове и агент; добавете ключ (`ssh-add`) или IdentityFile в ~/.ssh/config
said-engine-ssh = ssh: { $a }
said-engine-kubectl = kubectl: { $a }
said-engine-through-plugin = { $a } се свързва чрез WebAssembly приставката `{ $b }`; използвайте „Тестване на връзката“ или MCP инструмента test_connection
said-engine-devcontainer-start = Dev контейнерът не може да стартира: { $a }
said-engine-image-build = Изграждането на образа не успя: { $a }
said-engine-feature = Функция (feature) не може да се инсталира: { $a }
said-engine-workspace-start = Работното пространство не може да стартира: { $a }
said-engine-not-this-workspace = { $a } съществува, но не е на това работно пространство; премахнете го или го преименувайте
said-engine-exit-code = { $a } не успя с код на изход { $b }
said-engine-port-silent = Порт { $a } на работното пространство не отговаря: { $b }
said-engine-connections-open = Работното пространство вече има { $a } отворени връзки
said-engine-context-large = Контекстът за изграждане е по-голям от 512 MiB; добавете големите папки в .dockerignore
said-engine-path-long = Пътят { $a } е твърде дълъг за контекста за изграждане
said-engine-file-large = { $a } е по-голям от 1 MiB
said-engine-no-object = { $a } не съдържа обект
said-engine-tunnel = SSH тунел: { $a }
said-engine-no-port = няма свободен локален порт: { $a }
said-engine-disconnected = връзката е прекъсната от вас; „Повторно свързване“ свързва отново
said-engine-reattach-over = хостът пази сесията през периода за повторно свързване; „Повторно свързване“ стартира нов бекенд и запазва всяка незаписана промяна
said-engine-reconnecting = повторно свързване с { $a }
said-engine-busy = { $a } се свързва повторно в момента; опитайте отново след малко
