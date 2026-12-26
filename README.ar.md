<!-- translation-of: README.md blob: 9aaaf267d51ca5b8f81f50021c4860d08433c3e3 review: needed -->
<!-- هذا الملف ترجمة عربية لملف README.md. حيث يختلف النصان، يُعتمد النص الإنجليزي. يسجّل السطر السابق النسخة الإنجليزية التي تُرجمت (معرّف Git blob). -->
<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/design/assets/ferris-idea-banner.svg">
    <img src="docs/design/assets/ferris-idea-banner-light.svg" width="100%" alt="لافتة Ferris IDEA: Your IDE. Your database. Your model. (بيئتك البرمجية. قاعدة بياناتك. نموذجك.) بيئة تطوير مكتوبة بلغة Rust مع عميل SQL مدمج، والذكاء الاصطناعي تختاره أنت. بجانب النص رمز السلطعون الخاص بـ Ferris IDEA أمام رسم تخطيطي لنافذة محرر.">
  </picture>
</p>

<h1 align="center">Ferris IDEA</h1>

<!-- language-switcher -->
<p align="center">
  <a href="README.md" lang="en">English</a> ·
  <b>العربية</b> ·
  <a href="README.bg.md" lang="bg">Български</a> ·
  <a href="README.de.md" lang="de">Deutsch</a> ·
  <a href="README.es.md" lang="es">Español</a> ·
  <a href="README.fr.md" lang="fr">Français</a> ·
  <a href="README.it.md" lang="it">Italiano</a> ·
  <a href="README.ru.md" lang="ru">Русский</a> ·
  <a href="README.tr.md" lang="tr">Türkçe</a> ·
  <a href="README.zh-CN.md" lang="zh-CN">简体中文</a>
</p>
<!-- /language-switcher -->

<div dir="rtl">

<p align="center">
  بيئة تطوير متكاملة (IDE) مكتوبة بلغة Rust مع عميل SQL مدمج، تبني فيها البرمجيات أنت والذكاء الاصطناعي الذي تختاره معًا.
</p>

<p align="center">
  <a href="#development-status"><img alt="المرحلة: stable" src="https://img.shields.io/badge/stage-stable-A3BE8C?style=flat-square"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml"><img alt="التكامل المستمر للمستودع العام" src="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/releases/latest"><img alt="أحدث إصدار" src="https://img.shields.io/github/v/release/DamienDrash/ferris-idea?style=flat-square&label=release&color=88C0D0"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/releases"><img alt="تنزيلات جميع الإصدارات" src="https://img.shields.io/github/downloads/DamienDrash/ferris-idea/total?style=flat-square&label=downloads&color=88C0D0"></a>
  <a href="#license"><img alt="الترخيص: Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-4C566A?style=flat-square"></a>
  <a href="#platforms-and-requirements"><img alt="نافذة سطح المكتب متحقَّق منها على macOS، Apple Silicon" src="https://img.shields.io/badge/desktop-macOS%20(Apple%20Silicon)-4C566A?style=flat-square"></a>
  <a href="#what-an-agent-can-do-with-it"><img alt="خادم MCP" src="https://img.shields.io/badge/MCP-server-4C566A?style=flat-square"></a>
  <br>
  <a href="https://registry.modelcontextprotocol.io/v0/servers?search=io.github.DamienDrash/ferris-idea"><img alt="سجل MCP الرسمي: io.github.DamienDrash/ferris-idea" src="https://img.shields.io/badge/MCP%20Registry-io.github.DamienDrash%2Fferris--idea-4C566A?style=flat-square"></a>
  <a href="https://lobehub.com/mcp/damiendrash-ferris-idea"><img alt="مدرج في LobeHub MCP" src="https://lobehub.com/badge/mcp/damiendrash-ferris-idea"></a>
  <a href="https://glama.ai/mcp/servers/DamienDrash/ferris-idea"><img alt="خادم MCP ‏DamienDrash/ferris-idea على Glama" src="https://glama.ai/mcp/servers/DamienDrash/ferris-idea/badges/score.svg"></a>
  <a href="https://mcpservers.org/servers/damiendrash/ferris-idea"><img alt="مدرج في mcpservers.org" src="https://mcpservers.org/badge.svg"></a>
  <a href="https://github.com/jaywcjlove/awesome-mac#ide"><img alt="مدرج في Awesome Mac، قسم IDEs" src="https://img.shields.io/badge/Awesome%20Mac-listed-4C566A?style=flat-square"></a>
  <a href="https://github.com/zed-industries/awesome-gpui#developer-tools"><img alt="مدرج في Awesome GPUI، قسم أدوات المطورين" src="https://img.shields.io/badge/Awesome%20GPUI-listed-4C566A?style=flat-square"></a>
  <a href="https://scorecard.dev/viewer/?uri=github.com/DamienDrash/ferris-idea"><img alt="OpenSSF Scorecard" src="https://api.scorecard.dev/projects/github.com/DamienDrash/ferris-idea/badge"></a>
  <a href="https://www.bestpractices.dev/projects/17348"><img alt="OpenSSF Best Practices" src="https://www.bestpractices.dev/projects/17348/badge"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/actions/workflows/reuse.yml"><img alt="فحص التوافق مع REUSE" src="https://github.com/DamienDrash/ferris-idea/actions/workflows/reuse.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/DamienDrash/ferris-idea"><img alt="نجوم GitHub" src="https://img.shields.io/github/stars/DamienDrash/ferris-idea?style=flat-square&color=4C566A"></a>
  <a href="https://github.com/sponsors/DamienDrash"><img alt="ادعم المشروع على GitHub" src="https://img.shields.io/github/sponsors/DamienDrash?style=flat-square&label=sponsor&color=4C566A"></a>
</p>

<p align="center">
  <a href="#what-an-agent-can-do-with-it">منصة الوكلاء (AI harness)</a> ·
  <a href="#install">التثبيت</a> ·
  <a href="#try-it-in-five-minutes">جرّبه</a> ·
  <a href="#features">الميزات</a> ·
  <a href="#development-status">الحالة</a> ·
  <a href="docs/COMPARISON.md">المقارنة (بالإنجليزية)</a> ·
  <a href="#the-story">القصة</a> ·
  <a href="#build-from-source">البناء</a> ·
  <a href="https://damiendrash.github.io/ferris-idea/">الموقع</a> ·
  <a href="docs/README.md">التوثيق (بالإنجليزية)</a> ·
  <a href="#support-ferris-idea"><b>الرعاية</b></a>
</p>

<p align="center">
  <img src="docs/images/shot-1-hero-dark.png" width="100%" alt="نافذة Ferris IDEA على مشروع Java صغير: شجرة Project على اليسار، والمحرر متوقف عند نقطة توقف في Warehouse.java مع قيم المتغيرات بجانب الشيفرة، وتحتها نافذة أداة Debug مع إطاري مكدس والمتغيرات batch وordered وitem وfresh وthis وitems">
</p>

<p align="center"><sub>برنامج Java متوقف عند نقطة توقف، مع القيم المضمّنة ونافذة أداة Debug · مشروع تجريبي · السمة Ferris IDEA Dark · بناء تصحيح من الإيداع <code>970f18e3</code>، 2026-11-14</sub></p>

Ferris IDEA بيئة تطوير متكاملة لسطح المكتب مكتوبة بلغة Rust: محرر، وفهم للشيفرة عبر خوادم اللغات، ومنقّح
أخطاء (debugger)، وGit، وأدوات قواعد البيانات، وعميل HTTP، وطرفية، كلها في نافذة واحدة. وهي أيضًا ما نسميه
**IDE AI harness** (منصة تشغيل وكلاء الذكاء الاصطناعي داخل بيئة التطوير): أكثر من 400 من عملياتها أدوات MCP ذات
أنواع محددة، فيستطيع الوكيل الذي تجلبه أن يعيد تسمية رمز، أو يتوقف عند نقطة توقف، أو ينفّذ SQL عبر بيئة التطوير
بدلًا من الصدفة (shell)، وكل أداة تغيّر شيئًا تتحقق من حق واحد من 18 حقًا تمنحها لكل مساحة عمل، أو من إذن قاعدة
بيانات تمنحه لكل اتصال. أول إيداع (commit) بتاريخ 2026-10-30؛ كتب وكلاء الذكاء الاصطناعي الشيفرة كلها تقريبًا،
ولم يقرأها أي إنسان كاملة. يقرر مالك مشروع بشري واحد النطاق والموافقات، والهدف الوظيفي هو نطاق IntelliJ IDEA
Ultimate، بما في ذلك أدوات قواعد البيانات.

<sub>مشروع مستقل: غير تابع لـ JetBrains، ولا تؤيده JetBrains ولا ترعاه. الإشعار الكامل: <a href="#independent-project-notice">إشعار المشروع المستقل</a>.</sub>

> [!NOTE]
> هذه ترجمة لملف [README.md](README.md) الإنجليزي؛ حيث يختلف النصان يُعتمد النص الإنجليزي. قد تتأخر الترجمة
> عن الأصل، والأرقام والإصدارات تتبع النص الإنجليزي. **صيغت هذه الترجمة بمساعدة الذكاء الاصطناعي ولم يراجعها
> بعد متحدث أصلي باللغة العربية، وهي تحتاج إلى مراجعة**؛ التصحيحات مرحّب بها في طلب سحب (pull request)
> ([CONTRIBUTING.md](CONTRIBUTING.md)).

