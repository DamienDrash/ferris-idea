<!-- translation-of: README.md blob: edcbeb48c95d8aeec79b135ffc3de690bc31ad5d review: needed -->
<!-- هذا الملف ترجمة عربية لملف README.md. حيث يختلف النصان، يُعتمد النص الإنجليزي. يسجّل السطر السابق النسخة الإنجليزية التي تُرجمت (معرّف Git blob). -->
<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/design/assets/ferris-idea-banner.svg">
    <img src="docs/design/assets/ferris-idea-banner-light.svg" width="100%" alt="Ferris IDEA. Your IDE. Your database. Your model. (بيئتك البرمجية. قاعدة بياناتك. نموذجك.) بيئة تطوير أصلية مكتوبة بلغة Rust مع عميل SQL مدمج، والذكاء الاصطناعي تأتي به أنت. بجانب النص رمز السلطعون الخاص بـ Ferris IDEA أمام رسم تخطيطي لنافذة محرر.">
  </picture>
</p>

<h1 align="center">Ferris IDEA</h1>

<div dir="rtl">

<p align="center">
  بيئة تطوير مفتوحة المصدر مكتوبة بلغة Rust، مع عميل SQL مدمج.<br>
  وكلاء الذكاء الاصطناعي الذين تربطهم يستخدمون العمليات نفسها، ضمن الحقوق التي تمنحها.
</p>

<p align="center">
  <b>الهدف: نطاق IntelliJ IDEA Ultimate. قورنت 53 من 57 مجالًا من مجالات الميزات جنبًا إلى جنب.</b>
</p>

<p align="center">
  <a href="https://github.com/DamienDrash/ferris-idea/releases/latest"><img alt="أحدث إصدار" src="https://img.shields.io/github/v/release/DamienDrash/ferris-idea?style=flat-square&label=release&color=88C0D0"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml"><img alt="التكامل المستمر للمستودع العام" src="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="#license"><img alt="الترخيص: Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-4C566A?style=flat-square"></a>
  <a href="#install"><img alt="نافذة سطح المكتب متحقَّق منها على macOS، Apple Silicon" src="https://img.shields.io/badge/verified%20on-macOS%20(Apple%20Silicon)-4C566A?style=flat-square"></a>
  <a href="#connect-your-agent"><img alt="خادم MCP" src="https://img.shields.io/badge/MCP-server-4C566A?style=flat-square"></a>
</p>

<p align="center">
  <a href="#try-it-in-the-browser">جرّبه</a> ·
  <a href="#install"><b>التثبيت</b></a> ·
  <a href="https://damiendrash.github.io/ferris-idea/ar/"><b>التوثيق</b></a> ·
  <a href="#status">الحالة</a> ·
  <a href="#connect-your-agent">ربط وكيل</a> ·
  <a href="#contributing">المساهمة</a> ·
  <a href="#support-ferris-idea">الرعاية</a>
</p>

</div>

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

> [!NOTE]
> هذه ترجمة لملف [README.md](README.md) الإنجليزي؛ حيث يختلف النصان يُعتمد النص الإنجليزي. قد تتأخر الترجمة عن الأصل.
> **صيغت هذه الترجمة بمساعدة الذكاء الاصطناعي ولم يراجعها بعد متحدث أصلي باللغة العربية، وهي تحتاج إلى مراجعة**؛ التصحيحات مرحّب بها في
> طلب سحب (pull request) ([CONTRIBUTING.md](CONTRIBUTING.md)، بالإنجليزية).

