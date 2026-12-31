<!-- translation-of: README.md blob: 21e114fb9717165a1e8b293ba9000b9d3d171666 review: needed -->
<!-- Bu dosya README.md dosyasının Türkçe çevirisidir. İkisi birbirinden farklı olduğunda İngilizce sürüm geçerlidir. Üstteki satır, hangi İngilizce sürümün (Git blob) çevrildiğini kaydeder. -->
<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/design/assets/ferris-idea-banner.svg">
    <img src="docs/design/assets/ferris-idea-banner-light.svg" width="100%" alt="Ferris IDEA. Your IDE. Your database. Your model. (Senin IDE'n. Senin veritabanın. Senin modelin.) Rust ile yazılmış yerel IDE, yerleşik SQL istemcisi, kendi yapay zekânı getir. Metnin yanında, şematik bir düzenleyici penceresinin önünde Ferris IDEA'nın yengeç simgesi.">
  </picture>
</p>

<h1 align="center">Ferris IDEA</h1>

<p align="center">
  Rust ile yazılmış, yerleşik SQL istemcisi olan açık kaynaklı bir IDE.<br>
  Bağladığın yapay zekâ ajanları, verdiğin yetkiler altında aynı işlemleri kullanır.
</p>

<p align="center">
  <b>Hedef: IntelliJ IDEA Ultimate'ın kapsamı. 57 özellik alanının 53'ü yan yana karşılaştırıldı.</b>
</p>

<p align="center">
  <a href="https://github.com/DamienDrash/ferris-idea/releases/latest"><img alt="En yeni sürüm" src="https://img.shields.io/github/v/release/DamienDrash/ferris-idea?style=flat-square&label=release&color=88C0D0"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml"><img alt="Açık deponun CI'ı" src="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="#license"><img alt="Lisans: Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-4C566A?style=flat-square"></a>
  <a href="#install"><img alt="Masaüstü penceresi macOS'ta, Apple Silicon üzerinde doğrulandı" src="https://img.shields.io/badge/verified%20on-macOS%20(Apple%20Silicon)-4C566A?style=flat-square"></a>
  <a href="#connect-your-agent"><img alt="MCP sunucusu" src="https://img.shields.io/badge/MCP-server-4C566A?style=flat-square"></a>
</p>

<p align="center">
  <a href="#try-it-in-the-browser">Dene</a> ·
  <a href="#install"><b>Kurulum</b></a> ·
  <a href="https://damiendrash.github.io/ferris-idea/tr/"><b>Belgeler</b></a> ·
  <a href="#status">Durum</a> ·
  <a href="#connect-your-agent">Ajan bağla</a> ·
  <a href="#contributing">Katkıda bulun</a> ·
  <a href="#support-ferris-idea">Sponsor ol</a>
</p>

<!-- language-switcher -->
<p align="center">
  <a href="README.md" lang="en">English</a> ·
  <a href="README.ar.md" lang="ar">العربية</a> ·
  <a href="README.bg.md" lang="bg">Български</a> ·
  <a href="README.de.md" lang="de">Deutsch</a> ·
  <a href="README.es.md" lang="es">Español</a> ·
  <a href="README.fr.md" lang="fr">Français</a> ·
  <a href="README.it.md" lang="it">Italiano</a> ·
  <a href="README.ru.md" lang="ru">Русский</a> ·
  <b>Türkçe</b> ·
  <a href="README.zh-CN.md" lang="zh-CN">简体中文</a>
</p>
<!-- /language-switcher -->

> [!NOTE]
> Bu, İngilizce [README.md](README.md) dosyasının Türkçe çevirisidir; farklılık olduğunda İngilizce metin geçerlidir. Çeviri geride kalabilir.
> Çeviri yapay zekâ yardımıyla hazırlandı ve henüz anadili Türkçe olan biri tarafından gözden geçirilmedi; düzeltmeler pull request olarak
> memnuniyetle karşılanır ([CONTRIBUTING.md](CONTRIBUTING.md), İngilizce).