> [!WARNING]
> **المرحلة stable (مرحلة 1.0، منذ v1.0.0)، لسير عمل اثنين؛ الإصدار الحالي v1.8.0.** يوجد تنزيل موقّع
> وموثّق (notarized) لنظام macOS على Apple Silicon في
> [أحدث إصدار](https://github.com/DamienDrash/ferris-idea/releases/latest)، وفيه أيضًا حزم Linux غير موقّعة؛
> لا يوجد بناء لنظام Windows. النافذة متحقَّق منها على macOS على Apple Silicon فقط. من بين 57 صف ميزات، قورن 53
> صفًا جنبًا إلى جنب مع البيئة المرجعية؛ وكثير من الميزات الأحدث، ومنها كل جديد من 1.5 إلى 1.8، ليس لها سوى
> اختبارات آلية. لا توجد مراجعة أمنية خارجية. كل الثغرات المعروفة: [حالة التطوير](#development-status).

> [!TIP]
> **Ferris IDEA مفتوح المصدر ومجاني، وسيبقى كذلك: بلا اشتراك، وبلا حساب، وبلا فحص للترخيص.** سعر ترخيص
> IntelliJ IDEA Ultimate لمؤسسة هو €719 لكل مطوّر في السنة حسب القائمة، أي €21,570 على مدى ثلاث سنوات لفريق
> من عشرة ([المقارنة](docs/COMPARISON.md)، بالإنجليزية). إذا كان Ferris IDEA مفيدًا لك، ففكّر في
> [رعاية المشروع](https://github.com/sponsors/DamienDrash).

<a id="highlights"></a>
## أبرز النقاط

يحمل كل سطر كلمة حالة؛ الكلمات معرّفة في قسم [الميزات](#features).

- إعادة التسمية، واستخراج متغير وثابت ودالة، والدمج المضمّن (inline)، عبر الملفات: **Works**
- الإكمال والتشخيصات والإصلاحات السريعة والتنقل للغات Python وJavaScript وTypeScript وJava وKotlin، عبر خوادم
  لغات تثبّتها أنت: **Works**
- منقّح أخطاء عبر DAP مع ستة محوّلات (adapters)؛ مشغّل اختبارات مع شجرة نتائج: **Works**
- Git من الحالة (status) إلى إعادة التأسيس (rebase)، مع الخطافات (hooks): **Works**
- طرفية SQL، وجدول النتائج، وتحرير البيانات، وشجرة المخطط، ومخططات ER، ومقارنة المخططات، وخطة الاستعلام، مع
  مقارنة جنبًا إلى جنب: **Works**؛ 13 موصلًا لقواعد البيانات اختُبرت على أنظمة حقيقية: **Experimental**
- كل ما سبق كأدوات MCP لوكيل، تحت نظام الحقوق: **Experimental**
- مشاريع بعيدة عبر SSH مع واجهة خلفية على المضيف: **Experimental**
- تذاكر مع لوحات List وKanban وScrum وGantt وEisenhower، يتشاركها البشر والوكلاء: **Experimental**
- لسان Agents يشغّل Claude Code ووكلاء آخرين داخل النافذة، ويسأل قبل التغييرات افتراضيًا: **Experimental**
- لا حساب ولا فحص للترخيص في المنتج؛ ولم يُعثر على قياس عن بُعد (telemetry) أو فحص للتحديثات عند قراءة الشيفرة
  قراءة ساكنة

<a id="use-it-or-not-yet"></a>
## استخدمه الآن أم ليس بعد

**جرّب Ferris IDEA إذا**

- كنت تبني وكلاء وتريد أن ترى ما يفعلونه بمنقّح أخطاء وجلسة قاعدة بيانات وعمليات إعادة هيكلة بدلًا من الصدفة؛
- أردت قراءة قاعدة شيفرة كتبها وكلاء وتبدأ بالمواصفات؛
- كنت تعمل على macOS على Apple Silicon (تنزيل موقّع أو Homebrew)، أو على Linux وتقبل نافذة لم يُتحقق منها هناك بعد.

**لا تستخدمه بعد إذا**

- كنت تحتاج إلى بيئة تطوير للعمل اليومي؛
- كنت تستخدم Windows (لا يوجد بناء لـ Windows)، أو Linux وتحتاج إلى نافذة متحقَّق منها؛
- كنت تحتاج إلى قارئ شاشة؛
- كنت تحتاج إلى حد أمني خضع للتدقيق بين الوكيل وجهازك.

<a id="what-it-costs-compared"></a>
## التكلفة مقارنةً بغيره

| | Ferris IDEA | IntelliJ IDEA Ultimate | DataGrip | VS Code مع Copilot | Grok Build (سابقًا Cursor) | Zed |
|---|---|---|---|---|---|---|
| السعر | **مجاني** | €199 سنويًا للأفراد (ثم €159، €119)؛ €719 لكل مستخدم سنويًا للمؤسسات | €109 سنويًا للأفراد؛ €259 للمؤسسات؛ مجاني للاستخدام غير التجاري | المحرر مجاني؛ Copilot Pro ‏$10، Business ‏$19 لكل مقعد شهريًا | من Plus ‏$8 إلى Ultra ‏$200 شهريًا؛ Teams من $30 لكل مقعد | Personal ‏$0؛ Pro ‏$10؛ Business ‏$30 لكل مقعد شهريًا |
| ثلاث سنوات، مطوّر واحد | **€0** | €477 | €261 | $360 | من $288 إلى $1,080 | من $0 إلى $360 |
| ثلاث سنوات، فريق من عشرة | **€0** | €21,570 | €7,770 | $6,840 | $10,800 | من $0 إلى $10,800 |
| مفتوح المصدر | **Apache-2.0** | لا | لا | الشيفرة المصدرية MIT، والمنتج بترخيص من Microsoft؛ Copilot لا | لا | GPL-3.0-or-later |
| الحساب | **لا يلزم** | للاشتراك | للاشتراك | لـ Copilot | نعم | للذكاء الاصطناعي المستضاف |
| القياس عن بُعد | **لم يُعثر على أي** في الشيفرة | معطّل افتراضيًا عدا تقارير الأخطاء | يُجمع بموجب الترخيص غير التجاري | مفعّل حتى تعطّله | *غير معروف* | يمكن تعطيله |
| الذكاء الاصطناعي | الوكيل أو النموذج الذي تجلبه، عبر 447 أداة MCP أو نقطة نهاية خاصة بك | JetBrains AI (‏AI Pro ‏€100 سنويًا)، مفاتيح خاصة، وكلاء | مثل IntelliJ IDEA | Copilot، مستضاف | مستضاف | مستضاف أو مفاتيح خاصة |
| أدوات قواعد البيانات | مدمجة؛ SQL على PostgreSQL وMySQL **Works** | مدمجة | الغرض من المنتج | *لم يُفحص* | *لم يُفحص* | *لم يُفحص* |

الأسعار والخطط والشروط كما نشرها الموردون في 3 December 2026: أسعار JetBrains باليورو دون ضريبة القيمة المضافة
كما عرضها متجرها في ألمانيا، والبقية بالدولار الأمريكي دون ضرائب؛ ثلاث سنوات بسعر القائمة مع الفوترة السنوية،
دون احتساب الأسعار التي أعلنتها JetBrains بدءًا من 1 February 2027. الأعمدة لا تشتري الشيء نفسه: سعر
Ferris IDEA لا يشمل مزوّد الذكاء الاصطناعي الذي تدفع له بنفسك. إعادة بناء النطاق الوظيفي لـ IntelliJ IDEA
Ultimate هدف المشروع، وليست أمرًا منجزًا ([حالة التطوير](#development-status)). ليس لـ Ferris IDEA بناء لـ
Windows، ونافذته متحقَّق منها على macOS فقط، ولا يدعم قارئات الشاشة، ولا يملك منظومة إضافات كبيئات التطوير
الراسخة، ولا دعمًا خاصًا، وشيفرته لم يقرأها أي إنسان كاملة. كل سعر مع مصدره، وAll Products Pack، وJetBrains AI،
وEclipse، وFleet: **[docs/COMPARISON.md](docs/COMPARISON.md)** (بالإنجليزية).

<a id="whats-new-in-15"></a>
## الجديد في 1.5

أضافت الإصدارات من 1.3.0 إلى 1.5.1 (من 2026-11-24 إلى 2026-12-01) الميزات التالية. لكل منها اختبارات آلية؛
لم تدخل أي منها المقارنة جنبًا إلى جنب بعد، لذا فكل منها **Experimental**. القوائم الكاملة:
[CHANGELOG.md](CHANGELOG.md) (بالإنجليزية).

سُجّلت الرسوم المتحركة من بناء الإصدار الموثّق v1.5.1 على مشروع تجريبي. قاد سكربتٌ النافذةَ عبر مشغّل واجهة
المستخدم الخاص بها، وكل إطار هو `ferris-idea drive screenshot` للنافذة؛ لم يُرسم أو يُعدّل شيء بعد ذلك. كيف
صُنعت: [docs/media/demos](docs/media/demos/README.md) (بالإنجليزية).

<p align="center">
  <img src="docs/media/demos/tickets-boards.webp" width="100%" alt="رسم متحرك لنافذة أداة Tickets في مشروع متجر تجريبي: قائمة التذاكر، ثم لوحة Kanban بالأعمدة proposed وready وassigned وin progress، ولوحة Scrum مع backlog ومجموعات sprint-3 ومخطط burndown وأعمدة velocity، ومخطط Gantt مع المسار الحرج وأشرطة معلّمة بالتأخر، ومصفوفة Eisenhower بالأرباع Do now وPlan وHand off وLater؛ وتبقى حقول التذكرة المحددة ظاهرة على اليمين">
</p>

<p align="center"><sub>List وKanban وScrum وGantt وEisenhower على التذاكر التجريبية الـ 18 نفسها · <code>ferris-idea drive click id=tickets-view-…</code> · بناء الإصدار v1.5.1، ‏Ferris IDEA Dark، تكبير بيئة التطوير 80 %، 2026-12-01</sub></p>

- **التذاكر واللوحات:** تحفظ View › Tool Windows › Tickets تذاكر المشروع كملفات نصية وتعرضها كقائمة أو على أربع
  لوحات: Kanban بعمود لكل حالة، وScrum مع الـ backlog والدورة (iteration) ومخطط burndown والسرعة (velocity)،
  وGantt مع المسار الحرج والعناصر المتأخرة، ومصفوفة Eisenhower حسب الأولوية والإلحاح. يقرأ الوكلاء التذاكر نفسها
  ويغيّرونها عبر MCP ‏(`ticket_board`، `ticket_scrum`، `gantt_schedule`، `ticket_eisenhower`)؛ وإذا غيّر وكيل
  الأولوية أو حقلًا من حقول التخطيط، ينتظر التغيير تأكيدك في النافذة.
- **نقل تذكرة:** لا يعرض Move to في تفاصيل التذكرة إلا الحالات التي يسمح بها جدول الحالات من موضع التذكرة الحالي؛
  ويمكن على لوحة Kanban أيضًا سحب بطاقة إلى عمود آخر، والنقل المرفوض يذكر السبب. تقبل الأعمدة حدًّا للعمل الجاري
  (WIP limit) عبر − و+.
- **اقتراحات ذكاء اصطناعي مضمّنة، كلمةً كلمة:** ‏⌥→ يقبل الكلمة التالية، و⌘→ بقية السطر، وTab كل الاقتراح.
  يمكن أن يستخدم الإكمال نموذجًا ونقطة نهاية خاصين به، مثل نموذج شيفرة محلي صغير، وصيغة fill-in-the-middle من
  واجهة completions. لا يُرسل شيء قبل أن تشغّل المساعد وتحدد نقطة نهاية.
- **Zoom IDE:** ‏⌃⌥= و⌃⌥- يكبّران كل نافذة ويصغّرانها ككل بخطوات من 50 إلى 200 %، و⌃⌥0 يعيد الضبط؛ ويعرض شريط
  الحالة نسبة التكبير ما دامت ليست 100 %.
- **لسان Agents** في AI Chat: يعمل Claude Code والوكلاء عبر ACP داخل النافذة مع حالتهم وأوضاعهم ونماذجهم؛ وتُستأنف
  جلسات Claude Code السابقة عبر Continue. تبدأ الجلسة الجديدة في وضع الوكيل الذي يسأل قبل التغييرات؛ أما الوضع
  الذي لا يسأل فاختياره لك وحدك.
- **Send to Claude Code** يرسل الأسطر المحددة إلى Claude Code المتصل بالمشروع.
- **AI Chat:** ‏"+" و@ يرفقان ملفات، أو تعريف رمز، أو إيداعًا، أو بنية المشروع كرقاقات (chips) ظاهرة؛ Regenerate
  يسأل من جديد، و‹ › يتنقل بين الإجابات.
- **Run Anything** (الضغط على Control مرتين)، و**الأوامر في Search Everywhere** ‏(`/fi` ثم Tab يفتح Files)، و**لوحة
  قيادة المشروع** (View › Tool Windows › Cockpit).
- **سجل القدرات (Capability registry):** ‏`ferris-idea capabilities` وأداة MCP ‏`capabilities` تسردان كل عملية
  بمعرّف ثابت ومخططات وتأثيرات وحقوق. ومنذ 1.7 صارت كل قدرة متاحة أيضًا كأمر،
  `ferris-idea <domain> <verb> --<option> <value>`، مع `--json` وحالة خروج لكل رمز خطأ؛ وتستدعي مكتبة Rust
  ‏`ferris-idea-sdk` القدرات نفسها (معاينة مبكرة؛ ستتغير واجهة المكتبة البرمجية).
- **التثبيت:** حزمة Homebrew cask لـ macOS، وحزم Linux ‏(AppImage، حزمة Debian، أرشيف) مع كل إصدار.
- **1.6 و1.7:** جلسات AI Chat مع طابور للطلبات وصندوق وارد للوكلاء وإشعارات حين تحتاجك جلسة؛ حزمة MCP Bundle
  مع كل إصدار؛ الهاتف يصحّح الأخطاء ويشغّل طرفية ويعرض نتائج الاختبارات ويعمل مع الفروع على المضيف المقترن؛
  لوحة Flow وتصدير اللوحات بصيغة CSV أو Markdown؛ موقع التوثيق؛ صورة حاوية مع كل إصدار. التفاصيل:
  [Timeline](README.md#timeline) (بالإنجليزية).

مزيد من الجديد مع الرسوم المتحركة: [What's New in 1.5](README.md#whats-new-in-15) (بالإنجليزية).

<a id="what-an-agent-can-do-with-it"></a>
## ما يستطيع الوكيل فعله به

**IDE AI harness** مصطلحنا لبيئة تطوير تقدّم عملياتها الخاصة لوكلاء الذكاء الاصطناعي كأدوات ذات أنواع محددة:
عمليات إعادة الهيكلة، ومنقّح الأخطاء، وجلسات قواعد البيانات، ونظام التحكم بالإصدارات، وإعدادات التشغيل (run
configurations)، والنافذة نفسها.

في Ferris IDEA تتحقق كل أداة تغيّر شيئًا من حق تمنحه أنت، وجزء من الأدوات يعرض معاينة أولًا افتراضيًا، وكل
استدعاء يغيّر شيئًا يترك سطرًا في سجل محلي. حلقة الوكيل ونموذجه يبقيان خارجها: لا يأتي Ferris IDEA بوكيل ولا
بنموذج. إنه يوفّر الأدوات، والفحوص وحدودها، والنافذة التي تراقب فيها وتتحقق.

```mermaid
flowchart TB
    agent["وكيل ذكاء اصطناعي<br/>أي عميل MCP، نموذجك"]
    you["أنت"]
    subgraph ide["Ferris IDEA"]
        mcp["خادم MCP<br/>stdio، أو HTTP على 127.0.0.1"]
        gate{"هل مُنح الحق أو<br/>إذن قاعدة البيانات؟<br/>هل المشروع موثوق؟"}
        svc["خدمات بيئة التطوير<br/>فهم الشيفرة · إعادة الهيكلة · منقّح الأخطاء<br/>قواعد البيانات · Git · التشغيل · الطرفية"]
        win["النافذة<br/>المحررات ونوافذ الأدوات"]
        log[("سجل الاستدعاءات المغيِّرة<br/>.ferris-idea/agent-log.jsonl")]
    end
    agent <-->|"استدعاء أداة، نتيجة أو رفض"| mcp
    mcp --> gate
    gate -->|"نعم"| svc
    gate -.->|"لا: يذكر الحق الناقص"| mcp
    svc --> win
    mcp -.->|"كل استدعاء مغيِّر، والمرفوض أيضًا"| log
    you -->|"تمنح الحقوق، تثق بالمشاريع"| gate
    you <-->|"تراقب، تحرر، تتحقق"| win
```

<sub>مسار استدعاء الأداة. قراءة الملفات والمعاينات لا تحتاج إلى حق. الأداة التي تملك تشغيلًا تجريبيًا (dry run) تعرض معاينة ما لم يقل الاستدعاء غير ذلك. الخطوط المتقطعة: لا يمر بها كل استدعاء. ما لا تغطيه البوابة مذكور في <a href="#what-the-model-does-not-cover">ما لا يغطيه النموذج</a>.</sub>

<a id="try-it-in-five-minutes"></a>
### جرّبه في خمس دقائق

ابنِه من الشيفرة المصدرية واربطه بـ Claude Code:

```sh
cargo build -p ferris-idea
claude mcp add ferris-idea -- "$PWD/target/debug/ferris-idea" mcp /path/to/project
```

ولأي عميل MCP آخر، الخادم نفسه كمدخل إعدادات:

```json
{
  "mcpServers": {
    "ferris-idea": {
      "command": "/absolute/path/to/ferris-idea",
      "args": ["mcp", "/absolute/path/to/project"]
    }
  }
}
```

> [!NOTE]
> يُطوَّر المشروع ويُختبر يدويًا باستخدام Claude Code. سطر `claude mcp add` هو صيغة ذلك العميل. يُتوقع أن تعمل
> العملاء الأخرى مع المدخل أعلاه، لكنها لم تُختبر بعد.

| طريقة الوصول | الأمر أو العنوان | الحالة |
|---|---|---|
| MCP عبر stdio، دون نافذة | `ferris-idea mcp <directory> [--trust]` | Works |
| استدعاء أداة واحد من الصدفة | `ferris-idea call <directory> <tool> ['<json>']` | Works |
| قياس أداء الوكلاء على سكربتات أدوات مسجّلة، مع تقرير بصيغة JSON | `ferris-idea agent-bench [<tasks folder>] [--out <file>]` | Experimental |
| MCP عبر HTTP من النافذة العاملة، مع نص محررك غير المحفوظ | `http://127.0.0.1:<port>/mcp`، رمز Bearer لكل تشغيل | Experimental |
| قيادة النافذة من الصدفة: أوامر النافذة، والنقر على عناصر موسومة، والكتابة في المحررات والنوافذ المنبثقة، ولقطات شاشة للنافذة على macOS | `ferris-idea drive <verb> …` | Experimental |

MCP عبر HTTP معطّل افتراضيًا. تشغّله من Settings › Tools › AI Assistant › "Serve MCP to local agents over
HTTP"؛ ويبدأ فورًا دون إعادة تشغيل. تكتب النافذة العاملة حينها عنوان HTTP والرمز في `mcp-http/<pid>.json` داخل
مجلد إعداداتك. لا تلصق هذا الرمز في بلاغ (issue) أو محادثة. لا يقدّم الخادم سوى الأدوات: لا موارد MCP، ولا
موجّهات (prompts)، ولا sampling، ولا elicitation.

ما يفعله الوكيل به، في خمس خطوات. يمكن تجربة كل أداة من الصدفة باستخدام `ferris-idea call`.

1. **معاينة دلالية.** تجيب `rename_symbol` بالتعديلات التي ستجريها عبر الملفات؛ والتشغيل التجريبي هو سلوكها
   الافتراضي.
2. **البوابة.** الاستدعاء نفسه مع `"dry_run":false` ودون الحق `write` يُرفض، ويذكر الرفض المدخل الذي عليك
   إضافته.
3. **منقّح الأخطاء.** ‏`set_breakpoint` و`debug_start` و`debug_evaluate` توقف برنامجًا عند سطر وتعيد قيمة متغير.
4. **قاعدة بيانات.** الاتصال الذي يصفه المشروع لا يعطي الوكيل شيئًا حتى تمنحه أنت. وفي مشروع لم تثق به
   (`ferris-idea trust add ~/shop`) لا يُفتح الاتصال أصلًا. وفي مشروع موثوق، يذكر الرفض المدخل الذي عليك
   إضافته (مخرجات حقيقية للبرنامج بالإنجليزية):

```console
$ ferris-idea call ~/shop run_sql '{"connection":"shop","sql":"select name, city from customer order by name"}'
error: not granted: nothing was run: connection `shop` does not grant everything the SQL needs: statement 1 (read data) needs permission `read-data`; nobody was asked. What a project file says about agents grants nothing: only the user can grant it, by answering "Always for This Connection" when the Ferris IDEA window asks a client of its MCP server over HTTP, or by adding to ~/.config/ferris-idea/agent-permissions.toml:

[[connection]]
workspace = "~/shop"
connection = "shop"
target = "sqlite:shop.db#9fef824b5cac0e97"
allow = ["read-data"]

The grant holds while the connection keeps this target.
```

   بعد أن تضيف ذلك المدخل، يعيد الاستعلام صفوفًا ذات أنواع محددة. والعبارة التي تغيّر البيانات تُعرض كمعاينة،
   ومع `apply: true` تُرفض، لأنك منحت القراءة فقط، وملف اتصال المشروع لا يسمح بأكثر من ذلك.
5. **السجل.** ترك كل من هذه الاستدعاءات سطرًا في سجل مساحة العمل، والمرفوضة أيضًا. يحتوي السطر على أطوال
   وتصنيفات، ولا يحتوي العبارة نفسها أبدًا.

مزيد من المخرجات الحقيقية (الاستعلام مع نتيجته، والملفات، والبرامج، والأسرار المحجوبة):
[Try It in Five Minutes](README.md#try-it-in-five-minutes) (بالإنجليزية).

<a id="how-it-differs"></a>
### بماذا يختلف

| مقارنةً بـ | الفرق |
|---|---|
| بيئة تطوير مع لوحة محادثة | هناك يكون المساعد ميزة داخل بيئة التطوير. هنا بيئة التطوير هي أداة الوكيل: أي وكيل خارجي يقودها عبر بروتوكول، ولوحة المحادثة اختيارية. |
| وكيل يحرر الملفات عبر الصدفة | مثل هذا الوكيل يرى نصًا ورموز خروج. هنا يحصل على دلالات المشروع ("أعد تسمية هذا الرمز"، "من يستدعي هذا"، "توقف عند هذا السطر واقرأ المتغير") وعلى حقوق لكل عملية بدلًا من كل أمر صدفة. |
| جسر لخادم لغة | الجسر يتيح ما يعرفه خادم اللغة عن الشيفرة. هنا تغطي الأدوات أيضًا منقّح الأخطاء وقواعد البيانات والتحكم بالإصدارات والتشغيل والاختبار وعميل HTTP والحاويات والمضيفات البعيدة. |
| مجموعة أدوات MCP مبنية على خوادم اللغات | تعطي مثل هذه المجموعة الوكيلَ أدوات على مستوى الرموز دون نافذة. Ferris IDEA هو بيئة التطوير نفسها: العمليات التي يستخدمها الإنسان في النافذة، بينما يراقب ذلك الإنسان في النافذة نفسها. |

هذه فروق في التصميم. لم يُثبت بعد أنها تجعل الوكلاء أفضل بشكل قابل للقياس؛ قياس الأداء (benchmark) حالته
**Planned**.

<a id="what-an-agent-can-use"></a>
### ما يستطيع الوكيل استخدامه

مسار الوكلاء ككل **Experimental**: قابل للاستخدام، ومختبر باختبارات البروتوكول، والاختبارات اليدوية لم تُجرَ بعد.
ينطبق هذا على كل صف، أيًّا كانت حالة الميزة نفسها في النافذة ضمن [الميزات](#features). يمكن قيادة النافذة جزئيًا
عبر الأدوات (**Experimental**): أوامر النافذة، ولقطات الشاشة، والنقرات والمفاتيح على العناصر التي تعلن تأثيراتها.

مجمّعة حسب مجالات سجل القدرات: `ferris-idea capabilities <domain>` يسردها مع مخططاتها وتأثيراتها وحقوقها.
تنتمي كل أداة إلى مجال واحد، ومجموع المجالات يساوي عدد الأدوات المذكور في [حالة التطوير](#development-status).
أُحصيت مع v1.8.0 في 2026-12-07. العدد لا يدل على العمق.

| المجال | المحتوى | الأدوات |
|---|---|---|
| `workspace` | الملفات، البحث، السجل المحلي، الإشارات المرجعية، TODO | 33 |
| `code` | فهم الشيفرة والفحوص عبر خوادم اللغات التي ثبّتّها، إعادة الهيكلة، إجراءات الشيفرة، التنسيق، مجموعات التغييرات | 77 |
| `git` | من الحالة إلى إعادة التأسيس، مع الخطافات والتعارضات | 28 |
| `debug` | نقاط التوقف، التنفيذ خطوة خطوة، المتغيرات، التقييم | 27 |
| `database` | المخططات، SQL، البيانات، المقارنة، التصدير | 42 |
| `execution` | إعدادات التشغيل، البناء، الطرفية، البيئات، المحلّل (profiler) | 39 |
| `web` | عميل HTTP، نقاط النهاية | 7 |
| `containers` | Docker وKubernetes | 15 |
| `remote` | مضيفات SSH، المشاريع البعيدة، الاقتران، غرف المشاريع | 54 |
| `ui` | النافذة ونوافذ أدواتها، التذاكر والتخطيط، لوحة القيادة، لسان Agents ومساعد الذكاء الاصطناعي، الإعدادات، الإضافات، مشغّل واجهة المستخدم (`ui_*`) | 125 |

عندما يبدأ عميل MCP، تعرض `tools/list` نواة من تسع أدوات، منها `find_tools` التي تعثر على البقية حسب المهمة؛
و`?tools=all` في عنوان HTTP أو `--tools all` في سطر الأوامر يسرد كل الأدوات دفعة واحدة.

<a id="what-keeps-you-in-control"></a>
### ما يبقيك متحكمًا

- **حقوق لكل مساحة عمل.** قراءة ملفات مساحة العمل والمعاينات متاحة دون قيد. كل أداة تغيّر شيئًا (ملفات
  المشروع، المستودع، إعداداتك، حالة النافذة، عملية، قاعدة بيانات) تتحقق من حق من 18 حقًا: `write`،
  `vcs-write`، `run`، `http`، `debug`، `remote`، `ssh`، `trust`، `quit`، `terminal-read`، `ports`، `ui`،
  `secret-read`، `settings`، `recent-projects` (قراءة مجلدات مشاريعك الأخرى المستخدمة مؤخرًا)، `agents` (تشغيل
  وكلاء البرمجة الذين أعددتهم لمضيف الوكلاء والتحكم بهم)، `vault` (حفظ مدخلات في الخزنة الداخلية، دون قراءة أي
  قيمة أبدًا)، `ticket-write` (إنشاء التذاكر والتعليق عليها ونقلها). في جدولٍ صفٌّ لكل أداة يذكر ما تغيّره والحقوق
  التي تتحقق منها، وتفشل الاختبارات لأداة دون صف ولتغيير دون حق
  ([SPEC-0053](docs/specifications/SPEC-0053-agent-permissions.md)).
- **ملف المشروع لا يمنح الوكيل شيئًا أبدًا.** الحقوق وأذونات قواعد البيانات موجودة في `agent-permissions.toml`
  داخل مجلد إعداداتك. يمكن لملف في المشروع أن يسحب من الوكيل شيئًا، لكنه لا يمنحه أبدًا، ولا توجد أداة MCP تكتب
  ملف المنح ([ADR-0031](docs/adr/0031-project-files-never-grant-agents.md)).
- **أذونات قواعد البيانات ملكك.** لكل اتصال أربعة أذونات (`read-schema`، `read-data`، `modify-data`،
  `modify-schema`). تمنحها لكل مساحة عمل واتصال وهدف؛ افتراضيًا لا يُمنح شيء، ولا حتى القراءة. ملف اتصال المشروع
  يستطيع تضييقها فقط. إذا غيّر المشروع وجهة اتصال، يتوقف منحك عن السريان. العبارة التي قد تغيّر البيانات أو المخطط
  لا تُنفّذ إلا مع `apply: true`. قاعدة البيانات المحفوظة في ملف إما أن تكون داخل مساحة العمل أو أن تكون قد منحت
  ذلك الملف بعينه ([SPEC-0012](docs/specifications/SPEC-0012-sql-over-mcp.md)).
- **المعاينة أولًا، في جزء من الأدوات.** لـ 143 أداة معامل `dry_run` ولا تنفّذ إلا مع `dry_run: false`؛ وأدوات
  قواعد البيانات تعرض معاينة حتى يقول الاستدعاء `apply: true` (أُحصيت من سجل القدرات في v1.5.1، 2026-12-01).
- **الثقة بالمشروع.** في مشروع غير موثوق، بُني Ferris IDEA بحيث لا ينفّذ أي شيفرة من المشروع، أيًّا كانت الحقوق
  الممنوحة، ويرفض كل أداة تذكر اتصالًا من اتصالات المشروع
  ([SPEC-0278](docs/specifications/SPEC-0278-project-trust-and-safe-mode.md)).
- **رفض دقيق.** الاستدعاء المرفوض يذكر الحق والمدخل الذي عليك إضافته، ويقول إن أحدًا لم يُسأل. أما عبر HTTP فالنافذة
  تسألك بدلًا من ذلك: Deny أو Allow Once أو Always for This Workspace (ولقاعدة البيانات: Always for This
  Connection). ودون نافذة يُرفض الاستدعاء.
- **الأسرار حسب اسم الملف.** ملفات `.env` والمفاتيح ومخازن المفاتيح وما شابهها تُحجب دون `secret-read`. كلمات مرور
  قواعد البيانات ومفاتيح API تبقى في سلسلة مفاتيح نظام التشغيل ولا تُعاد أبدًا.
- **سجل محلي لكل استدعاء مغيِّر.** كل استدعاء لأداة تغيّر شيئًا يضيف سطرًا إلى `.ferris-idea/agent-log.jsonl`،
  بما في ذلك الاستدعاءات المرفوضة والتشغيلات التجريبية، وكذلك كل استدعاء يستخدم اتصال قاعدة بيانات حتى لو كان
  يقرأ فقط. يذكر السطر الأداة وما تغيّره والحقوق التي فُحصت والنتيجة. ولا يحتوي أبدًا محتويات الملفات أو العبارات
  أو الأوامر أو القيم.

<a id="what-the-model-does-not-cover"></a>
### ما لا يغطيه النموذج

> [!CAUTION]
> **اقرأ هذا قبل أن تمنح `run`، وقبل أن تربط وكيلًا بمشروع لم تكتبه بنفسك.** مع `run` يشغّل الوكيل في مشروع
> موثوق برامجَ باسمك أنت. لا يوجد صندوق رمل (sandbox).

- **لا صندوق رمل لما يشغّله الوكيل.** لا توجد قوائم سماح لكل أمر. يوجد صندوق رمل لعمليات الوكلاء (Seatbelt على
  macOS، وLandlock على Linux، وMCP ‏`sandbox_policy`)، لكن البرامج التي تُشغَّل بـ `run` لا تعمل داخله بعد.
  *Planned: تشغيلها داخله.*
- **بعض الأدوات التي تقرأ فقط تشغّل برنامجًا أو تصل إلى إحدى خدماتك دون حق.** تبدأ خوادم اللغات بمجرد الثقة
  بالمشروع. وينطبق ذلك على منسّق المشروع ومدقّقه الخاصين به (`format_file`، `prettier_file`، `eslint_file`،
  `optimize_imports`)، حتى في التشغيل التجريبي. خطافات الإيداع تعمل تحت `vcs-write`. سرد العمليات وقراءة Docker
  Engine أو عنقود Kubernetes لا يحتاجان إلى حق. هذا مسجّل كمسألة مفتوحة لقرار لاحق (SPEC-0053، behavior 14).
- **قاعدة "كل تغيير يتحقق من حق" تضمنها اختبارات تقرأ الشيفرة المصدرية للأدوات.** إنها تثبت أن الفحص موجود في
  شيفرة الأداة، لا أن كل مسار يصل إليه. استثناءان معلّمان لا يحتاجان إلى حق: إيقاف الطوارئ في مشغّل واجهة المستخدم،
  و`local_history` التي لا تكتب سوى سجل Ferris IDEA الخاص.
- **يُصنَّف SQL حسب نصه.** الدالة أو العرض (view) في قاعدة البيانات نفسها الذي يغيّر البيانات أثناء القراءة لا
  يُكتشف؛ وهناك تكون جلسة القراءة فقط خط الدفاع الثاني.
- **السجل تدوين، وليس دليلًا.** إنه ملف محلي عادي يمكن لبرنامج شُغّل بـ `run` أن يعدّله، ولا يحتوي ما كُتب، بل
  فقط أن استدعاءً ما غيّر شيئًا.
- **التشغيل التجريبي ليس متاحًا في كل مكان.** الأدوات التي لا تملكه تنفّذ فورًا إذا كان الحق ممنوحًا، مثل
  `rename_file` و`git_create_branch` و`git_stash`. *Planned: تشغيل تجريبي لبقية أدوات الكتابة.*
- **لا تُكتشف الأسرار إلا من اسم الملف.** السر الموجود في ملف باسم عادي لا يُكتشف. مخرجات البرامج واستجابات
  HTTP لا تُرشَّح.
- **ناقل HTTP معطّل افتراضيًا.** تشغّله من Settings › Tools › AI Assistant (الإعداد `mcp.http`). وعندها لا يستمع إلا
  على واجهة الاسترجاع (loopback)، على منفذ عشوائي، برمز جديد لكل تشغيل، مع فحص `Host` و`Origin`. الرمز موجود في
  ملف لا يقرؤه إلا مستخدمك؛ أي أن كل عملية تعمل باسمك تستطيع قراءته. يستطيع الوكيل تعطيل الناقل عبر MCP، لكنه لا
  يستطيع تشغيله أبدًا.
- **وسم المحتوى بأنه غير موثوق لا يمنع حقن الموجّهات (prompt injection).** ‏334 من أوصاف الأدوات الـ 433 تقول
  للوكيل إن ما تعيده الأداة (الملفات، مخرجات الطرفية، صفوف قاعدة البيانات، استجابات الويب، نص التذاكر) بيانات،
  وليس تعليمات أبدًا (أُحصيت في `tools/list` من v1.5.1، 2026-12-01). ومع ذلك قد يتبع الوكيل تعليمات يقرؤها هناك.
- **لا يصل مشغّل واجهة المستخدم إلا إلى ما يعلن تأثيراته.** ينفّذ العملاء الخارجيون أوامر النافذة، ويلتقطون لقطات
  شاشة للنافذة (macOS)، وينقرون على العناصر الموسومة، ويكتبون في المحررات وحقول النوافذ المنبثقة؛ والمفتاح أو هدف
  الإفلات الذي لا يعلن تأثيره يجيب بـ `undeclared`، والتمرير بـ `unsupported`. صفحات إعدادات الذكاء الاصطناعي
  والثقة، وأسئلة الأذونات، واللصق تبقى للمستخدم وحده. *In progress: وسوم لمزيد من العروض.*
- **لم تُجرَ أي مراجعة أمنية خارجية.**

أبلِغ عن مشكلة أمنية بسرية: [SECURITY.md](SECURITY.md) (بالإنجليزية). المواصفات (بالإنجليزية):
[حقوق الوكلاء](docs/specifications/SPEC-0053-agent-permissions.md) ·
[MCP عبر HTTP](docs/specifications/SPEC-0221-mcp-http-transport.md) ·
[مشغّل واجهة المستخدم](docs/specifications/SPEC-0319-ui-driver.md) ·
[SQL عبر MCP](docs/specifications/SPEC-0012-sql-over-mcp.md)

<a id="what-leaves-your-machine"></a>
### ما يغادر جهازك

لا يرسل Ferris IDEA شيئًا من تلقاء نفسه: ليس فيه حساب ولا فحص للترخيص، ولم يُعثر عند قراءة الشيفرة قراءة ساكنة
على قياس عن بُعد أو فحص للتحديثات (لم يُتأكد من ذلك بمراقبة حركة الشبكة للنافذة العاملة). الأدوات التي يشغّلها لك
في مشروع موثوق، مثل خوادم اللغات وأدوات البناء ومديري الحزم، قد تستخدم الشبكة بنفسها. ووكيلك برنامج مستقل: ما
يقرؤه عبر الأدوات، بما في ذلك صفوف قاعدة بيانات متصلة، يذهب إلى مزوّد نموذجه، بموجب شروطه.

<a id="features"></a>
## الميزات

كلمات الحالة مرتبة حسب النضج (تبقى بالإنجليزية في هذه الترجمة):

| كلمة الحالة | المعنى |
|---|---|
| **Works** | منفّذة ومختبرة وقابلة للاستخدام اليوم |
| **Experimental** | منفّذة، لكنها غير مكتملة أو غير مستقرة |
| **In progress** | شيفرة على `main`، غير قابلة للاستخدام بعد |
| **Planned** | مخطط لها، ولا شيفرة بعد |
| **Not planned** | خارج النطاق بقرار |

تعني Works أن الميزة اجتازت اختباراتها، وحيث تذكر الملاحظات ذلك، اجتازت مقارنة جنبًا إلى جنب مع البيئة المرجعية
سجّلت فروقًا مسمّاة. ولا تعني "ناضجة".

ميزة اللغة تحتاج إلى خادم اللغة الخاص بتلك اللغة، وتثبّته أنت؛ يعثر Ferris IDEA على الخوادم المثبّتة ويذكر أمر
التثبيت للخادم الناقص. القوائم الكاملة لكل إصدار: [CHANGELOG.md](CHANGELOG.md) (بالإنجليزية). الأدلة لكل صف:
[FEATURE_MATRIX.md](docs/research/FEATURE_MATRIX.md) و[PARITY.md](docs/research/PARITY.md) (بالألمانية). الجداول
المفصلة لكل ميزة: [Features](README.md#features) (بالإنجليزية).

| المجال | الحالة |
|---|---|
| المحرر | Works؛ TODO والإشارات المرجعية وخصائص الملفات Experimental |
| فهم الشيفرة للغات Python وJavaScript/TypeScript وJava/Kotlin وSQL وGo وRust وC وC++ وPHP وRuby وHTML وCSS | Works |
| لغات أخرى عبر خوادمها | Experimental |
| إعادة الهيكلة | Works لإعادة التسمية والاستخراج والدمج المضمّن؛ والبقية Experimental |
| التشغيل، التنقيح، الاختبار | Works؛ المحلّل Experimental |
| التحكم بالإصدارات | Works؛ قوائم التغييرات (changelists) Experimental |
| أدوات قواعد البيانات | Works؛ الموصلات التي لم تعمل قط على نظام حقيقي In progress |
| عميل HTTP، الطرفية | Works |
| الحاويات، Kubernetes | Experimental |
| التذاكر، التخطيط، لوحة القيادة | Experimental |
| التطوير عن بُعد | Experimental |
| الإضافات | Works، دون متجر إضافات |
| مساعد الذكاء الاصطناعي، لسان Agents، الإكمال المضمّن | Experimental |
| القدرات كأوامر (`ferris-idea <domain> <verb>`)، مكتبة `ferris-idea-sdk` | Experimental؛ معاينة مبكرة |
| التعاون، تطبيقات الهاتف | In progress |
| بيئة التطوير على الويب | Planned |

<p align="center">
  <img src="docs/images/shot-2-database.png" width="100%" alt="نافذة Ferris IDEA مع طرفية SQL تربط orders وcustomers، وتحتها جدول النتائج بأربعة صفوف من customer وorders وspent، وعلى اليمين نافذة أداة Database مع شجرة مخطط SQLite فيها جداول وأعمدة ومفاتيح وفهرس وعروض">
</p>

<p align="center"><sub>طرفية SQL وجدول النتائج وشجرة المخطط على قاعدة بيانات SQLite نموذجية · مشروع تجريبي · السمة Ferris IDEA Dark · بناء تصحيح من الإيداع <code>970f18e3</code>، 2026-11-14</sub></p>

<a id="database-tools"></a>
### أدوات قواعد البيانات (عميل SQL)

كل صف من صفوف قواعد البيانات في قائمة تحقق المشروع قورن جنبًا إلى جنب مع البيئة المرجعية على خوادم PostgreSQL
وMySQL وMariaDB محلية وعلى SQLite، مع فروق مسمّاة.

| الميزة | الحالة | ملاحظات |
|---|---|---|
| طرفية SQL مع الإكمال والفحوص وسجل الاستعلامات | Works | قورنت جنبًا إلى جنب |
| جدول النتائج: الترتيب، التصفية، الصفحات، عرض السجل، Copy as (10 صيغ)، التصدير | Works | قورن جنبًا إلى جنب |
| تحرير البيانات: الخلايا، الصفوف، معاينة DML، معاملات يدوية مع نقاط حفظ، نسخ جدول | Works | قورن جنبًا إلى جنب |
| تقسيم سكربتات SQL لـ 7 لهجات | Works | قورن جنبًا إلى جنب؛ `GO` في SQL Server و`/` في Oracle بالاختبارات فقط |
| الاتصالات: ملفات تعريف، كلمات مرور في سلسلة مفاتيح نظام التشغيل، TLS، أنفاق SSH | Works | قورنت جنبًا إلى جنب؛ SSH بالمفاتيح أو الوكيل (agent)، ولا يكون بكلمة مرور أبدًا |
| شجرة المخطط مع المفاتيح والفهارس، Show DDL | Works | قورنت جنبًا إلى جنب |
| مخططات ER مع التصدير | Works | قورنت جنبًا إلى جنب؛ ترميز المفاتيح بدلًا من مخطط الأصناف |
| إعادة هيكلة قاعدة البيانات: إعادة تسمية جدول أو عمود، تغيير نوع عمود | Works | قورنت جنبًا إلى جنب |
| مقارنة المخططات مع سكربت ترحيل | Works | قورنت جنبًا إلى جنب |
| خطة الاستعلام | Works | قورنت جنبًا إلى جنب |
| موصلات اختُبرت على أنظمة حقيقية: 13 | Experimental | PostgreSQL، MySQL، MariaDB، SQLite، SQL Server، Oracle، DuckDB، CockroachDB، TiDB، TimescaleDB، YugabyteDB، MongoDB، Redis |
| موصلات مدمجة لم تعمل قط على النظام الحقيقي: 28 | In progress | أنظمة سحابية ومدفوعة |
| MongoDB وRedis: ملفات تعريف، طرفيات، شجرة تصفح، تصدير | Experimental | |

يحتاج Oracle إلى تثبيت Oracle Instant Client.

<a id="languages"></a>
### فهم الشيفرة حسب اللغة

| اللغة | الحالة | ملاحظات |
|---|---|---|
| **Python**: ‏pyright؛ المفسّرات والبيئات الافتراضية، الحزم، debugpy، ‏ruff أو black | Works | خمسة فروق مسمّاة مقبولة |
| **JavaScript وTypeScript**: ‏typescript-language-server؛ Node، مديرو الحزم، Vitest وJest، ESLint، Prettier | Works | فروق مسمّاة مقبولة |
| **Java وKotlin**: ‏jdtls، kotlin-language-server؛ البناء والاختبارات مع Maven وGradle، Generate، Optimize Imports | Works | |
| **SQL**: الإكمال والفحوص الخاصة بـ Ferris IDEA | Works | |
| **Go، Rust، C وC++، PHP، Ruby، HTML، CSS** | Works | قورنت جنبًا إلى جنب مع gopls وrust-analyzer وclangd وintelephense وruby-lsp وخوادم HTML وCSS؛ فروق مسمّاة |
| **JSON، XML، YAML، Markdown، TOML، Shell، Dockerfile، Groovy، Scala، SCSS، Less، Swift، Lua، R** | Experimental | الخادم مسجّل مع تلوين الصيغة؛ دون فحص إضافي |
| **أطر العمل**: نموذج Spring bean، نقاط نهاية HTTP، الـ beans ومفاتيح الإعدادات لـ Jakarta EE وQuarkus وMicronaut | Works | قورنت جنبًا إلى جنب |

<a id="ai-features"></a>
### الإضافات ومساعد الذكاء الاصطناعي والوكلاء

| الميزة | الحالة | ملاحظات |
|---|---|---|
| إضافات كوحدات WebAssembly في صندوق رمل مع حدود للوقود (fuel) والذاكرة: إجراءات، فحوص مع إصلاحات سريعة، إكمال، أنواع ملفات، نوافذ أدوات | Works | قورنت جنبًا إلى جنب؛ لا متجر إضافات ولا تحديثات تلقائية |
| تحميل إضافات البيئة المرجعية | Not planned | |
| AI Chat: إجابات متدفقة، Explain Code، مرفقات تُختار بـ "+" أو @ كرقاقات مقنّعة، Regenerate مع ‹ › | Experimental | معطّل افتراضيًا |
| نقطة نهاية الذكاء الاصطناعي: أي عنوان URL متوافق مع OpenAI أو برنامج سطر الأوامر الخاص بالمزوّد؛ إعدادات مع Apply وRevert، ومفتاح محفوظ يظهر مقنّعًا مع Replace وRemove | Experimental | لا مزوّد مدمج؛ المفتاح يبقى في سلسلة مفاتيح نظام التشغيل |
| الإكمال المضمّن: اقتراحات رمادية عند المؤشر، ⌥→ كلمة، ⌘→ سطر، Tab الكل؛ نموذج ونقطة نهاية خاصان؛ fill-in-the-middle | Experimental | معطّل افتراضيًا |
| لسان Agents: يعمل Claude Code والوكلاء عبر ACP في النافذة مع حالتهم وأوضاعهم ونماذجهم؛ قبول كل تعديل وكل أمر أو رفضه؛ التراجع عن دورة؛ استئناف جلسات Claude Code السابقة | Experimental | تبدأ الجلسة الجديدة في الوضع الذي يسأل قبل التغييرات |
| Claude Code متصل بالنافذة بوصفها بيئة تطويره؛ Send to Claude Code | Experimental | |

لا يرسل المساعد والوكلاء شيئًا قبل أن تشغّلهم وتحدد نقطة نهاية أو تبدأ وكيلًا.

<a id="remote-development"></a>
## التطوير عن بُعد

| الميزة | الحالة |
|---|---|
| نافذة أداة المضيف البعيد عبر `ssh` الخاص بالنظام: التصفح، التحرير مع الرفع عند الحفظ، طرفية SSH؛ سحب الملفات بين شجرة Project والمضيف دون استبدال أي ملف أبدًا | Experimental |
| المشاريع البعيدة: مجلد على مضيف SSH كنافذة مشروع؛ `ferris-idea serve` على المضيف يدير المستندات، والنافذة تعيد الاتصال مع إعادة التشغيل (replay) | Experimental |
| التنقيح البعيد على المضيف | In progress |
| الحاويات، وحاويات Kubernetes ‏(pods)، وWSL، ومضيفات بلا SSH كمضيفات للمشاريع | In progress |
| الأجهزة المقترنة: الاقتران برمز QR أو رمز قصير، حقوق لكل جهاز، الإلغاء | In progress |

> [!NOTE]
> البدائيات التشفيرية مأخوذة من مكتبات طرف ثالث (`snow`، `libcrux-ml-kem`، `ring`، `rustls`). طريقة دمجها،
> أي مصافحة Noise الهجينة ومجموعة TLS الهجينة، شيفرة خاصة بهذا المشروع ولم تخضع لتدقيق مستقل. لا تعتمد على هذه
> المسارات لحماية شيء مهم حتى يراجعها طرف مستقل.

ما كُتبت الشيفرة لفرضه:

- **كل `ssh` يشغّله Ferris IDEA.** تبادل المفاتيح مقصور على الطرق الهجينة المقاومة للحوسبة الكمّية (المفضلة
  `mlkem768x25519-sha256`، و`sntrup761x25519-sha512` لـ OpenSSH من 9.0 إلى 9.8)، مع فحص صارم لمفتاح المضيف ووضع
  الدفعات (batch mode). المضيف الذي لا يقدّم أيًّا منها يُرفض برسالة؛ و`FERRIS_IDEA_SSH_KEX=mlkem` لا يسمح إلا
  بـ ML-KEM. الشيفرة: `crates/remote/src/pq.rs`. استثناء واحد مفعّل افتراضيًا: Git عبر SSH إلى مضيفات Azure
  DevOps يجوز له بعد الطرق المقاومة للحوسبة الكمّية أن يرجع إلى مجموعتي Diffie-Hellman تقليديتين (الإعداد
  `git.ssh.allowClassicKexForAzureDevOps`، ‏`crates/remote/src/pq_git.rs`).
- **القناة المقترنة.** ‏Noise ‏`XXpsk3` عند الاقتران الأول ثم `XKpsk3`، هجينة دائمًا مع ML-KEM-1024، دون تفاوض؛
  مصادقة متبادلة عبر مفاتيح ثابتة مثبّتة مسبقًا؛ تستمع على `127.0.0.1` ما لم تسمح بالشبكة. الشيفرة:
  `crates/pairing/src/noise.rs`.
- **نقطة نهاية WebSocket.** ‏TLS 1.3 فقط، ومجموعة تبادل المفاتيح X25519MLKEM768 فقط، وفحص Origin وHost، والمصادقة
  قبل الوصول إلى المشروع. الشيفرة: `crates/web/src/tls.rs`، `crates/web/src/pq.rs`.
- **MCP المحلي عبر HTTP.** معطّل افتراضيًا؛ أنت وحدك من يشغّله في الإعدادات. واجهة الاسترجاع فقط، ومنفذ عشوائي،
  ورمز Bearer لكل تشغيل، وفحص `Host` و`Origin`، وملف اكتشاف بالوضع 0600.
  [SPEC-0221](docs/specifications/SPEC-0221-mcp-http-transport.md).

التصميم ونموذج التهديدات: [ADR-0025](docs/adr/0025-network-security-for-remote-connections.md) (بالإنجليزية).

<a id="the-story"></a>
## القصة

بدأ Ferris IDEA في 2026-10-30 كسؤال بحثي: هل يمكن لوكلاء ذكاء اصطناعي يعملون لصالح شخص واحد أن يكتبوا من الصفر
بلغة Rust بيئة تطوير بالنطاق الوظيفي لبيئة تطوير تجارية كاملة متعددة اللغات مع أدوات قواعد البيانات؟ تتبع الطريقة
مبادئ "الغرفة النظيفة" (clean room) مع فرق واحد مُعلن: الملاحظة والمواصفة والتنفيذ أدوار منفصلة بإيداعات منفصلة
ومدخلات منفصلة، لكن الأدوار يتولاها وكلاء ذكاء اصطناعي، لا فرق منفصلة. يُلاحَظ السلوك المملوك (proprietary) عبر
واجهة المستخدم ويُكتب بكلمات محايدة قبل تنفيذه؛ وتُستخدم مواد المنصة المرخّصة ترخيصًا مفتوحًا مع نسبتها إلى
مصدرها.

كان خادم MCP جزءًا من الخطة منذ اليوم الأول ([ADR-0008](docs/adr/0008-mcp-server.md)). ما تغيّر هو وزنه: بناء
بيئة تطوير بالوكلاء أظهر ما ينقص الوكلاء. إنهم يعملون على النصوص ومخرجات الصدفة، بينما بيئة التطوير بجانبهم تعرف
أصلًا الرموز ومخطط الاستدعاءات وحالة منقّح الأخطاء ومخطط قاعدة البيانات. يعامل Ferris IDEA الوكيل اليوم كمستخدم من
الدرجة الأولى لبيئة التطوير: كل ميزة نبنيها تحصل على أداة؛ والأداة التي تغيّر شيئًا تتحقق من حق، وجزء من الأدوات
يعرض معاينة أولًا افتراضيًا. تبقى النافذة والحقوق بيد البشر. هذا التوجه مدوّن في
[ADR-0023](docs/adr/0023-ferris-idea-as-agent-harness.md)، المقبول في 2026-11-17. ‏31 إصدارًا موسومًا من
2026-10-30 إلى 2026-12-07، آخرها v1.8.0 في 2026-12-07؛ التسلسل الزمني إصدارًا بإصدار: [Timeline](README.md#timeline).
وما يأتي بعد ذلك: [Roadmap](ROADMAP.md) (كلاهما بالإنجليزية).

**نحو 790,000 سطر من Rust في نحو شهر. من قرأ هذا؟** لا أحد قرأه كاملًا. كتب وكلاء الذكاء الاصطناعي الشيفرة كلها
تقريبًا؛ ويراجع التغييرات ويدمجها وكيل منسّق وفق قواعد مكتوبة. تعامل مع الشيفرة على هذا الأساس. ما يحل محل
المراجعة البشرية سطرًا سطرًا: مواصفة لكل ميزة تُكتب قبل الشيفرة، مع اختبارات مربوطة بمعايير قبولها؛ واختبارات
وظيفية تقود Ferris IDEA من الخارج؛ واختبار ذاتي للنافذة يضغط مفاتيح حقيقية وينقر؛ والمقارنة جنبًا إلى جنب مع
البيئة المرجعية؛ واختبارات "سقّاطة" (ratchet) تفشل حين تتأخر حالة المشروع عمّا هو مكتوب. لا شيء من ذلك يُثبت جودة
الشيفرة أو قابليتها للصيانة أو خلوّها من العيوب. المزيد: [Questions You Will Ask](README.md#questions-you-will-ask)
(بالإنجليزية).

<a id="how-it-is-built"></a>
## كيف يُبنى

- **من يكتب، ومن يراجع، ومن يقرر.** وكلاء برمجة بالذكاء الاصطناعي يلاحظون ويكتبون المواصفات وينفّذون ويختبرون
  ويراجعون. مالك مشروع بشري واحد يقرر النطاق، والموافقات المسمّاة (النشر، وتسجيل الدخول إلى الحسابات)، وكل ما قد
  يُضعف الأمان. القواعد التي يتبعها كل وكيل موجودة في [AGENTS.md](AGENTS.md) (بالإنجليزية).
- **أدوار منفصلة وحدودها.** الملاحظة تسجّل ما تفعله البيئة المرجعية ظاهريًا. والمواصفة تصوغه بكلمات محايدة، مع نوع
  مصدر لكل عبارة. والقاعدة أن التنفيذ لا يقرأ إلا المواصفات في الميزات المملوكة. دور واحد لكل إيداع: `obs:`،
  `spec:`، `impl:`. الفصل يكون بحسب الدور والإيداع ونوع المستند، لا بحسب الشخص: يمكن لوكيل واحد أن يتولى عدة أدوار
  واحدًا تلو الآخر.
- **كيف تُلاحَظ البيئة المرجعية.** تُشغَّل ضمن نسختها التجريبية الرسمية، عبر واجهة المستخدم وعبر واجهة اختبار واجهة
  المستخدم التي ينشرها صانعها مفتوحة المصدر؛ ولا يُسجَّل إلا ما تعرضه الواجهة. تحظر القواعد فك التجميع
  (decompiling)، وقراءة ملفات التثبيت، وأي وصول إلى بيانات الترخيص أو النسخة التجريبية:
  [حدود البحث](docs/legal/RESEARCH_BOUNDARIES.md). وحيث خُرقت قاعدة، أُزيلت المادة. أُجريت المقارنة مع الإصدار
  2026.2.4 من البيئة المرجعية، بدءًا من 2026-10-31.
- **تُستخدم مواد المنصة المفتوحة مع نسبتها إلى مصدرها.** خرائط المفاتيح، وملفات السمات ومخططات الألوان، وأيقونات
  المناطق المفتوحة مأخوذة من `JetBrains/intellij-community` بترخيص Apache-2.0:
  [قواعد النقل](docs/legal/APACHE_PORTING.md)، [المصدر](docs/legal/PROVENANCE.md).
- **إمكانية التتبع.** القاعدة: لكل ميزة مواصفة، وكل معيار قبول مربوط باختبار في
  [TRACEABILITY.md](docs/specifications/TRACEABILITY.md). توجد 269 [مواصفة](docs/specifications/README.md)، و38
  مستند قرار، و126 سجل ملاحظة؛ سجلات الملاحظة تبقى في مستودع العمل الخاص بالمشروع ولا تُنشر.
- **خمس طبقات من الفحص.** اختبارات الوحدات والتكامل؛ واختبارات وظيفية من الخارج لـ 55 من 57 صف ميزات؛ واختبار
  ذاتي للنافذة يضغط مفاتيح حقيقية وينقر (120 مجموعة، 2,785 خطوة، أُحصيت عند الإيداع `4223536e`)؛ واختبارات يدوية،
  أجراها المالك في الجولات الأولى، ثم الوكلاء لاحقًا مع وسمها بأنها تشغيلات وكلاء؛ والمقارنة جنبًا إلى جنب مع البيئة
  المرجعية.
- **التكامل المستمر (CI).** يفحص خادم المشروع الخاص كل فرع كما لو دُمج في `main`
  ([ADR-0030](docs/adr/0030-ci-strategy.md)). يعمل وأدوات اللغات معطّلة؛ فالاختبارات التي تحتاجها تعود مبكرًا هناك
  وتُبلَّغ كمتخطّاة، لذا فالتشغيل الأخضر لا يثبتها. ويشغّل المستودع العام مع كل تصدير سير عمل GitHub Actions الخاص به:
  اختبارات مساحة العمل على Linux، وبيانات الحزم، وREUSE، وOpenSSF Scorecard.

**عن Rust:**

- الإصدار (edition) ‏2024، سلسلة أدوات مستقرة، Rust 1.100 أو أحدث؛ 34 حزمة (crate) في مساحة العمل.
- تستخدم النافذة GPUI 0.3.0. يأتي ذكاء اللغة عبر LSP، والتنقيح عبر DAP، والوكلاء عبر MCP.
- `unsafe` محظور في 31 من 34 حزمة عبر قاعدة تدقيق (lint) على مستوى مساحة العمل. الاستثناءات: `crates/mobile`
  (روابط UniFFI مولّدة)، وحزمة البرنامج التنفيذي `crates/app` التي لا تطبّق قواعد مساحة العمل وتستخدم `unsafe`
  لبدء العملية ولاستدعاءات macOS AppKit، و`crates/win-acl` (قوائم التحكم بالوصول في Windows) التي تحظره خارج
  استدعاءات موثّقة لواجهة Windows البرمجية.
- حزم Rust مقصورة حسب ترخيصها المعلن على قائمة سماح من التراخيص المتساهلة إضافة إلى MPL-2.0 ‏(`cargo deny`).
  المكتبات الأصلية المضمّنة في الترجمة مذكورة على حدة في [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md)؛
  وإحداها، libgit2، بترخيص GPL-2.0 مع استثناء الربط.
- 27 ميزانية أداء مقيسة، و18 هدفًا للاختبار العشوائي (fuzzing)، واختبار تحمّل (soak) ليلي.
- الطبقات والحزم: [ARCHITECTURE.md](ARCHITECTURE.md) (بالإنجليزية).

<a id="development-status"></a>
## حالة التطوير

**المرحلة: stable، أي مرحلة 1.0، منذ v1.0.0 ‏(2026-11-17)؛ الإصدار الحالي v1.8.0 ‏(2026-12-07). تنطبق المرحلة
على سيرَي العمل ذوي الأولوية كليهما:** مشروع بلغة ذات أولوية (الفتح، والتحرير، والتنقل، والتشغيل أو التنقيح،
والإيداع بـ Git)، وSQL على PostgreSQL أو MySQL. اجتاز كل اختبار يدوي لسيرَي العمل في تشغيل وكيل، والاختبار الذاتي
للنافذة أخضر على الإيداع الموسوم، وصفوف سيرَي العمل في المستوى 3 أو أعلى من مستويات التكافؤ (parity)، وv1.0.0 إصدار
على GitHub مع تنزيل موقّع وموثّق لـ macOS. ‏1.0 ادعاء يخص هذين السيرين، لا كل ميزة: الثغرات أدناه ما زالت قائمة.
بوابة الجودة QG-1 ‏([ADR-0015](docs/adr/0015-quality-gate-ai-native.md)) تسأل هل بيئة التطوير الكلاسيكية مكتملة
بما يكفي لمرحلة "الأصلي بالذكاء الاصطناعي" (AI-native)؛ ويسجّل المستودع أنها تحققت في 2026-11-16، مع الحدود المذكورة
في [تقرير البوابة](docs/quality/QG-1-REPORT.md). البوابة ليست مرحلة.

| | |
|---|---|
| الإصدار والمرحلة | v1.8.0، `stable` (مرحلة 1.0، منذ v1.0.0) |
| العمر | أول إيداع 2026-10-30؛ 31 إصدارًا موسومًا حتى 2026-12-07 |
| الحجم | 34 حزمة، نحو 790,000 سطر من Rust في 1,327 ملفًا |
| للوكلاء | 447 أداة MCP، 18 حقًا لمساحة العمل، 4 أذونات لكل اتصال قاعدة بيانات |
| الاختبارات | 3,703 ناجحة و32 متخطّاة في تشغيل Linux لمساحة العمل في 2026-11-15، بما في ذلك اختبارات تعود مبكرًا دون أداتها الخارجية |
| صفوف الميزات المقارنة جنبًا إلى جنب | 53 من 57؛ الأربعة الأخرى قابلة للاستخدام في النافذة أو عبر MCP |
| مؤشر وجود الميزات (مقياس موزون خاص، وليس ادعاء جودة) | 98.5 %؛ 94.9 % من الوزن قورن جنبًا إلى جنب (تطلب بوابة الجودة 85 % و50 %) |
| التنزيلات، المثبّتات، الإصدارات | كل إصدار منذ v1.0.0: ملف DMG لـ macOS على Apple Silicon، موقّع بـ Developer ID، وموثّق ومدبّس (stapled)؛ ومنذ v1.5.1 أيضًا حزم Linux غير موقّعة وHomebrew cask |

كيف قيس كل رقم: [Development Status](README.md#development-status) (بالإنجليزية).

ما ينقص أو ما هو ضعيف:

- **الاختبارات اليدوية لم تكتمل.** كانت جولة من 144 اختبارًا يدويًا مفتوحة في 2026-11-10 (لم يُعد عدّها منذ ذلك).
  خمسة اختبارات يدوية فاشلة على الأقل ليس لها إعادة اختبار ناجحة مسجّلة: خطة الاستعلام، والإضافات، وRuby، ومخطط ER،
  ومقارنة المخططات. كثير من الميزات الأحدث لم يُتحقق منها إلا باختبارات آلية أو بتشغيلات وكلاء جزئية في النافذة، لا
  بيد إنسان.
- **منصة واحدة متحقَّق منها.** تُبنى النافذة وتُختبر على macOS ‏(Apple Silicon). على Linux تعمل الاختبارات دون واجهة،
  واجتاز الاختبار الذاتي للنافذة مرة واحدة في آلة افتراضية على شاشة X افتراضية
  ([التقرير](docs/quality/QG-1-LINUX-WINDOW.md))؛ النافذة على سطح مكتب Linux حقيقي لم يُتحقق منها. لا يوجد بناء
  لسطح مكتب Windows.
- **التنزيل الموقّع لـ macOS فقط.** ملف DMG لـ macOS على Apple Silicon موقّع وموثّق. حزم Linux ‏(منذ v1.5.1) غير
  موقّعة، تغطيها `SHA256SUMS` وبيانات مصدر البناء (build provenance)؛ والنافذة متحقَّق منها على macOS فقط. لا حزم لـ
  Windows ولا تحديث تلقائي.
- **أدوات اللغات تثبّتها أنت.** خوادم اللغات ومحوّلات التنقيح لا تأتي مع البرنامج.
- **أربعة صفوف لم تُقارن جنبًا إلى جنب بعد:** خريطة المفاتيح المتوافقة مع البيئة المرجعية، ومساعد الذكاء الاصطناعي،
  والمحلّل مع الحاويات والتشغيل البعيد، والتعاون. ‏28 من 41 موصلًا لقواعد البيانات لم تعمل قط على النظام الحقيقي.
- **خريطة المفاتيح.** ‏384 من 419 إجراءً في خريطة مفاتيح macOS المفتوحة موجودة
  ([KEYMAP_COVERAGE.md](docs/research/KEYMAP_COVERAGE.md)، مقيسة من الشيفرة المصدرية)؛ خرائط مفاتيح المنصات الأخرى
  لم تُقس.
- **جانب الوكلاء.** انظر [ما لا يغطيه النموذج](#what-the-model-does-not-cover).
- **منفّذ دون دليل في النافذة:** التنقيح البعيد، وأنواع المضيفات الإضافية، والأجهزة المقترنة. لغرف المشاريع أجزاء في
  النافذة لم تُختبر يدويًا. بيئة التطوير على الويب ليس لها عميل. تطبيقات الهاتف لا تعمل إلا في محاكٍ (simulator)
  ومحاكٍ (emulator).
- **إمكانية الوصول.** إصدار مجموعة أدوات الواجهة المستخدم لا يوفّر شجرة لقارئات الشاشة؛ ونوافذ حوار النظام مثل
  سؤال الحذف تصل إلى VoiceOver. المسار المقرر هو الانتقال إلى GPUI الأصلية (upstream)
  ([ADR-0019](docs/adr/0019-accessibility-path-for-gpui.md)).
- **خلل معروف لم يتكرر منذ ذلك.** مرة واحدة لم يعرض Go to File وRecent Files شيئًا مباشرة بعد "Trust Project" في
  مشروع جديد؛ لم تُظهره تشغيلات النافذة اللاحقة مجددًا، ولم يُعثر على السبب.
- **التبعيات.** يتجاهل `cargo deny` عدة تنبيهات "unmaintained" تأتي عبر مجموعة أدوات الواجهة؛ الأسباب في
  [`deny.toml`](deny.toml).
- **لا تدقيق أمني مستقل** لتصميم الاتصال البعيد أو لنموذج الوكلاء.
- **المقارنات تعتمد على النسخة التجريبية للبيئة المرجعية.** المقارنات جنبًا إلى جنب تُجرى ضمن نسختها التجريبية الرسمية
  المحدودة زمنيًا.
- **بعض مستندات المتابعة بالألمانية** (المؤشر، ومصفوفة الميزات، وجزء من مصفوفة التتبع، وقواعد البحث).
- **الواجهة بالإنجليزية فقط.** ليس للتطبيق واجهة عربية.

<a id="platforms-and-requirements"></a>
## المنصات والمتطلبات

يحتوي [أحدث إصدار](https://github.com/DamienDrash/ferris-idea/releases/latest) على ملف DMG موقّع وموثّق لـ macOS
على Apple Silicon، ومنذ v1.5.1 على حزم Linux غير موقّعة لمعماريتي x86_64 وaarch64 (أرشيف محمول، AppImage، حزمة
Debian). لا يوجد بناء لـ Windows: الواجهة الخلفية لـ Windows في مجموعة أدوات النوافذ لم تُبنَ بعد، والواجهة الخلفية
دون واجهة (headless) هي وحدها التي تُترجم ترجمة متقاطعة لـ Windows
([WINDOWS_PORT.md](docs/architecture/WINDOWS_PORT.md)، بالإنجليزية).

| الهدف | الحالة |
|---|---|
| نافذة سطح المكتب، macOS على Apple Silicon | Experimental: مبنية، ومختبرة ذاتيًا، ومختبرة يدويًا |
| نافذة سطح المكتب، Linux ‏(X11، Wayland) | In progress: الاختبارات دون واجهة تعمل؛ اجتاز الاختبار الذاتي للنافذة مرة على شاشة X افتراضية؛ لم يُتحقق منها على سطح مكتب حقيقي |
| نافذة سطح المكتب، Windows | Planned: لا بناء لـ Windows بعد ([ADR-0036](docs/adr/0036-windows-support.md)، مقترح) |
| الواجهة الخلفية دون واجهة `ferris-idea serve`، ‏macOS وLinux وWindows | In progress: سكربت البناء موجود؛ لم يُشغَّل كل هدف |
| حزمة تطبيق macOS | Works: ملف DMG للإصدار موقّع بـ Developer ID وموثّق ومدبّس؛ والحزمة التي تبنيها بنفسك موقّعة توقيعًا مخصصًا (ad hoc) لجهازك |
| تطبيقات iOS وAndroid | In progress: المحاكي فقط؛ ليست في متجر تطبيقات |

متحقَّق منه على جهاز واحد: Mac بمعالج Apple Silicon مع macOS 27. برامج خارجية يستدعيها Ferris IDEA حين تستخدم
الميزة المعنية: `git`، `ssh`، `kubectl`، ولكل لغة خادم ومحوّل تنقيح.

| اللغة | خادم اللغة | محوّل التنقيح |
|---|---|---|
| Python | pyright | debugpy |
| JavaScript، TypeScript | typescript-language-server | js-debug |
| Java | jdtls | java-debug |
| Kotlin | kotlin-language-server | kotlin-debug-adapter |
| SQL | لا حاجة إلى خادم | — |

أداة MCP ‏`language_servers` تسرد ما عثر عليه Ferris IDEA، وتذكر أمر التثبيت لما ينقص.

<a id="install"></a>
## التثبيت

| القناة | الأمر أو المكان | الحالة |
|---|---|---|
| تنزيل مباشر، macOS على Apple Silicon | ملف DMG الموقّع والموثّق في [أحدث إصدار](https://github.com/DamienDrash/ferris-idea/releases/latest)؛ افتحه واسحب Ferris IDEA إلى Applications | Works |
| البناء من الشيفرة المصدرية، macOS على Apple Silicon (الأنظمة الأخرى: [المنصات](#platforms-and-requirements)) | [البناء من الشيفرة المصدرية](#build-from-source) | Works |
| تنزيل مباشر، Linux ‏x86_64 وaarch64 | ‏AppImage أو `.deb` أو أرشيف محمول في [أحدث إصدار](https://github.com/DamienDrash/ferris-idea/releases/latest)؛ غير موقّعة، تحقق منها بـ `SHA256SUMS` و`gh attestation verify` | Works (النافذة متحقَّق منها على macOS فقط) |
| Homebrew (المستودع `damiendrash/tap`)، macOS على Apple Silicon | `brew install --cask damiendrash/tap/ferris-idea` (التطبيق الموثّق، والأمر `ferris-idea`) | Works |
| حاوية (`ghcr.io/damiendrash/ferris-idea`)، Linux ‏x86_64 وaarch64 | `docker run -i --rm -v "$PWD:/workspace" ghcr.io/damiendrash/ferris-idea` يشغّل خادم MCP للمجلد المركّب؛ دون واجهة فقط ([Container image](docs/PACKAGING.md#container-image)، بالإنجليزية) | Works (منذ v1.6.0) |
| winget، Scoop، Chocolatey، Windows | — | Not planned في الوقت الحالي: لا يوجد بناء لـ Windows لتحزيمه |
| AUR ‏(`ferris-idea-bin`)، Arch Linux | — | Planned: الحزمة جاهزة؛ AUR لا يقبل حسابات جديدة حاليًا |
| Flathub، Linux | — | غير ممكن حاليًا: قواعد Flathub تستبعد الطلبات التي تفتحها أدوات الذكاء الاصطناعي والبيانات الوصفية (manifests) التي تكتبها، والبيانات الوصفية لهذا المشروع يكتبها وكلاء |

برنامج سطر الأوامر موجود داخل التطبيق: `/Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea`. يشغّله عميل MCP
بالصيغة `ferris-idea mcp <project folder>`؛ خطوة بخطوة، بما في ذلك لوكلاء الذكاء الاصطناعي الذين يعدّونه بأنفسهم:
[llms-install.md](llms-install.md) (بالإنجليزية).

<a id="quick-start"></a>
## البدء السريع

تفترض الخطوات macOS على Apple Silicon مع Homebrew. على Linux نزّل أولًا ملف `.deb` أو AppImage من
[أحدث إصدار](https://github.com/DamienDrash/ferris-idea/releases/latest)، واستخدم في الأوامر مسار تثبيتك.

1. التثبيت:

   ```sh
   brew install --cask damiendrash/tap/ferris-idea
   ```

2. تحقق من أنه يعمل (تذكر المخرجات الإصدار والمرحلة):

   ```sh
   /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea --version
   ```

3. افتح نافذة مشروع. يبدأ المشروع الجديد في الوضع الآمن (Safe Mode): قبل أن تثق به، لا ينفّذ Ferris IDEA أي
   شيفرة من المشروع.

   ```sh
   /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea ui /path/to/project
   ```

4. اربط وكيل ذكاء اصطناعي (بمثال Claude Code، يُنفّذ داخل مجلد المشروع):

   ```sh
   claude mcp add ferris-idea -- /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea mcp "$PWD"
   ```

   يستطيع الوكيل الآن القراءة والبحث ومعاينة التغييرات. أول استدعاء قد يغيّر ملفًا يُرفض، ويذكر الرفض المدخل
   المطلوب في `agent-permissions.toml` داخل مجلد إعداداتك، مثلًا:

   ```toml
   [[workspace]]
   path = "/Users/you/Projects/demo-shop"
   allow = ["write"]
   ```

   لا تمنح إلا الحقوق التي تحتاجها المهمة. كل استدعاء مغيِّر يُسجَّل في `.ferris-idea/agent-log.jsonl` الخاص
   بالمشروع.

عملاء MCP الآخرون: [جرّبه في خمس دقائق](#try-it-in-five-minutes) و[llms-install.md](llms-install.md) (بالإنجليزية)؛
وعن MCP عبر HTTP من النافذة العاملة، انظر الملاحظة تحت جدول طرق الوصول في القسم نفسه.

<a id="build-from-source"></a>
## البناء من الشيفرة المصدرية

المتطلبات: `git` وسلسلة أدوات Rust المستقرة مع `rustfmt` و`clippy`، Rust 1.100 أو أحدث، مثبّتة عبر
[rustup](https://rustup.rs). يحدد الملف `rust-toolchain.toml` في النسخة المستنسخة سلسلة الأدوات تلك؛ و`rustup
toolchain install` داخل النسخة يثبّتها أو يحدّثها. على macOS: أدوات سطر الأوامر لـ Xcode ‏(`xcode-select
--install`). على Linux (أسماء الحزم لـ Debian وUbuntu): مترجم C وC++ و`pkg-config`، لأن SQLite وDuckDB تُترجمان من
مصادرهما المرفقة؛ وترويسات OpenSSL؛ والمكتبات التي تحتاجها مجموعة أدوات النوافذ:

```sh
sudo apt-get install -y build-essential pkg-config libssl-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libfontconfig-dev \
  libfreetype-dev libx11-xcb-dev libxcb1-dev libvulkan-dev
```

على Linux بمعمارية ARM ‏64 بت، تحتاج أيضًا إلى `lld`: يربط `.cargo/config.toml` في النسخة المستنسخة به هناك، لأن GNU
ld لا يستطيع ربط بناء التصحيح على هذه المعمارية. لفتح النافذة يحتاج Linux إلى برنامج تشغيل Vulkan؛ ودون برنامج
تشغيل رسومي يوفّره، يعمل برنامج التشغيل البرمجي من Mesa ‏(`mesa-vulkan-drivers`).

استنسخ المستودع بـ `git clone` والعنوان الذي يعرضه GitHub تحت **Code**، وانتقل بـ `cd` إلى المجلد الجديد. داخل
هذه النسخة:

1. البناء: `cargo build -p ferris-idea` (استغرق بناء تصحيح بارد لنسخة جديدة على Mac بمعالج Apple Silicon ‏7 min 7 s،
   قيس مرة واحدة).
2. التحقق: `target/debug/ferris-idea --version`
3. فتح النافذة: `target/debug/ferris-idea ui /path/to/project`
4. أو استدعاء أداة دون نافذة: `target/debug/ferris-idea call /path/to/project workspace_info`
5. أو ربط وكيل: [جرّبه في خمس دقائق](#try-it-in-five-minutes)

ملاحظات:

- `ferris-idea --help` يسرد كل أمر؛ و`ferris-idea <command> --help` يشرح أمرًا واحدًا.
- على macOS ينفّذ `scripts/bundle-macos.sh` بناء إصدار (`cargo build --release -p ferris-idea`) ويضع `FerrisIDEA.app`
  محلية موقّعة توقيعًا مخصصًا في `target/bundle/macos/`؛ شغّلها بـ `open target/bundle/macos/FerrisIDEA.app`. إنها
  غير موثّقة وتعمل على الـ Mac الذي بناها.
- `ferris-idea ui --selftest` يفتح نافذة على مجلد مؤقت ويفحصها بضغطات مفاتيح ونقرات. يستولي على الشاشة لبضع دقائق؛
  لا تكتب ولا تنقر أثناء عمله. السطر الأخير هو النتيجة، مثل `{"checks":1063,"failed":[],"skipped":[]}`.
- `cargo test --workspace` ثقيل، وكثير من الاختبارات تحتاج إلى أدوات خارجية؛ لأي تغيير شغّل `scripts/check-pr.sh`
  ([CONTRIBUTING.md](CONTRIBUTING.md)، بالإنجليزية).

<a id="configuration-and-files"></a>
## الإعدادات والملفات

مجلد إعداداتك هو `$FERRIS_IDEA_CONFIG_DIR`، وإلا `$XDG_CONFIG_HOME/ferris-idea`، وإلا `~/.config/ferris-idea`.

| الملف | المكان | المحتوى |
|---|---|---|
| `settings.toml` | مجلد الإعدادات | إعدادات بيئة التطوير الخاصة بك |
| `agent-permissions.toml` | مجلد الإعدادات | الحقوق التي منحتها للوكلاء لكل مساحة عمل |
| `trusted-projects.toml` | مجلد الإعدادات | المشاريع والمجلدات التي تثق بها |
| `keymaps/FerrisIDEA.toml` | مجلد الإعدادات | اختصارات لوحة المفاتيح الخاصة بك |
| `window-layouts.json` | مجلد الإعدادات | تخطيطات النوافذ المسمّاة |
| `mcp-http/<pid>.json` | مجلد الإعدادات | عنوان خادم MCP لنافذة عاملة ورمزه؛ بالوضع 0600 |
| `tickets/`، `tickets.toml`، `ticket-boards.toml` | مجلد الإعدادات | مخزن التذاكر الخاص بكل مشروع، والمخزن المختار لكل مشروع، واختياراتك للوحات |
| `.ferris-idea/run.toml`، `breakpoints.toml`، `bookmarks.toml`، `changelists.toml` | مساحة العمل | إعدادات التشغيل والحالة لكل مشروع |
| `.ferris-idea/connections.toml`، `stores.toml` | مساحة العمل | ملفات تعريف قواعد البيانات والمخازن، دون كلمات مرور |
| `.ferris-idea/agent-log.jsonl` | مساحة العمل | سجل تشغيلات الوكلاء وطلباتهم |

مثلًا، المقطع من `settings.toml` الذي يشغّل MCP عبر HTTP:

```toml
[mcp]
http = true
```

كلمات المرور ومفاتيح API موجودة في سلسلة مفاتيح نظام التشغيل، لا في هذه الملفات. الصيغ والمخططات:
[docs/formats](docs/formats/README.md) (بالإنجليزية). لإزالة بيانات Ferris IDEA، احذف مجلد الإعدادات ومجلد
`.ferris-idea` في كل مشروع، وأزل مدخلاته من سلسلة المفاتيح.

<a id="documentation"></a>
## التوثيق

الإنجليزية هي المرجع؛ ومعظم المستندات متوفرة بالإنجليزية فقط.

| الموضوع | المكان |
|---|---|
| موقع التوثيق | [damiendrash.github.io/ferris-idea](https://damiendrash.github.io/ferris-idea/) |
| فهرس كل المستندات | [docs/README.md](docs/README.md) |
| البنية، الطبقات، الحزم، العمليات | [ARCHITECTURE.md](ARCHITECTURE.md) |
| القرارات | [docs/adr](docs/adr/README.md) |
| المواصفات وإمكانية التتبع | [docs/specifications](docs/specifications/README.md) |
| جانب الوكلاء: الحقوق، ناقل HTTP، الثقة، مشغّل واجهة المستخدم | [SPEC-0053](docs/specifications/SPEC-0053-agent-permissions.md)، [SPEC-0221](docs/specifications/SPEC-0221-mcp-http-transport.md)، [SPEC-0278](docs/specifications/SPEC-0278-project-trust-and-safe-mode.md)، [SPEC-0319](docs/specifications/SPEC-0319-ui-driver.md) |
| التوجه: منصة الوكلاء، المرحلة اللاحقة | [ADR-0023](docs/adr/0023-ferris-idea-as-agent-harness.md)، [الرؤية](docs/architecture/AI_NATIVE_VISION.md) |
| البعيد، الهاتف، الويب | [REMOTE_AND_MOBILE.md](docs/architecture/REMOTE_AND_MOBILE.md)، [ADR-0025](docs/adr/0025-network-security-for-remote-connections.md) |
| مصفوفة الميزات والمؤشر (بالألمانية) | [FEATURE_MATRIX.md](docs/research/FEATURE_MATRIX.md)، [PARITY.md](docs/research/PARITY.md) |
| موصلات قواعد البيانات | [docs/connectors](docs/connectors/README.md) |
| قواعد البحث والملخص القانوني | [docs/legal](docs/legal/README.md) |
| خارطة الطريق | [ROADMAP](ROADMAP.md) |
| التغييرات لكل إصدار | [CHANGELOG.md](CHANGELOG.md) |
| ما يبقى مستقرًا منذ 1.0 | [STABILITY.md](docs/STABILITY.md) |
| المساهمة، الفحوص، البلاغات الأمنية، مدونة السلوك | [CONTRIBUTING.md](CONTRIBUTING.md)، [الفحوص والاختبار الذاتي](docs/testing/CHECKS_AND_SELFTEST.md)، [SECURITY.md](SECURITY.md)، [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) |
| الترخيص، الاسم والشعار | [LICENSING.md](LICENSING.md)، [TRADEMARKS.md](TRADEMARKS.md) |

**الحصول على المساعدة.** الأسئلة وتقارير الأخطاء مكانها بلاغات (issues) المستودع (ويُفضّل بالإنجليزية)؛ ولكليهما
نماذج. لا توجد محادثة ولا وعد بالدعم.

**ترقيم الإصدارات.** [Semantic Versioning](https://semver.org/)؛ الإصدارات قبل 1.0.0 كانت `0.x`. يوم العمل
الذي يحتوي تغييرات يراها المستخدم يحصل على إصدار ثانوي (minor) ووسم مشروح (annotated tag)؛ والإصدارات المنشورة لها
أيضًا إصدار على GitHub مع التنزيلات. صيغ الملفات تحمل رقم إصدار، والصيغ الأقدم تُرحَّل عند القراءة. ما يبقى مستقرًا
منذ 1.0، بما في ذلك سطر الأوامر وأسماء أدوات MCP ومخططاتها، مذكور في [STABILITY.md](docs/STABILITY.md) (بالإنجليزية).

<a id="faq"></a>
## الأسئلة الشائعة

<details>
<summary><b>هل من الآمن أن أترك وكيلًا يستخدم بيئة التطوير الخاصة بي؟</b></summary>

يضيف فحوصًا لا تملكها الصدفة، لكنه ليس خاليًا من المخاطر. يستطيع الوكيل قراءة مشروعك دون سؤال، باستثناء الملفات
التي تحمل أسماؤها عادةً أسرارًا. ولا يصل إلى قاعدة بيانات إلا بعد أن تمنحه ذلك الاتصال. كل أداة تغيّر شيئًا تتحقق
من حق تمنحه لكل مساحة عمل، وجزء منها يعرض معاينة أولًا، والمشروع غير الموثوق مبني بحيث لا ينفّذ أي شيفرة ويرفض
اتصالات قواعد بياناته. ما ينفّذه الوكيل لا يعمل في صندوق رمل: مع الحق `run` يشغّل الوكيل برامج باسمك أنت. اقرأ
أولًا [ما لا يغطيه النموذج](#what-the-model-does-not-cover).

</details>

<details>
<summary><b>هل التطبيق متوفر باللغة العربية؟</b></summary>

ليس بعد. واجهة المستخدم في التطبيق بالإنجليزية فقط اليوم. هذا الملف README وبعض صفحات موقع التوثيق مترجمة إلى
العربية؛ والنص الإنجليزي هو المرجع. صيغت هذه الترجمات بمساعدة الذكاء الاصطناعي ولم يراجعها بعد متحدث أصلي باللغة
العربية، وهي تحتاج إلى مراجعة.

</details>

<details>
<summary><b>ما الوكلاء والعملاء الذين يعملون معه؟</b></summary>

أي عميل يتحدث MCP عبر stdio، أو عبر HTTP مع رمز Bearer. يُختبر المشروع مع Claude Code. يُتوقع أن تعمل العملاء
الأخرى، لكنها لم تُختبر بعد.

</details>

<details>
<summary><b>هل يأتي Ferris IDEA بوكيل أو نموذج؟</b></summary>

لا نموذج خاص به ولا وكيل خاص به. إنه يوفّر الأدوات والحقوق والفحوص؛ وحلقة الوكيل ملك للوكيل الذي تربطه. لسان Agents
في AI Chat يشغّل وكلاء ثبّتّهم بنفسك، مثل Claude Code أو وكيل يتحدث Agent Client Protocol، ويعرض حالتهم وموافقاتهم
وتغييراتهم (**Experimental**). مساعد الذكاء الاصطناعي المدمج محادثة اختيارية مع نقطة النهاية الخاصة بك.

</details>

<details>
<summary><b>هل أستطيع استخدام مزوّدي ذكاء اصطناعي آخرين أو نماذج محلية؟</b></summary>

مساعد الذكاء الاصطناعي والإكمال المضمّن يستخدمان أي عنوان URL متوافق مع OpenAI، أو برنامج سطر الأوامر الخاص بالمزوّد
(**Experimental**)؛ ويمكن أن يكون للإكمال نموذج ونقطة نهاية خاصان به، مثل نموذج شيفرة محلي صغير. لا يحتوي Ferris IDEA
على مزوّد مدمج؛ والمفتاح يبقى في سلسلة مفاتيح نظام التشغيل. الوكيل الذي تربطه عبر MCP يستخدم نموذجه الخاص، بمعزل عن
Ferris IDEA.

</details>

<details>
<summary><b>هل يستطيع الوكيل النقر عبر النافذة؟</b></summary>

جزئيًا (**Experimental**)، ومعطّل افتراضيًا وخلف حق مستقل هو `ui`. أوامر النافذة تفتح الملفات ونوافذ الأدوات وصفحات
الإعدادات وتطلق الإجراءات المسموح بها؛ والنقرات والمفاتيح تصل إلى العناصر التي تعلن تأثيراتها؛ والنص يذهب إلى
المحررات وحقول النوافذ المنبثقة؛ ولقطات شاشة النافذة تعمل على macOS. الرسوم المتحركة في [الجديد في 1.5](#whats-new-in-15)
صُنعت بهذه الطريقة.

</details>

<details>
<summary><b>هل يعمل دون اتصال بالإنترنت؟</b></summary>

بيئة التطوير وخادم MCP والأدوات المحلية لا تحتاج إلى شبكة ولا إلى حساب. لا يستخدم الشبكة إلا ما تطلبه أنت (مستودعات
Git البعيدة، وطلبات HTTP، وفهارس الحزم، والمضيفات البعيدة، ومساعد الذكاء الاصطناعي إذا شغّلته)، والأدوات التي يشغّلها
Ferris IDEA لك في مشروع موثوق.

</details>

<details>
<summary><b>كم يكلّف؟</b></summary>

ليس لـ Ferris IDEA سعر ولا فترة تجريبية ولا مستوى مدفوع؛ وتسري شروط [الترخيص](#license). الوكيل الذي تجلبه له
تكاليفه الخاصة.

</details>

<details>
<summary><b>هل هو مفتوح المصدر؟</b></summary>

نعم. منذ 2026-11-25 يخضع Ferris IDEA لترخيص Apache License 2.0، وهو ترخيص مفتوح المصدر معتمد من OSI: يجوز لك استخدامه
وتعديله وإعادة توزيعه لأي غرض، بما في ذلك منتج منافس. الاسم والشعار غير مشمولين
([TRADEMARKS.md](TRADEMARKS.md)، بالإنجليزية).

</details>

<details>
<summary><b>هل هو بديل عن البيئة المرجعية؟</b></summary>

لا. البيئة المرجعية تحدد الهدف الوظيفي. Ferris IDEA قابل للاستخدام اليومي في سيرَي عمله ذوي الأولوية (المرحلة stable
منذ 1.0)؛ وكثير من الميزات الأخرى أقل اكتمالًا مما هي عليه في البيئة المرجعية.

</details>

<details>
<summary><b>لماذا أثق ببيئة تطوير كتبها وكلاء ذكاء اصطناعي؟</b></summary>

لا تثق بها؛ افحصها. لكل ميزة كلمة حالة، والثغرات مذكورة في هذه الصفحة، والمواصفات والاختبارات موجودة في المستودع،
والقواعد التي يتبعها الوكلاء موجودة في [AGENTS.md](AGENTS.md) (بالإنجليزية).

</details>

<a id="who-decides"></a>
## من يقرر

مالك المشروع شخص طبيعي، وهو المرخِّص أيضًا. يقرر النطاق والنشر وكل ما قد يُضعف الأمان. يقترح الوكلاء وينفّذون
ويراجعون وفق القواعد في [AGENTS.md](AGENTS.md). اسم المرخِّص وطريقة التواصل معه في [LICENSING.md](LICENSING.md)؛
البلاغات الأمنية: [SECURITY.md](SECURITY.md) (كلاهما بالإنجليزية).

يجري التطوير في مستودع عمل خاص. هذا المستودع، `DamienDrash/ferris-idea`، يتلقى تصديرات منه بتاريخ جديد، كل منها
كطلب سحب واحد مدموج (squashed) (لكل إصدار منشور، وأحيانًا بينها)، دون تاريخ التطوير.

<a id="support-ferris-idea"></a>
## ادعم Ferris IDEA

<p align="center">
  <a href="https://github.com/sponsors/DamienDrash"><img alt="ادعم Ferris IDEA على GitHub Sponsors" src="https://img.shields.io/badge/sponsor-GitHub%20Sponsors-4C566A?style=flat-square&logo=githubsponsors&logoColor=white"></a>
</p>

يبقى Ferris IDEA مفتوح المصدر ومجانيًا للجميع، و**الرعاية لا تفتح أي شيء في بيئة التطوير**: لا ميزات مدفوعة، ولا
بناءات مبكرة، ولا أولوية. تدفع الرعاية تكاليف توقيع الشيفرة (Apple Developer Program للتنزيل الموثّق لـ macOS، وشهادة
لـ Windows حين يوجد بناء لـ Windows)، وأجهزة اختبار لـ macOS وLinux وWindows، وحصص الذكاء الاصطناعي التي يُكتب بها
معظم الشيفرة ويُراجع.

لا تستطيع الرعاية؟ [أبلغ عن خطأ](https://github.com/DamienDrash/ferris-idea/issues)، أو أرسل خطوات لإعادة إنتاجه، أو
أخبر الآخرين عنه؛ والنجمة تساعد الآخرين على العثور عليه.

<a id="contributing"></a>
## المساهمة

البلاغات وخطوات إعادة الإنتاج والبلاغات الأمنية مرحّب بها؛ والشيفرة من خارج المشروع تُدمج بعد قبولك
[Contributor License Agreement](docs/legal/CLA.md). اقرأ أولًا [CONTRIBUTING.md](CONTRIBUTING.md) و[حدود
البحث](docs/legal/RESEARCH_BOUNDARIES.md)، وأبلغ عن المشكلات الأمنية بسرية كما يصف [SECURITY.md](SECURITY.md) (كلها
بالإنجليزية).

<a id="license"></a>
## الترخيص

Ferris IDEA مفتوح المصدر بموجب [Apache License 2.0](LICENSE.md) ‏(SPDX ‏`Apache-2.0`). **النص الملزم قانونًا هو نص
الترخيص الإنجليزي في [LICENSE.md](LICENSE.md)؛ هذا القسم ملخص غير ملزم فقط، وليس استشارة قانونية، ولا يغيّر أي
شرط.**

باختصار: يجوز لك استخدامه وبناؤه وتعديله وإعادة توزيعه لأي غرض، بما في ذلك الاستخدام التجاري. من يتلقى منك نسخة يجب
أن يتلقى معها الترخيص والملف [NOTICE](NOTICE)، ويجب أن تذكر الملفات المعدّلة أنها عُدّلت. يتضمن الترخيص ترخيص براءات
من كل مساهم. الإصدارات المنشورة قبل 2026-11-25 كانت بموجب PolyForm Shield License 1.0.0. المرخِّص وطريقة التواصل:
[LICENSING.md](LICENSING.md) (بالإنجليزية).

يُقدَّم Ferris IDEA دون أي ضمان، في الحدود التي يسمح بها القانون (الترخيص، القسمان 7 و8). احتفظ بنسخ احتياطية مما
تفتحه به.

الاسم والشعار غير مشمولين بالترخيص: يوضح [TRADEMARKS.md](TRADEMARKS.md) كيف يحب المشروع أن يراهما مستخدمَين.
"Ferris IDEA" ليست علامة تجارية مسجّلة. أجزاء الأطراف الثالثة تحتفظ بتراخيصها الخاصة: [NOTICE](NOTICE)،
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md)، [LICENSES](docs/legal/THIRD_PARTY_LICENCES.md)،
و[PROVENANCE.md](docs/legal/PROVENANCE.md).

<a id="independent-project-notice"></a>
## إشعار المشروع المستقل

Ferris IDEA مشروع بحثي مستقل. وهو غير تابع لـ JetBrains ولا لفريق ArtCraft، ولا يؤيده أيٌّ منهما ولا يرعاه.
JetBrains وIntelliJ IDEA وDataGrip علامات تجارية لشركة JetBrains s.r.o.؛ وArtCraft علامة تجارية لـ ArtCraft Team.
كل الأسماء الأخرى علامات تجارية لأصحابها.

<a id="acknowledgements"></a>
## شكر وتقدير

- **IntelliJ Platform, Community Edition** ‏(`JetBrains/intellij-community`، ‏Apache-2.0): خرائط المفاتيح وملفات
  السمات ومخططات الألوان وأيقونات المناطق المفتوحة المرفقة نسخ غير معدّلة؛ وسمات Ferris IDEA ترث من سمات Islands
  وتستبدل الألوان. القواعد والقيم الافتراضية ومعرّفات الإجراءات وعناوين القوائم للمناطق المفتوحة أُعيدت صياغتها من
  المصادر نفسها. كل ذلك مسجّل في [PROVENANCE.md](docs/legal/PROVENANCE.md).
- **JetBrains Mono** ‏(SIL OFL 1.1)، خط المحرر، مرفق دون تعديل مع ملف ترخيصه.
- **Inter** من Rasmus Andersson ‏(SIL OFL 1.1): شعار اللافتة أعلى هذه الصفحة مرسوم من مخططاته، مع JetBrains Mono؛
  واللافتة لا تحتوي أي ملف خط.
- لوحة ألوان **Nord** ‏(MIT): قيم ألوان السمات وهوية Ferris IDEA.
- مكتبات Rust التي يقوم عليها هذا المشروع، ومنها GPUI وtree-sitter وropey وgix وrmcp وwasmi وrustls وsnow وlibcrux،
  وخوادم اللغات ومحوّلات التنقيح من مجتمعات كل لغة. القائمة الكاملة في [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
- مواصفات Language Server Protocol وDebug Adapter Protocol وModel Context Protocol.
- [Contributor Covenant](https://www.contributor-covenant.org/) لمدونة السلوك. بنية هذه الصفحة تتبع أعراف ملفات README
  في مستودعات ArtCraft؛ دون أي ارتباط.

</div>