> [!WARNING]
> **مستقر (stable) لسيرَي عمل اثنين فقط:** مشروع بلغة Python أو JavaScript أو TypeScript أو Java أو SQL، وأعمال SQL على PostgreSQL أو
> MySQL. النافذة متحقَّق منها على macOS مع Apple Silicon فقط. كتب وكلاء الذكاء الاصطناعي الشيفرة كلها تقريبًا، ولم يقرأها أي إنسان كاملة.
> لم تُجرَ أي مراجعة أمنية خارجية. [ما يعمل وما ينقص](#status)

<p align="center">
  <img src="docs/images/hero-dark.webp" width="100%" alt="نافذة Ferris IDEA على مشروع Python صغير: شجرة Project على اليسار، والمحرر متوقف عند نقطة توقف في pricing.py مع قيمتي discount وgoods بجانب الشيفرة، وعلى اليمين AI Chat مع طلب وكيل تجريبي تعديل ملف واحد، والـ diff الخاص به والأزرار Don't allow وDon't allow, tell why… وAllow once، وتحتها نافذة أداة Debug مع ثلاثة أطر مكدس والمتغيرات discount وgoods وlines">
</p>

<p align="center"><sub>برنامج Python متوقف عند نقطة توقف، وتعديل من وكيل ينتظر ردك. رُسمت خارج الشاشة في 2026-12-27 ببناء تنقيح من مصدر v1.16.0. المشروع والوكيل مختلقان.</sub></p>

Ferris IDEA بيئة تطوير متكاملة لسطح المكتب: محرر، وفهم للشيفرة، وإعادة هيكلة، ومنقّح أخطاء، وGit، وأدوات قواعد البيانات، وعميل HTTP، وطرفية،
في نافذة أصلية واحدة. ليس لها ثمن ولا حساب ولا فحص للترخيص.

العمليات نفسها هي أدوات [MCP](https://modelcontextprotocol.io/). يستطيع وكيل مثل Claude Code أن يعيد تسمية رمز، أو يتوقف عند نقطة توقف، أو
ينفّذ SQL عبر بيئة التطوير بدلًا من الصدفة (shell). وكل أداة تغيّر شيئًا تتحقق من حق تمنحه أنت.

<sub>مشروع مستقل: غير تابع لـ JetBrains، ولا تؤيده JetBrains ولا ترعاه. الإشعار الكامل: <a href="#independent-project-notice">إشعار المشروع المستقل</a>.</sub>

<a id="try-it-in-the-browser"></a>

## جرّبه في المتصفح

[افتح المحرر مع مشروع نموذجي](https://damiendrash.github.io/ferris-idea/try/) (بالإنجليزية): دون تثبيت ودون حساب.
عدّل ملفات Java وPython وغيرها، وابحث في المشروع، ونفّذ SQL على قاعدة بيانات SQLite داخل الصفحة.
هذه ليست بيئة التطوير الكاملة: لا توجد طرفية ولا بناء ولا مصحّح أخطاء ولا خادم لغة ولا Git ولا وكيل ذكاء اصطناعي، ولا يمكنك
فتح ملفاتك الخاصة. ما تكتبه يضيع عند إغلاق الصفحة.

<a id="install-in-one-line"></a><a id="platforms-and-requirements"></a>
<a id="install"></a>

## التثبيت

macOS على Apple Silicon وعلى Intel، موقّع وموثّق (notarized). التنزيل لأجهزة Mac بمعالج Intel تجريبي (Experimental): اختبر أحد المساهمين نسخة تجريبية منه على MacBook Pro (15,1) بنظام macOS 15.8.5؛ ولم يُختبر على أجهزتنا.

</div>

```sh
brew install --cask damiendrash/tap/ferris-idea
```

<div dir="rtl">

| النظام | ما تحصل عليه |
|---|---|
| macOS دون Homebrew | ملف DMG في [أحدث إصدار](https://github.com/DamienDrash/ferris-idea/releases/latest) |
| Linux، ‏x86_64 وaarch64 | AppImage أو حزمة Debian أو أرشيف في [أحدث إصدار](https://github.com/DamienDrash/ferris-idea/releases/latest)؛ غير موقّعة؛ النافذة غير متحقَّق منها على سطح مكتب Linux حقيقي |
| Windows 11، ‏x64 | ملف ZIP غير موقّع، [نسخة معاينة](https://damiendrash.github.io/ferris-idea/start/windows-preview/) (بالإنجليزية) بلا مثبّت |
| حاوية، دون نافذة | الأمر `docker run -i --rm -v "$PWD:/workspace" ghcr.io/damiendrash/ferris-idea` يشغّل خادم MCP للمجلد |
| الهاتف والجهاز اللوحي | تطبيقات تتصل بحاسوبك، [تجريبي](https://damiendrash.github.io/ferris-idea/guides/remote/phone-and-tablet/) (بالإنجليزية)؛ [النسخة التجريبية لـ iPhone](https://damiendrash.github.io/ferris-idea/ar/start/install/#iphone) |

الأوامر لكل نظام، وكيفية التحقق من الملف المنزَّل: [تثبيت Ferris IDEA](https://damiendrash.github.io/ferris-idea/ar/start/install/). ثم اتبع
[أول عشر دقائق لك](https://damiendrash.github.io/ferris-idea/start/first-ten-minutes/) (بالإنجليزية). خوادم اللغات ومحوّلات التنقيح
(debug adapters) غير مضمّنة؛ ويذكر Ferris IDEA أمر التثبيت للمفقود منها.

<a id="whats-new"></a><a id="whats-new-in-15"></a>

## الجديد في 1.20

صدر في 2026-12-30.

- تعرض علامة التبويب الجديدة Overview مشاريعك مع مهام وكلائها: الحالة وآخر رسالة والتغييرات والفحوص والتكلفة.
- تبدأ النظرة العامة بكل طلب ينتظرك؛ ويمكن السماح بأمر مرة واحدة من هناك مباشرة.
- يذكر Rollback في نافذة Commit أسماء الملفات ويحفظ نصها أولًا في Local History.
- يحتفظ الملف المحذوف بسطره في شجرة المشروع مشطوبًا، مع زر يعيده.
- نافذة Commit وسجل Git والفروع والحاويات متاحة بالألمانية والصينية المبسطة والبلغارية.
- للاختصارات والإضافات والمواقع الموثوقة في الإعدادات أزرار في أسطرها، للفأرة ولوحة المفاتيح.
- نقرة واحدة تفتح نتيجة في Search Everywhere.

بكلمات بسيطة: [الجديد](https://damiendrash.github.io/ferris-idea/whats-new/) (بالإنجليزية). كل التغييرات:
[CHANGELOG.md](CHANGELOG.md) (بالإنجليزية).

<a id="development-status"></a>
<a id="status"></a>

## الحالة

**يعمل** (Works) تعني أنه مُنفَّذ ومُختبَر وقابل للاستخدام اليوم، دون صقل. **تجريبي** (Experimental) تعني أنه مُنفَّذ لكنه ناقص أو غير مستقر.
**قيد العمل** (In progress) تعني أن أجزاء منه موجودة: لا تعتمد عليها بعد.

النافذة على Linux، والخادم المستضاف ذاتيًا، وغرف المشروع، وتطبيقا الهاتف والجهاز اللوحي **تجريبية** (Experimental). لا
تعتمد عليها بعد حيث تتوقف عليها بياناتك أو أمانك: لم تُشاهَد النافذة على Linux إلا على شاشات افتراضية وفي آلات افتراضية، ولم
يخضع الخادم لمراجعة أمنية مستقلة، ولم تُثبَّت ملفات الإصدار الخاصة بالتطبيقين على جهاز حقيقي.

لا تُوصف لقارئات الشاشة إلا أجزاء من النافذة. ما أُضيف منذ الإصدار 1.6 لم يُقارن جنبًا إلى جنب بعد. كل الثغرات المعروفة:
[الحالة والحدود المعروفة](https://damiendrash.github.io/ferris-idea/start/status-and-limits/) (بالإنجليزية).

<a id="highlights"></a><a id="features"></a>
<a id="what-you-can-do"></a>

## ما يمكنك فعله

**كتابة الشيفرة.** الإكمال، والفحوص، والإصلاحات السريعة، وإعادة التسمية أو الاستخراج عبر الملفات، لـ Python وJavaScript وTypeScript وJava
وKotlin وSQL وGo وRust وC وC++‎ وPHP وRuby وHTML وCSS. **يعمل.**
[إعادة هيكلة الشيفرة وتنسيقها](https://damiendrash.github.io/ferris-idea/guides/project/edit-and-refactor/) (بالإنجليزية)

**العمل مع البيانات.** وحدة تحكم SQL، والتحرير في جدول النتائج، ومخططات ER، وخطط الاستعلام، ومقارنة مخططَي قاعدتين تكتب برنامج الترحيل.
**يعمل** على PostgreSQL وMySQL وMariaDB وSQLite.
[استخدام Ferris IDEA عميلَ SQL](https://damiendrash.github.io/ferris-idea/guides/databases/sql-client/) (بالإنجليزية) ·
[أنظمة أخرى](https://damiendrash.github.io/ferris-idea/guides/databases/systems/) (بالإنجليزية)

<p align="center">
  <img src="docs/images/database.webp" width="100%" alt="نافذة Ferris IDEA فيها ملف SQL يربط customers وorders، وتحته شبكة النتائج بخمسة صفوف من customer وcity وorders وspent، وعلى اليمين نافذة أداة Database مع شجرة مخطط SQLite: أربعة جداول، وأعمدة orders ومفاتيحه وفهارسه، وعرض واحد">
</p>

<p align="center"><sub>SQL وشبكة النتائج وشجرة المخطط على قاعدة بيانات SQLite مختلقة. رُسمت خارج الشاشة في 2026-12-27 ببناء تنقيح من مصدر v1.16.0.</sub></p>

**التنقيح والاختبار.** نقاط توقف مشروطة، وقيم بجانب الشيفرة، وhot swap لـ Java، وشجرة بنتائج الاختبارات. **يعمل.**
[تنقيح برنامج](https://damiendrash.github.io/ferris-idea/guides/run-debug/debug/) (بالإنجليزية)

**استخدام Git.** من الإيداع مع عرض الفروق إلى rebase وحل التعارضات في ثلاثة أجزاء: **يعمل.** معرفة أي وكيل كتب سطرًا: **تجريبي.**
[إيداع التغييرات](https://damiendrash.github.io/ferris-idea/guides/vcs/git/) (بالإنجليزية) ·
[رؤية الأسطر التي كتبها وكيل](https://damiendrash.github.io/ferris-idea/guides/vcs/line-authors/) (بالإنجليزية)

**الوصول أبعد.** عميل HTTP وطرفية: **يعمل.** الحاويات وKubernetes والمشاريع عبر SSH ومحلّل الأداء: **تجريبي.**
[العمل عبر SSH](https://damiendrash.github.io/ferris-idea/guides/remote/ssh/) (بالإنجليزية) ·
[الحاويات](https://damiendrash.github.io/ferris-idea/guides/remote/containers/) (بالإنجليزية)

**العمل مع الوكلاء.** على macOS شغّل Claude Code ووكلاء آخرين في النافذة وراجع ما كتبوه جزءًا جزءًا (hunk). وخطّط معهم على التذاكر نفسها.
**تجريبي.**
[الوكلاء](https://damiendrash.github.io/ferris-idea/guides/ai/agents/) (بالإنجليزية) ·
[مراجعة التغييرات](https://damiendrash.github.io/ferris-idea/guides/ai/review-changes/) (بالإنجليزية) ·
[التذاكر](https://damiendrash.github.io/ferris-idea/guides/planning/tickets/) (بالإنجليزية)

<a id="what-an-agent-can-do-with-it"></a><a id="try-it-in-five-minutes"></a><a id="what-an-agent-can-use"></a>
<a id="connect-your-agent"></a>

## ربط وكيلك

بعد تثبيت Ferris IDEA على macOS، أضفه إلى Claude Code. لا يلزم أن تكون أي نافذة مفتوحة:

</div>

```sh
claude mcp add ferris-idea -- /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea mcp /path/to/project
```

<div dir="rtl">

أنظمة وعملاء MCP آخرون: [ربط وكيل ذكاء اصطناعي](https://damiendrash.github.io/ferris-idea/ar/start/connect-an-agent/). يُختبر المشروع مع
Claude Code؛ ويُتوقع أن يعمل العملاء الآخرون.

<a id="what-keeps-you-in-control"></a>

القراءة مسموحة من البداية، باستثناء الملفات التي تحوي أسماؤها عادةً أسرارًا. والتغيير يحتاج إلى حق، والرفض يذكر أيّ حق:

</div>

```console
$ ferris-idea call ~/shop copy_file '{"path":"app.py","target_dir":".","new_name":"copy.py","dry_run":false}'
error: not granted: this workspace does not grant agents the `write` right (create, change, move or
delete files of the workspace); nobody was asked. Only the user can grant it: …
```

<div dir="rtl">

تمنحه في مجلد إعداداتك أنت. لا يمنح أي ملف في المشروع وكيلًا أي شيء أبدًا. هناك 21 حقًا للمشروع و4 حقوق لاتصال قاعدة البيانات، وكل استدعاء
يغيّر شيئًا يترك سطرًا في سجل محلي.
[منح الحقوق للوكيل](https://damiendrash.github.io/ferris-idea/guides/ai/rights/) (بالإنجليزية)

<a id="what-the-model-does-not-cover"></a><a id="what-leaves-your-machine"></a>

> [!CAUTION]
> **اقرأ هذا قبل أن تمنح `run`.** في مشروع تثق به، يشغّل الوكيل الحامل لحق `run` البرامج بهويتك، دون صندوق رمل (sandbox). تُعرَف الأسرار من
> اسم الملف فقط. وما يقرؤه الوكيل، بما في ذلك صفوف من قاعدة بيانات، يذهب إلى مزوّد نموذجه.
> [كل الحدود المعروفة](https://damiendrash.github.io/ferris-idea/explanation/security-and-privacy/#known-limits) (بالإنجليزية)

يقدّم Ferris IDEA ‏508 أدوات MCP. عُدّت مع v1.20.0 في 2026-12-30. والعدد لا يدل على العمق:
[جميع الأدوات وحقوقها](https://damiendrash.github.io/ferris-idea/reference/mcp-tools/) (بالإنجليزية).

<a id="use-it-or-not-yet"></a>

## هل تستخدمه الآن أم لا

**جرّب Ferris IDEA إذا**

- أردت طريقة IntelliJ في العمل مع الشيفرة وقواعد البيانات في نافذة أصلية واحدة مفتوحة المصدر؛
- كنت تبني مع الوكلاء وتريدهم أن يستخدموا منقّح أخطاء وجلسة قاعدة بيانات وعمليات إعادة هيكلة بدلًا من الصدفة؛
- أردت قراءة قاعدة شيفرة كتبها وكلاء انطلاقًا من مواصفات؛
- كنت تعمل على macOS مع Apple Silicon، أو على Linux وتقبل بنافذة لم يُتحقق منها هناك بعد.

**لا تستخدمه بعد إذا**

- احتجت إلى بيئة تطوير أثبتتها سنوات من الاستخدام اليومي، أو إلى لغة خارج سيرَي العمل المستقرين دون أي خشونة؛
- كنت على Windows وتحتاج إلى أكثر من نسخة معاينة غير موقّعة؛
- احتجت إلى دعم كامل لقارئ الشاشة؛
- احتجت إلى حد أمني مُدقَّق بين الوكيل وجهازك.

<a id="parity-and-beyond"></a><a id="ferris-idea-and-openidea"></a><a id="what-it-costs-compared"></a>
<a id="how-it-compares"></a>

## المقارنة بغيره

كُتب نطاق IntelliJ IDEA Ultimate على هيئة قائمة بمجالات الميزات. والعدد في أعلى هذه الصفحة هو المجالات التي شُغّل فيها Ferris IDEA بجانب
الأصل وسُجّلت الفروق:
[التكافؤ مع IntelliJ IDEA](https://damiendrash.github.io/ferris-idea/explanation/parity/) (بالإنجليزية). الأسعار والشروط وبيئات التطوير
الأخرى مفتوحة المصدر: [المقارنة](https://damiendrash.github.io/ferris-idea/explanation/comparison/) (بالإنجليزية)، وكل مصدر في
[docs/COMPARISON.md](docs/COMPARISON.md) (بالإنجليزية).

<a id="configuration-and-files"></a><a id="faq"></a>
<a id="documentation"></a>

## التوثيق

- **البداية:** [التثبيت](https://damiendrash.github.io/ferris-idea/ar/start/install/)، [أول عشر دقائق](https://damiendrash.github.io/ferris-idea/start/first-ten-minutes/) (بالإنجليزية)، [التحديث وإلغاء التثبيت](https://damiendrash.github.io/ferris-idea/start/update-and-uninstall/) (بالإنجليزية)
- **قواعد البيانات:** [الاتصال](https://damiendrash.github.io/ferris-idea/guides/databases/connect/) (بالإنجليزية)، [الاستعلام والتحرير](https://damiendrash.github.io/ferris-idea/guides/databases/query-and-edit/) (بالإنجليزية)
- **الاستضافة لفريق:** [تثبيت الخادم](https://damiendrash.github.io/ferris-idea/guides/self-hosting/install-the-server/) (بالإنجليزية)
- **المراجع:** [الاختصارات](https://damiendrash.github.io/ferris-idea/reference/keyboard-shortcuts/)، [سطر الأوامر](https://damiendrash.github.io/ferris-idea/reference/cli/)، [ملفات الإعدادات](https://damiendrash.github.io/ferris-idea/reference/file-formats/) (كلها بالإنجليزية)
- **اسأل:** [أسئلة وأجوبة](https://damiendrash.github.io/ferris-idea/ar/faq/)، أو [افتح issue](https://github.com/DamienDrash/ferris-idea/issues). لا توجد دردشة ولا وعد بالدعم.
- **للمطورين:** [ARCHITECTURE.md](ARCHITECTURE.md)، [كل المستندات](docs/README.md)، [خارطة الطريق](ROADMAP.md)، [ما يبقى ثابتًا منذ 1.0](docs/STABILITY.md) (كلها بالإنجليزية)

<a id="the-story"></a><a id="who-decides"></a>
<a id="how-it-is-built"></a>

## كيف يُبنى

يكتب وكلاء الذكاء الاصطناعي المواصفات والشيفرة والاختبارات ويراجعونها. والقائم على المشروع، وهو شخص خاص، يقرر النطاق والنشر
وكل ما من شأنه إضعاف الأمان. القاعدة أن لكل ميزة مواصفة أولًا، وأن الميزة الاحتكارية تُبنى من المواصفة وحدها. كيف يجري ذلك، وحدوده، وتاريخه،
والأرقام المقاسة:
[كيف يُصنع Ferris IDEA](docs/HOW_IT_IS_MADE.md) (بالإنجليزية).

يجري التطوير في مستودع عمل خاص. ويتلقى هذا المستودع صادرات منه، دون سجل التطوير. للتواصل في أي أمر ليس issue عامة: القائم على المشروع
(عنوان البريد الإلكتروني في [ملف README الإنجليزي](README.md#who-decides)). البلاغات الأمنية: [SECURITY.md](SECURITY.md) (بالإنجليزية).

<a id="build-from-source"></a>
<a id="contributing"></a>

## المساهمة

نرحب بالـ issues وخطوات إعادة إنتاج الأخطاء والترجمات والبلاغات الأمنية. تُدمج الشيفرة القادمة من خارج المشروع بعد قبولك
[اتفاقية ترخيص المساهم](docs/legal/CLA.md). اقرأ [CONTRIBUTING.md](CONTRIBUTING.md) و[حدود البحث](docs/legal/RESEARCH_BOUNDARIES.md) أولًا.
كيفية بناء البرنامج: [البناء من الشيفرة المصدرية](CONTRIBUTING.md#build-from-source) (بالإنجليزية).

<a id="support-ferris-idea"></a>

## ادعم Ferris IDEA

يبقى Ferris IDEA مفتوح المصدر ومجانيًا للجميع، و**الرعاية لا تفتح شيئًا في بيئة التطوير**.
تُنفق أموال [GitHub Sponsors](https://github.com/sponsors/DamienDrash) على توقيع الشيفرة، وأجهزة الاختبار، وحصص الذكاء الاصطناعي التي تُكتب
وتُراجع بها معظم الشيفرة. والنجمة أو بلاغ الخطأ يساعدان أيضًا.

<a id="license"></a>

## الترخيص

Ferris IDEA مفتوح المصدر بموجب [Apache License 2.0](LICENSE.md) ‏(SPDX `Apache-2.0`). باختصار: يجوز لك استخدامه وبناؤه وتغييره وتمريره لأي
غرض، بما في ذلك الاستخدام التجاري. ومن يحصل منك على نسخة يجب أن يحصل معها على الترخيص وملف [NOTICE](NOTICE)، ويجب أن تذكر الملفات المعدَّلة
أنها عُدّلت. يتضمن الترخيص ترخيص براءات اختراع من كل مساهم. المرخِّص مذكور في
[LICENSING.md](LICENSING.md)؛ للتواصل: انظر [ملف README الإنجليزي](README.md#license). هذه الفقرة ملخص وليست الشروط: نص الترخيص هو الفيصل. الإصدارات المنشورة قبل 2026-11-25 كانت بموجب
PolyForm Shield License 1.0.0.

يأتي Ferris IDEA كما هو، دون ضمان، بقدر ما يسمح به القانون (الترخيص، القسمان 7 و8). احتفظ بنسخ احتياطية مما تفتحه به.

الاسم والشعار لا يشملهما الترخيص: يوضح [TRADEMARKS.md](TRADEMARKS.md) كيف يريد المشروع أن يُستخدما. "Ferris IDEA" ليست علامة تجارية مسجلة.
تحتفظ أجزاء الأطراف الثالثة بتراخيصها: [NOTICE](NOTICE)، و[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md)،
و[LICENSES](docs/legal/THIRD_PARTY_LICENCES.md)، و[PROVENANCE.md](docs/legal/PROVENANCE.md).

<a id="independent-project-notice"></a>

## إشعار المشروع المستقل

Ferris IDEA مشروع بحثي مستقل. وهو غير تابع لـ JetBrains أو فريق ArtCraft، ولا يؤيدانه ولا يرعيانه. JetBrains وIntelliJ IDEA وDataGrip
علامات تجارية لشركة JetBrains s.r.o.؛ وArtCraft علامة تجارية لـ ArtCraft Team. وجميع الأسماء الأخرى علامات تجارية لأصحابها.

<a id="acknowledgements"></a>

## شكر وتقدير

تأتي خرائط المفاتيح وملفات السمات وأيقونات المجالات المفتوحة من IntelliJ Platform، إصدار المجتمع (Apache-2.0)، وخط المحرر هو
JetBrains Mono، والألوان هي ألوان Nord. القائمة الكاملة: [شكر وتقدير](docs/HOW_IT_IS_MADE.md#acknowledgements) (بالإنجليزية).

</div>