> [!WARNING]
> **Yalnızca iki iş akışı için kararlı (stable):** Python, JavaScript, TypeScript, Java veya SQL ile bir proje ve PostgreSQL ya da MySQL
> üzerinde SQL. Pencere yalnızca Apple Silicon'lu macOS'ta doğrulandı. Kod neredeyse tamamen yapay zekâ ajanları tarafından yazıldı ve hiçbir
> insan tamamını okumadı. Dış güvenlik incelemesi yapılmadı.
> [Ne çalışıyor, ne eksik](#status)

<p align="center">
  <img src="docs/images/hero-dark.webp" width="100%" alt="Küçük bir Python projesi açık Ferris IDEA penceresi: solda Project ağacı, düzenleyici pricing.py içindeki bir kesme noktasında durmuş, discount ve goods değerleri kodun yanında; sağda AI Chat'te bir demo ajanının tek bir dosyayı düzenleme isteği, diff'i ve Don't allow, Don't allow, tell why… ile Allow once düğmeleri; altta üç yığın çerçevesi ve discount, goods, lines değişkenleriyle Debug araç penceresi">
</p>

<p align="center"><sub>Bir kesme noktasında duran Python programı ve yanıtını bekleyen bir ajan düzenlemesi. 2026-12-27 tarihinde v1.16.0 kaynak kodunun hata ayıklama derlemesiyle ekran dışında çizildi. Proje ve ajan uydurmadır.</sub></p>

Ferris IDEA bir masaüstü IDE'dir: düzenleyici, kod analizi, yeniden düzenleme (refactoring), hata ayıklayıcı, Git, veritabanı araçları, HTTP
istemcisi ve terminal tek bir yerel pencerede. Fiyatı, hesabı ve lisans denetimi yoktur.

Aynı işlemler [MCP](https://modelcontextprotocol.io/) araçlarıdır. Claude Code gibi bir ajan, bir sembolü yeniden adlandırabilir, bir kesme
noktasında durabilir ya da SQL çalıştırabilir; bunu kabuk (shell) yerine IDE üzerinden yapar. Bir şeyi değiştiren her araç, verdiğin bir
yetkiyi denetler.

<sub>Bağımsız proje: JetBrains ile bağlantılı değildir, onun tarafından onaylanmaz veya desteklenmez. Tam bildirim: <a href="#independent-project-notice">Bağımsız proje bildirimi</a>.</sub>

<a id="try-it-in-the-browser"></a>

## Tarayıcıda Deneyin

[Düzenleyiciyi örnek bir projeyle açın](https://damiendrash.github.io/ferris-idea/try/) (İngilizce): kurulum ve hesap gerekmez.
Java, Python ve başka dosyaları düzenleyin, projede arama yapın ve sayfanın içindeki bir SQLite veritabanında SQL çalıştırın.
Bu, IDE’nin tamamı değildir: terminal, derleme, hata ayıklayıcı, dil sunucusu, Git ve yapay zeka ajanı yoktur, kendi
dosyalarınızı da açamazsınız. Yazdıklarınız sayfayı kapattığınızda kaybolur.

<a id="install-in-one-line"></a><a id="platforms-and-requirements"></a>
<a id="install"></a>

## Kurulum

Apple Silicon ve Intel üzerinde macOS, imzalı ve noter onaylı. Intel Mac'ler için indirme Deneysel
durumdadır: bir katkıda bulunan, deneme derlemesini macOS 15.8.5 çalıştıran bir MacBook Pro (15,1)
üzerinde denedi; kendi donanımımızda denenmedi.

```sh
brew install --cask damiendrash/tap/ferris-idea
```

| Sistem | Ne elde edersin |
|---|---|
| Homebrew olmadan macOS | [en yeni sürümdeki](https://github.com/DamienDrash/ferris-idea/releases/latest) DMG |
| Linux, x86_64 ve aarch64 | [en yeni sürümdeki](https://github.com/DamienDrash/ferris-idea/releases/latest) AppImage, Debian paketi veya arşiv; imzasız; pencere gerçek bir Linux masaüstünde doğrulanmadı |
| Windows 11, x64 | imzasız bir ZIP, yükleyicisiz [bir önizleme](https://damiendrash.github.io/ferris-idea/start/windows-preview/) (İngilizce) |
| Konteyner, penceresiz | `docker run -i --rm -v "$PWD:/workspace" ghcr.io/damiendrash/ferris-idea` klasör için MCP sunucusunu başlatır |
| Telefon ve tablet | bilgisayarına bağlanan uygulamalar, [Deneysel](https://damiendrash.github.io/ferris-idea/guides/remote/phone-and-tablet/) (İngilizce); [iPhone betası](https://damiendrash.github.io/ferris-idea/tr/start/install/#iphone) |

Her sistem için komutlar ve indirilen dosyanın nasıl denetleneceği:
[Ferris IDEA'yı kur](https://damiendrash.github.io/ferris-idea/tr/start/install/). Ardından
[İlk on dakikan](https://damiendrash.github.io/ferris-idea/start/first-ten-minutes/) (İngilizce) sayfasını izle. Dil sunucuları ve hata ayıklama
bağdaştırıcıları (debug adapter) dahil değildir; eksik olanın kurulum komutunu Ferris IDEA söyler.

<a id="whats-new"></a><a id="whats-new-in-15"></a>

## 1.20'deki yenilikler

2026-12-30'da yayımlandı.

- Yeni Overview sekmesi projelerinizi ajan görevleriyle listeler: durum, son mesaj, değişiklikler, denetimler ve maliyet.
- Genel bakış sizi bekleyen her istekle başlar; bir komuta orada bir kez izin verilebilir.
- Commit penceresindeki Rollback dosyaları adlarıyla gösterir ve önce metinlerini Local History'de saklar.
- Silinen bir dosya proje ağacında üstü çizili satırını korur; bir düğme onu geri getirir.
- Commit penceresi, Git günlüğü, dallar ve kapsayıcılar Almanca, Basitleştirilmiş Çince ve Bulgarcadır.
- Ayarlardaki kısayolların, eklentilerin ve güvenilen konumların satırlarında fare ve klavye için düğmeler vardır.
- Search Everywhere sonucunu tek tıklama açar.

Sade bir dille: [Yenilikler](https://damiendrash.github.io/ferris-idea/whats-new/) (İngilizce). Tüm değişiklikler:
[CHANGELOG.md](CHANGELOG.md) (İngilizce).

<a id="development-status"></a>
<a id="status"></a>

## Durum

**Çalışıyor** (Works), uygulanmış, test edilmiş ve bugün kullanılabilir demektir, cilalanmış demek değildir. **Deneysel** (Experimental),
uygulanmış ama eksik veya kararsız demektir. **Geliştiriliyor** (In progress), bazı parçaların var olduğu anlamına gelir: onlara henüz güvenme.

Linux'taki pencere, kendi barındırdığın sunucu, proje odaları ve telefon ile tablet uygulamaları **Deneysel**
(Experimental) durumdadır. Verilerin veya güvenliğin onlara bağlı olduğu yerde henüz güvenme: Linux'taki pencere yalnızca
sanal ekranlarda ve sanal makinelerde görüldü, sunucu bağımsız bir güvenlik incelemesinden geçmedi ve uygulamaların
sürüm dosyaları gerçek bir cihaza yüklenmedi.

Pencerenin yalnızca bazı bölümleri ekran okuyuculara tanımlanıyor. 1.6 sürümünden sonra eklenenler henüz yan yana karşılaştırılmadı. Bilinen
her eksik: [Durum ve bilinen sınırlar](https://damiendrash.github.io/ferris-idea/start/status-and-limits/) (İngilizce).

<a id="highlights"></a><a id="features"></a>
<a id="what-you-can-do"></a>

## Neler yapabilirsin

**Kod yaz.** Tamamlama, incelemeler (inspections), hızlı düzeltmeler ve dosyalar arası yeniden adlandırma veya ayıklama; Python, JavaScript,
TypeScript, Java, Kotlin, SQL, Go, Rust, C, C++, PHP, Ruby, HTML ve CSS için. **Çalışıyor.**
[Kodu yeniden düzenle ve biçimlendir](https://damiendrash.github.io/ferris-idea/guides/project/edit-and-refactor/) (İngilizce)

**Verilerle çalış.** SQL konsolu, sonuç tablosunda düzenleme, ER diyagramları, sorgu planları ve iki şemayı karşılaştırıp geçiş betiğini yazan
bir araç. PostgreSQL, MySQL, MariaDB ve SQLite üzerinde **Çalışıyor**.
[Ferris IDEA'yı SQL istemcisi olarak kullan](https://damiendrash.github.io/ferris-idea/guides/databases/sql-client/) (İngilizce) ·
[Diğer sistemler](https://damiendrash.github.io/ferris-idea/guides/databases/systems/) (İngilizce)

<p align="center">
  <img src="docs/images/database.webp" width="100%" alt="customers ile orders tablolarını birleştiren bir SQL dosyası açık Ferris IDEA penceresi; altında customer, city, orders ve spent sütunlarında beş satırlık sonuç tablosu, sağda ise bir SQLite şema ağacıyla Database araç penceresi: dört tablo, orders tablosunun sütunları, anahtarları ve dizinleri ile bir görünüm">
</p>

<p align="center"><sub>Uydurma bir SQLite veritabanında SQL, sonuç tablosu ve şema ağacı. 2026-12-27 tarihinde v1.16.0 kaynak kodunun hata ayıklama derlemesiyle ekran dışında çizildi.</sub></p>

**Hata ayıkla ve test et.** Koşullu kesme noktaları, kodun yanında değerler, Java için hot swap ve test sonuçları ağacı. **Çalışıyor.**
[Bir programda hata ayıkla](https://damiendrash.github.io/ferris-idea/guides/run-debug/debug/) (İngilizce)

**Git kullan.** Diff'li commit'ten rebase'e ve üç bölmeli çakışma çözümüne kadar: **Çalışıyor.** Bir satırı hangi ajanın yazdığını görmek:
**Deneysel.**
[Değişiklikleri commit et](https://damiendrash.github.io/ferris-idea/guides/vcs/git/) (İngilizce) ·
[Bir ajanın hangi satırları yazdığını gör](https://damiendrash.github.io/ferris-idea/guides/vcs/line-authors/) (İngilizce)

**Daha uzağa uzan.** HTTP istemcisi ve terminal: **Çalışıyor.** Konteynerler, Kubernetes, SSH üzerinden projeler ve profil çıkarıcı:
**Deneysel.** [SSH üzerinden çalış](https://damiendrash.github.io/ferris-idea/guides/remote/ssh/) (İngilizce) ·
[Konteynerler](https://damiendrash.github.io/ferris-idea/guides/remote/containers/) (İngilizce)

**Ajanlarla çalış.** macOS'ta Claude Code'u ve diğer ajanları pencerede çalıştır, yazdıklarını parça parça (hunk) incele. Aynı biletlerde
onlarla planlama yap. **Deneysel.**
[Ajanlar](https://damiendrash.github.io/ferris-idea/guides/ai/agents/) (İngilizce) ·
[Değişiklikleri incele](https://damiendrash.github.io/ferris-idea/guides/ai/review-changes/) (İngilizce) ·
[Biletler](https://damiendrash.github.io/ferris-idea/guides/planning/tickets/) (İngilizce)

<a id="what-an-agent-can-do-with-it"></a><a id="try-it-in-five-minutes"></a><a id="what-an-agent-can-use"></a>
<a id="connect-your-agent"></a>

## Ajanını bağla

Ferris IDEA macOS'ta kuruluyken onu Claude Code'a ekle. Açık bir pencere gerekmez:

```sh
claude mcp add ferris-idea -- /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea mcp /path/to/project
```

Diğer sistemler ve MCP istemcileri:
[Bir yapay zekâ ajanı bağla](https://damiendrash.github.io/ferris-idea/tr/start/connect-an-agent/). Proje Claude Code ile test ediliyor; diğer
istemcilerin çalışması bekleniyor.

<a id="what-keeps-you-in-control"></a>

Okumaya baştan izin verilir; adları genellikle gizli bilgi içeren dosyalar bunun dışındadır. Bir değişiklik yetki gerektirir ve ret hangisinin
eksik olduğunu söyler:

```console
$ ferris-idea call ~/shop copy_file '{"path":"app.py","target_dir":".","new_name":"copy.py","dry_run":false}'
error: not granted: this workspace does not grant agents the `write` right (create, change, move or
delete files of the workspace); nobody was asked. Only the user can grant it: …
```

Yetkiyi kendi ayar klasöründe verirsin. Projedeki bir dosya bir ajana hiçbir zaman bir şey vermez. Bir proje için 21, bir veritabanı bağlantısı
için 4 yetki vardır ve bir şeyi değiştiren her çağrı yerel bir günlükte bir satır bırakır.
[Ajanlara yetki ver](https://damiendrash.github.io/ferris-idea/guides/ai/rights/) (İngilizce)

<a id="what-the-model-does-not-cover"></a><a id="what-leaves-your-machine"></a>

> [!CAUTION]
> **`run` yetkisi vermeden önce bunu oku.** Güvendiğin bir projede `run` yetkili bir ajan, programları senin kullanıcınla, korumalı alan
> (sandbox) olmadan başlatır. Gizli bilgiler yalnızca dosya adından tanınır. Bir ajanın okuduğu her şey, bir veritabanının satırları dahil,
> modelinin sağlayıcısına gider.
> [Bilinen her sınır](https://damiendrash.github.io/ferris-idea/explanation/security-and-privacy/#known-limits) (İngilizce)

Ferris IDEA 508 MCP aracı sunar. v1.20.1 ile 2026-12-31'da sayıldı. Sayı derinlik hakkında bir şey söylemez:
[tüm araçlar ve yetkileri](https://damiendrash.github.io/ferris-idea/reference/mcp-tools/) (İngilizce).

<a id="use-it-or-not-yet"></a>

## Şimdi kullanmalı mı

**Şu durumlarda Ferris IDEA'yı dene**

- kod ve veritabanlarıyla IntelliJ tarzında, açık kaynaklı tek bir yerel pencerede çalışmak istiyorsan;
- ajanlarla geliştiriyorsan ve onların kabuk yerine hata ayıklayıcı, veritabanı oturumu ve yeniden düzenlemeler kullanmasını istiyorsan;
- ajanların spesifikasyonlardan yazdığı bir kod tabanını okumak istiyorsan;
- Apple Silicon'lu macOS'ta çalışıyorsan ya da Linux'ta çalışıp orada henüz doğrulanmamış bir pencereyi kabul ediyorsan.

**Şu durumlarda henüz kullanma**

- yıllarca günlük kullanımla kanıtlanmış bir IDE'ye ya da iki kararlı iş akışı dışındaki bir dilde pürüzsüzlüğe ihtiyacın varsa;
- Windows kullanıyorsan ve imzasız bir önizlemeden fazlasına ihtiyacın varsa;
- tam ekran okuyucu desteğine ihtiyacın varsa;
- bir ajan ile makinen arasında denetlenmiş bir güvenlik sınırına ihtiyacın varsa.

<a id="parity-and-beyond"></a><a id="ferris-idea-and-openidea"></a><a id="what-it-costs-compared"></a>
<a id="how-it-compares"></a>

## Karşılaştırma

IntelliJ IDEA Ultimate'ın kapsamı bir özellik alanları listesi olarak yazıldı. Bu sayfanın başındaki sayı, Ferris IDEA'nın özgününün yanında
çalıştırılıp farkların kaydedildiği alanların sayısıdır:
[IntelliJ IDEA ile eşdeğerlik](https://damiendrash.github.io/ferris-idea/explanation/parity/) (İngilizce). Fiyatlar, koşullar ve diğer açık
kaynaklı IDE'ler: [Karşılaştırma](https://damiendrash.github.io/ferris-idea/explanation/comparison/) (İngilizce); tüm kaynaklar
[docs/COMPARISON.md](docs/COMPARISON.md) dosyasında (İngilizce).

<a id="configuration-and-files"></a><a id="faq"></a>
<a id="documentation"></a>

## Belgeler

- **Başlangıç:** [kurulum](https://damiendrash.github.io/ferris-idea/tr/start/install/), [ilk on dakika](https://damiendrash.github.io/ferris-idea/start/first-ten-minutes/) (İngilizce), [güncelleme ve kaldırma](https://damiendrash.github.io/ferris-idea/start/update-and-uninstall/) (İngilizce)
- **Veritabanları:** [bağlanma](https://damiendrash.github.io/ferris-idea/guides/databases/connect/) (İngilizce), [sorgulama ve düzenleme](https://damiendrash.github.io/ferris-idea/guides/databases/query-and-edit/) (İngilizce)
- **Ekip için barındırma:** [sunucuyu kur](https://damiendrash.github.io/ferris-idea/guides/self-hosting/install-the-server/) (İngilizce)
- **Başvuru:** [kısayollar](https://damiendrash.github.io/ferris-idea/reference/keyboard-shortcuts/), [komut satırı](https://damiendrash.github.io/ferris-idea/reference/cli/), [yapılandırma dosyaları](https://damiendrash.github.io/ferris-idea/reference/file-formats/) (hepsi İngilizce)
- **Sor:** [sorular ve yanıtlar](https://damiendrash.github.io/ferris-idea/tr/faq/) ya da [bir issue](https://github.com/DamienDrash/ferris-idea/issues). Sohbet kanalı ve destek sözü yoktur.
- **Geliştiriciler için:** [ARCHITECTURE.md](ARCHITECTURE.md), [tüm belgeler](docs/README.md), [yol haritası](ROADMAP.md), [1.0'dan beri neyin sabit kaldığı](docs/STABILITY.md) (hepsi İngilizce)

<a id="the-story"></a><a id="who-decides"></a>
<a id="how-it-is-built"></a>

## Nasıl yapılıyor

Spesifikasyonları, kodu ve testleri yapay zekâ ajanları yazar ve inceler. Özel bir kişi olan proje bakımcısı, kapsama,
yayımlamaya ve güvenliği zayıflatacak her şeye karar verir. Kural, her özelliğin önce bir spesifikasyonu olması ve tescilli bir özelliğin
yalnızca spesifikasyondan geliştirilmesidir. Bunun nasıl işlediği, sınırları, geçmişi ve ölçülen sayılar:
[Ferris IDEA nasıl yapılıyor](docs/HOW_IT_IS_MADE.md) (İngilizce).

Geliştirme özel bir çalışma deposunda yapılır. Bu depo, ondan geliştirme geçmişi olmadan dışa aktarımlar alır. Herkese açık bir issue olmayan
her konu için iletişim: proje bakımcısı (e-posta adresi [İngilizce README](README.md#who-decides) dosyasında). Güvenlik bildirimleri: [SECURITY.md](SECURITY.md) (İngilizce).

<a id="build-from-source"></a>
<a id="contributing"></a>

## Katkıda bulunma

Issue'lar, yeniden üretme adımları, çeviriler ve güvenlik bildirimleri memnuniyetle karşılanır. Dışarıdan gelen kod,
[Katkıda Bulunan Lisans Sözleşmesi](docs/legal/CLA.md)'ni kabul ettikten sonra birleştirilir. Önce [CONTRIBUTING.md](CONTRIBUTING.md) ve
[araştırma sınırlarını](docs/legal/RESEARCH_BOUNDARIES.md) oku. Programın nasıl derleneceği:
[Kaynaktan derleme](CONTRIBUTING.md#build-from-source) (İngilizce).

<a id="support-ferris-idea"></a>

## Ferris IDEA'yı destekle

Ferris IDEA herkes için açık kaynaklı ve ücretsiz kalır ve **sponsorluk IDE'de hiçbir şeyin kilidini açmaz**.
[GitHub Sponsors](https://github.com/sponsors/DamienDrash) kod imzalama, test makineleri ve kodun çoğunun yazılıp incelendiği yapay zekâ
kotaları için harcanır. Bir yıldız ya da bir hata bildirimi de yardımcı olur.

<a id="license"></a>

## Lisans

Ferris IDEA, [Apache License 2.0](LICENSE.md) (SPDX `Apache-2.0`) altında açık kaynaklıdır. Kısaca: ticari kullanım dahil her amaçla
kullanabilir, derleyebilir, değiştirebilir ve aktarabilirsin. Senden bir kopya alan kişi onunla birlikte lisansı ve [NOTICE](NOTICE) dosyasını
da almalı, değiştirilen dosyalar değiştirildiklerini belirtmelidir. Lisans, her katkıda bulunandan bir patent lisansı içerir. Lisans veren
[LICENSING.md](LICENSING.md) dosyasında belirtilmiştir; iletişim: bkz. [İngilizce README](README.md#license). Bu paragraf bir özettir, koşulların
kendisi değildir: lisans metni belirleyicidir. 2026-11-25'ten önce yayımlanan sürümler PolyForm Shield License 1.0.0 altındaydı.

Ferris IDEA, yasaların izin verdiği ölçüde, olduğu gibi ve garantisiz sunulur (lisans, 7. ve 8. bölümler). Onunla açtığın şeylerin yedeklerini
tut.

Ad ve logo lisans kapsamında değildir: [TRADEMARKS.md](TRADEMARKS.md), projenin bunların nasıl kullanılmasını istediğini anlatır. “Ferris IDEA”
tescilli bir ticari marka değildir. Üçüncü taraf parçalar kendi lisanslarını korur: [NOTICE](NOTICE),
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md), [LICENSES](docs/legal/THIRD_PARTY_LICENCES.md) ve
[PROVENANCE.md](docs/legal/PROVENANCE.md).

<a id="independent-project-notice"></a>

## Bağımsız proje bildirimi

Ferris IDEA bağımsız bir araştırma projesidir. JetBrains veya ArtCraft ekibiyle bağlantılı değildir; onlar tarafından onaylanmaz ve
desteklenmez. JetBrains, IntelliJ IDEA ve DataGrip, JetBrains s.r.o. şirketinin ticari markalarıdır; ArtCraft, ArtCraft Team'in ticari
markasıdır. Diğer tüm adlar sahiplerinin ticari markalarıdır.

<a id="acknowledgements"></a>

## Teşekkürler

Açık alanların tuş haritaları, tema dosyaları ve simgeleri IntelliJ Platform topluluk sürümünden (Apache-2.0) gelir, düzenleyici yazı tipi
JetBrains Mono'dur ve renkler Nord'un renkleridir. Tam liste: [Teşekkürler](docs/HOW_IT_IS_MADE.md#acknowledgements) (İngilizce).
