<!-- translation-of: README.md blob: 9aaaf267d51ca5b8f81f50021c4860d08433c3e3 review: needed -->
<!-- Bu dosya README.md dosyasının Türkçe çevirisidir. İkisi birbirinden farklı olduğunda İngilizce sürüm geçerlidir. Üstteki satır, hangi İngilizce sürümün (Git blob) çevrildiğini kaydeder. -->
<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/design/assets/ferris-idea-banner.svg">
    <img src="docs/design/assets/ferris-idea-banner-light.svg" width="100%" alt="Ferris IDEA banner'ı: Your IDE. Your database. Your model. (Senin IDE'n. Senin veritabanın. Senin modelin.) Yerleşik SQL istemcisi olan, Rust ile yazılmış yerel bir IDE; yapay zekâyı sen getirirsin. Metnin yanında, şematik bir editör penceresinin önünde Ferris IDEA'nın yengeç simgesi.">
  </picture>
</p>

<h1 align="center">Ferris IDEA</h1>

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

<p align="center">
  Yerleşik SQL istemcisi olan, Rust ile yazılmış yerel bir IDE: sen ve seçtiğin yapay zekâ birlikte yazılım geliştirirsiniz.
</p>

<p align="center">
  <a href="#development-status"><img alt="Aşama: stable" src="https://img.shields.io/badge/stage-stable-A3BE8C?style=flat-square"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml"><img alt="Açık deponun CI'ı" src="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/releases/latest"><img alt="En yeni sürüm" src="https://img.shields.io/github/v/release/DamienDrash/ferris-idea?style=flat-square&label=release&color=88C0D0"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/releases"><img alt="Tüm sürümlerin indirme sayısı" src="https://img.shields.io/github/downloads/DamienDrash/ferris-idea/total?style=flat-square&label=downloads&color=88C0D0"></a>
  <a href="#license"><img alt="Lisans: Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-4C566A?style=flat-square"></a>
  <a href="#platforms-and-requirements"><img alt="Masaüstü penceresi macOS'ta, Apple Silicon üzerinde doğrulandı" src="https://img.shields.io/badge/desktop-macOS%20(Apple%20Silicon)-4C566A?style=flat-square"></a>
  <a href="#what-an-agent-can-do-with-it"><img alt="MCP sunucusu" src="https://img.shields.io/badge/MCP-server-4C566A?style=flat-square"></a>
  <br>
  <a href="https://registry.modelcontextprotocol.io/v0/servers?search=io.github.DamienDrash/ferris-idea"><img alt="Resmî MCP Registry: io.github.DamienDrash/ferris-idea" src="https://img.shields.io/badge/MCP%20Registry-io.github.DamienDrash%2Fferris--idea-4C566A?style=flat-square"></a>
  <a href="https://lobehub.com/mcp/damiendrash-ferris-idea"><img alt="LobeHub MCP'de listeleniyor" src="https://lobehub.com/badge/mcp/damiendrash-ferris-idea"></a>
  <a href="https://glama.ai/mcp/servers/DamienDrash/ferris-idea"><img alt="Glama'da DamienDrash/ferris-idea MCP sunucusu" src="https://glama.ai/mcp/servers/DamienDrash/ferris-idea/badges/score.svg"></a>
  <a href="https://mcpservers.org/servers/damiendrash/ferris-idea"><img alt="mcpservers.org'da listeleniyor" src="https://mcpservers.org/badge.svg"></a>
  <a href="https://github.com/jaywcjlove/awesome-mac#ide"><img alt="Awesome Mac'te IDE'ler arasında listeleniyor" src="https://img.shields.io/badge/Awesome%20Mac-listed-4C566A?style=flat-square"></a>
  <a href="https://github.com/zed-industries/awesome-gpui#developer-tools"><img alt="Awesome GPUI'de geliştirici araçları arasında listeleniyor" src="https://img.shields.io/badge/Awesome%20GPUI-listed-4C566A?style=flat-square"></a>
  <a href="https://scorecard.dev/viewer/?uri=github.com/DamienDrash/ferris-idea"><img alt="OpenSSF Scorecard" src="https://api.scorecard.dev/projects/github.com/DamienDrash/ferris-idea/badge"></a>
  <a href="https://www.bestpractices.dev/projects/17348"><img alt="OpenSSF Best Practices" src="https://www.bestpractices.dev/projects/17348/badge"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/actions/workflows/reuse.yml"><img alt="REUSE uyumluluk denetimi" src="https://github.com/DamienDrash/ferris-idea/actions/workflows/reuse.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/DamienDrash/ferris-idea"><img alt="GitHub yıldızları" src="https://img.shields.io/github/stars/DamienDrash/ferris-idea?style=flat-square&color=4C566A"></a>
  <a href="https://github.com/sponsors/DamienDrash"><img alt="GitHub'da sponsor ol" src="https://img.shields.io/github/sponsors/DamienDrash?style=flat-square&label=sponsor&color=4C566A"></a>
</p>

<p align="center">
  <a href="#what-an-agent-can-do-with-it">Yapay zekâ harness'ı</a> ·
  <a href="#install">Kurulum</a> ·
  <a href="#try-it-in-five-minutes">Dene</a> ·
  <a href="#features">Özellikler</a> ·
  <a href="#development-status">Durum</a> ·
  <a href="docs/COMPARISON.md">Karşılaştırma (İngilizce)</a> ·
  <a href="#the-story">Hikâye</a> ·
  <a href="#build-from-source">Derleme</a> ·
  <a href="https://damiendrash.github.io/ferris-idea/">Web sitesi</a> ·
  <a href="docs/README.md">Belgeler (İngilizce)</a> ·
  <a href="#support-ferris-idea"><b>Sponsor ol</b></a>
</p>

<p align="center">
  <img src="docs/images/shot-1-hero-dark.png" width="100%" alt="Küçük bir Java projesi açık Ferris IDEA penceresi: solda Project ağacı, editör Warehouse.java içindeki bir kesme noktasında durmuş ve değişken değerleri kodun yanında görünüyor; altında iki yığın çerçevesi (stack frame) ve batch, ordered, item, fresh, this ve items değişkenleriyle Debug araç penceresi">
</p>

<p align="center"><sub>Bir kesme noktasında duran Java programı, satır içi değerler ve Debug araç penceresiyle · demo projesi · Ferris IDEA Dark teması · <code>970f18e3</code> commit'inin debug derlemesi, 2026-11-14</sub></p>

Ferris IDEA, Rust ile yazılmış bir masaüstü IDE'dir: editör, dil sunucuları üzerinden kod analizi
(code insight), hata ayıklayıcı, Git, veritabanı araçları, HTTP istemcisi ve terminal tek bir
pencerede. Aynı zamanda bizim **IDE AI harness** (IDE için yapay zekâ koşum takımı) dediğimiz şeydir:
işlemlerinin 400'den fazlası tipli MCP araçlarıdır. Böylece getirdiğin bir ajan bir sembolü yeniden
adlandırabilir, bir kesme noktasında durabilir ya da SQL çalıştırabilir; bunu bir kabuk (shell)
yerine IDE üzerinden yapar. Bir şeyi değiştiren her araç, çalışma alanı (workspace) başına verdiğin
18 yetkiden birini ya da bağlantı başına verdiğin bir veritabanı iznini denetler. İlk commit
2026-10-30 tarihlidir; kod neredeyse tamamen yapay zekâ ajanları tarafından yazıldı ve hiçbir insan
kodun tamamını okumadı. Kapsama ve onaylara tek bir insan proje sahibi karar verir; işlevsel hedef,
veritabanı araçları dahil IntelliJ IDEA Ultimate'ın kapsamıdır.

<sub>Bağımsız proje: JetBrains ile bağlantılı değildir, JetBrains tarafından onaylanmamış veya desteklenmemiştir. Tam bildirim: <a href="#independent-project-notice">Bağımsız proje bildirimi</a>.</sub>

> [!NOTE]
> Bu, İngilizce [README.md](README.md) dosyasının bir çevirisidir; ikisi farklı olduğunda İngilizce
> sürüm geçerlidir. Çeviri İngilizce sürümün gerisinde kalabilir; sayılar ve sürümler İngilizce
> sürüme göredir. Bu çeviri makine/yapay zekâ desteğiyle hazırlandı ve henüz anadili Türkçe olan biri
> tarafından gözden geçirilmedi; gözden geçirilmesi gerekiyor. Düzeltmeleri pull request olarak
> gönderebilirsin ([CONTRIBUTING.md](CONTRIBUTING.md)).

> [!WARNING]
> **İki iş akışı için stable aşaması (1.0 aşaması, v1.0.0'dan beri); güncel sürüm v1.8.0.** macOS'un
> Apple Silicon sürümü için imzalı ve noter onaylı (notarized) bir indirme
> [en yeni sürümde](https://github.com/DamienDrash/ferris-idea/releases/latest) bulunuyor; imzasız
> Linux paketleri de orada; Windows derlemesi yok. Pencere yalnızca Apple Silicon üzerinde macOS'ta
> doğrulandı. 57 özellik satırından 53'ü referansla yan yana karşılaştırıldı; aralarında 1.5'ten
> 1.8'e kadar gelen her yenilik olmak üzere birçok yeni özelliğin yalnızca otomatik testleri var.
> Harici bir güvenlik incelemesi yapılmadı. Bilinen tüm eksikler: [Geliştirme durumu](#development-status).

> [!TIP]
> **Ferris IDEA açık kaynak ve ücretsizdir, öyle de kalacak: abonelik yok, hesap yok, lisans denetimi
> yok.** Bir kuruluş için IntelliJ IDEA Ultimate lisansının liste fiyatı geliştirici başına yılda €719,
> on kişilik bir ekip için üç yılda €21,570'dir ([karşılaştırma](docs/COMPARISON.md), İngilizce).
> Ferris IDEA işine yarıyorsa [projeye sponsor olmayı](https://github.com/sponsors/DamienDrash)
> düşünebilirsin.

<a id="highlights"></a>
## Öne çıkanlar

Her satır bir durum sözcüğü taşır; sözcükler [Özellikler](#features) altında açıklanıyor.

- Dosyalar arasında yeniden adlandırma; değişken, sabit ve metot çıkarma (extract) ve satır içine
  alma (inline): **Works**
- Python, JavaScript ve TypeScript, Java ve Kotlin için kendi kurduğun dil sunucuları üzerinden
  tamamlama, tanılama, hızlı düzeltmeler (quick fix) ve gezinme: **Works**
- Altı bağdaştırıcıyla (adapter) DAP üzerinden hata ayıklayıcı; sonuç ağaçlı test çalıştırıcı: **Works**
- Durumdan rebase'e kadar Git, hook'larla birlikte: **Works**
- SQL konsolu, sonuç tablosu, veri düzenleme, şema ağacı, ER diyagramları, şema karşılaştırma ve
  sorgu planı, yan yana karşılaştırıldı: **Works**; canlı test edilen 13 veritabanı bağlayıcısı:
  **Experimental**
- Yukarıdakilerin hepsi, yetkilere bağlı olarak bir ajan için MCP araçları olarak: **Experimental**
- SSH üzerinden, arka ucu (backend) uzak makinede çalışan uzak projeler: **Experimental**
- İnsanların ve ajanların birlikte kullandığı List, Kanban, Scrum, Gantt ve Eisenhower panolu
  biletler (ticket): **Experimental**
- Claude Code'u ve diğer ajanları pencerede çalıştıran, varsayılan olarak değişikliklerden önce soran
  bir Agents sekmesi: **Experimental**
- Üründe hesap ve lisans denetimi yok; kodun statik okunmasında telemetri ya da güncelleme denetimi
  bulunmadı

<a id="use-it-or-not-yet"></a>
## Şimdi mi kullanmalı, yoksa henüz değil mi?

**Ferris IDEA'yı dene, eğer**

- ajanlar geliştiriyorsan ve bir kabuk yerine bir hata ayıklayıcı, bir veritabanı oturumu ve
  yeniden düzenlemelerle (refactoring) ne yaptıklarını görmek istiyorsan;
- ajanların yazdığı, önce spesifikasyonla ilerleyen bir kod tabanını okumak istiyorsan;
- Apple Silicon üzerinde macOS'ta çalışıyorsan (imzalı indirme veya Homebrew) ya da Linux'ta
  çalışıyor ve orada henüz doğrulanmamış bir pencereyi kabul ediyorsan.

**Henüz kullanma, eğer**

- günlük iş için bir IDE'ye ihtiyacın varsa;
- Windows kullanıyorsan (Windows derlemesi yok) ya da Linux kullanıyor ve doğrulanmış bir pencereye
  ihtiyaç duyuyorsan;
- bir ekran okuyucuya ihtiyacın varsa;
- bir ajan ile bilgisayarın arasında denetlenmiş (audit edilmiş) bir güvenlik sınırına ihtiyacın varsa.

<a id="what-it-costs-compared"></a>
## Karşılaştırmalı maliyet

| | Ferris IDEA | IntelliJ IDEA Ultimate | DataGrip | VS Code ve Copilot | Grok Build (eski adıyla Cursor) | Zed |
|---|---|---|---|---|---|---|
| Fiyat | **ücretsiz** | bireyler için yılda €199 (sonra €159, €119); kuruluşlar için kullanıcı başına yılda €719 | bireyler için yılda €109; kuruluşlar için €259; ticari olmayan kullanım için ücretsiz | editör ücretsiz; Copilot Pro $10, Business ayda koltuk başına $19 | Plus $8'dan Ultra $200'a kadar aylık; Teams koltuk başına $30'dan başlayarak | Personal $0; Pro $10; Business ayda koltuk başına $30 |
| Üç yıl, bir geliştirici | **€0** | €477 | €261 | $360 | $288 ile $1,080 arası | $0 ile $360 arası |
| Üç yıl, on kişilik ekip | **€0** | €21,570 | €7,770 | $6,840 | $10,800 | $0 ile $10,800 arası |
| Açık kaynak | **Apache-2.0** | hayır | hayır | kaynak kodu MIT, ürün bir Microsoft lisansı altında; Copilot hayır | hayır | GPL-3.0-or-later |
| Hesap | **yok** | abonelik için | abonelik için | Copilot için | evet | barındırılan yapay zekâ için |
| Telemetri | kodda **bulunmadı** | hata raporları dışında varsayılan olarak kapalı | ticari olmayan lisans altında toplanıyor | kapatılana kadar açık | *bilinmiyor* | kapatılabilir |
| Yapay zekâ | getirdiğin ajan ya da model, 447 MCP aracı veya kendi uç noktan (endpoint) üzerinden | JetBrains AI (AI Pro yılda €100), kendi anahtarların, ajanlar | IntelliJ IDEA gibi | Copilot, barındırılan | barındırılan | barındırılan veya kendi anahtarların |
| Veritabanı araçları | yerleşik; PostgreSQL ve MySQL üzerinde SQL **Works** | yerleşik | ürünün amacı | *denetlenmedi* | *denetlenmedi* | *denetlenmedi* |

Fiyatlar, planlar ve koşullar, satıcıların 3 Aralık 2026'da yayımladığı şekliyle: JetBrains için
mağazasının Almanya'da gösterdiği gibi KDV hariç avro, diğerleri için vergiler hariç ABD doları; üç
yıl, yıllık faturalandırmayla liste fiyatından; JetBrains'in 1 Şubat 2027'den itibaren geçerli olacağını
duyurduğu fiyatlar dahil değil. Sütunlar aynı şeyi satın almıyor: Ferris IDEA'nın fiyatına, parasını
kendin ödediğin yapay zekâ sağlayıcısı dahil değil. IntelliJ IDEA Ultimate'ın işlevsel kapsamını yeniden
oluşturmak projenin hedefi, tamamlanmış bir gerçek değil ([Geliştirme durumu](#development-status)).
Ferris IDEA'nın Windows derlemesi yok, penceresi yalnızca macOS'ta doğrulandı, ekran okuyucu desteği
yok, köklü IDE'lerinki gibi bir eklenti ekosistemi yok, özel destek yok ve kodunu hiçbir insan baştan
sona okumadı. Kaynaklarıyla birlikte her fiyat, All Products Pack, JetBrains AI, Eclipse ve Fleet:
**[docs/COMPARISON.md](docs/COMPARISON.md)** (İngilizce).

<a id="whats-new-in-15"></a>
## 1.5'teki yenilikler

1.3.0'dan 1.5.1'e kadarki sürümler (2026-11-24 ile 2026-12-01 arası) aşağıdaki özellikleri ekledi.
Her birinin otomatik testleri var; hiçbiri henüz yan yana karşılaştırmanın parçası değil, bu yüzden
hepsi **Experimental**. Tam listeler: [CHANGELOG.md](CHANGELOG.md) (İngilizce).

Animasyonlar, v1.5.1'in noter onaylı sürüm derlemesiyle bir demo projesinde kaydedildi. Bir betik
pencereyi kendi UI sürücüsü üzerinden yönetti ve her kare, pencerenin bir
`ferris-idea drive screenshot` görüntüsüdür; sonradan hiçbir şey çizilmedi veya düzenlenmedi. Nasıl
yapıldıkları: [docs/media/demos](docs/media/demos/README.md) (İngilizce).

<p align="center">
  <img src="docs/media/demos/tickets-boards.webp" width="100%" alt="Bir demo mağaza projesinde Tickets araç penceresinin animasyonu: bilet listesi, ardından proposed, ready, assigned ve in progress sütunlu Kanban panosu, backlog, sprint-3 grupları, burndown ve velocity çubuklarıyla Scrum panosu, kritik yolu ve gecikmiş olarak işaretlenmiş çubuklarıyla Gantt şeması ve Do now, Plan, Hand off ve Later çeyrekleriyle Eisenhower matrisi; seçili biletin alanları sağda görünür kalıyor">
</p>

<p align="center"><sub>Aynı 18 demo bileti üzerinde List, Kanban, Scrum, Gantt ve Eisenhower · <code>ferris-idea drive click id=tickets-view-…</code> · v1.5.1 sürüm derlemesi, Ferris IDEA Dark, IDE yakınlaştırması %80, 2026-12-01</sub></p>

- **Biletler ve panolar:** View › Tool Windows › Tickets, projenin biletlerini metin dosyaları
  olarak saklar ve bir liste ya da dört pano olarak gösterir: durum başına bir sütunla Kanban;
  backlog, iterasyon, burndown ve velocity ile Scrum; kritik yol ve gecikmiş öğelerle Gantt; ve öncelik
  ile aciliyete göre bir Eisenhower matrisi. Ajanlar aynı biletleri MCP üzerinden okur ve değiştirir
  (`ticket_board`, `ticket_scrum`, `gantt_schedule`, `ticket_eisenhower`); bir ajan önceliği veya bir
  planlama alanını değiştirirse, değişiklik pencerede senin onayını bekler.
- **Bileti taşıma:** Biletin ayrıntısındaki Move to, yalnızca durum tablosunun biletin bulunduğu
  yerden izin verdiği durumları sunar; Kanban panosunda bir kart başka bir sütuna sürüklenebilir de, ve
  reddedilen bir taşıma nedenini söyler. Sütunlar − ve + ile bir WIP sınırı alır.
- **Kelime kelime satır içi yapay zekâ önerileri:** ⌥→ sonraki kelimeyi, ⌘→ satırın geri kalanını, Tab
  hepsini alır. Tamamlama kendine ait bir model ve uç nokta kullanabilir, örneğin küçük bir yerel kod
  modeli, ve completions API'sinin fill-in-the-middle biçimini. Asistanı açıp bir uç nokta belirtene
  kadar hiçbir şey gönderilmez.
- **Zoom IDE:** ⌃⌥= ve ⌃⌥- her pencereyi bütün olarak %50 ile %200 arasında adım adım yakınlaştırır,
  ⌃⌥0 sıfırlar; yakınlaştırma %100 olmadığı sürece durum çubuğu onu gösterir.
- **Agents sekmesi** (AI Chat içinde): Claude Code ve ACP üzerinden ajanlar durumları, modları ve
  modelleriyle pencerede çalışır; daha önceki Claude Code oturumları Continue ile sürer. Yeni bir oturum,
  ajanın değişikliklerden önce soran modunda başlar; soru sormayan bir mod yalnızca senin seçimindir.
- **Send to Claude Code**, seçili satırları projeye bağlı Claude Code'a gönderir.
- **AI Chat:** "+" ve @ dosyaları, bir sembolün bildirimini, bir commit'i veya proje yapısını görünür
  çipler olarak ekler; Regenerate yeniden sorar, ‹ › yanıtlar arasında gezinir.
- **Run Anything** (Control'e iki kez basarak), **Search Everywhere'de komutlar** (`/fi` Tab, Files'ı
  açar) ve **proje kokpiti** (View › Tool Windows › Cockpit).
- **Capability registry (yetenek kaydı):** `ferris-idea capabilities` ve MCP aracı `capabilities`,
  her işlemi sabit bir kimlik, şemalar, etkiler ve yetkilerle listeler. Ayrıca her yetenek bir komut
  olarak da çağrılabilir: `ferris-idea <domain> <verb> --<option> <value>`, `--json` ile ve hata kodu
  başına bir çıkış durumuyla; Rust kütüphanesi `ferris-idea-sdk` aynı yetenekleri çağırır
  (**Experimental**, erken önizleme; kütüphanenin API'si değişecek).
- **Kurulum:** her sürümde macOS için bir Homebrew cask ve Linux paketleri (AppImage, Debian paketi,
  arşiv).

Animasyonlarla daha fazla yenilik: [What's New in 1.5](README.md#whats-new-in-15) (İngilizce).

<a id="what-an-agent-can-do-with-it"></a>
## Bir ajan bununla ne yapabilir?

**IDE AI harness**, kendi işlemlerini yapay zekâ ajanlarına tipli araçlar olarak sunan bir IDE için
kullandığımız terimdir: yeniden düzenlemeler, hata ayıklayıcı, veritabanı oturumları, sürüm kontrolü,
çalıştırma yapılandırmaları (run configuration), pencerenin kendisi.

Ferris IDEA'da bir şeyi değiştiren her araç senin verdiğin bir yetkiyi denetler, araçların bir kısmı
varsayılan olarak önce önizleme gösterir ve bir şeyi değiştiren her çağrı yerel bir günlükte (log) bir
satır bırakır. Ajanın döngüsü ve modeli dışarıda kalır: Ferris IDEA ne bir ajan ne de bir model içerir.
Araçları, denetimleri ve sınırlarını, ve izleyip doğruladığın pencereyi sağlar.

```mermaid
flowchart TB
    agent["Yapay zekâ ajanı<br/>herhangi bir MCP istemcisi, senin modelin"]
    you["Sen"]
    subgraph ide["Ferris IDEA"]
        mcp["MCP sunucusu<br/>stdio veya 127.0.0.1 üzerinde HTTP"]
        gate{"Yetki veya veritabanı<br/>izni verildi mi?<br/>Projeye güveniliyor mu?"}
        svc["IDE hizmetleri<br/>kod analizi · yeniden düzenleme · hata ayıklayıcı<br/>veritabanları · Git · çalıştırma · terminal"]
        win["Pencere<br/>editörler ve araç pencereleri"]
        log[("Değiştiren çağrıların günlüğü<br/>.ferris-idea/agent-log.jsonl")]
    end
    agent <-->|"araç çağrısı, sonuç veya ret"| mcp
    mcp --> gate
    gate -->|"evet"| svc
    gate -.->|"hayır: eksik yetkiyi söyler"| mcp
    svc --> win
    mcp -.->|"değiştiren her çağrı, reddedilenler de"| log
    you -->|"yetki verir, projelere güvenir"| gate
    you <-->|"izler, düzenler, doğrular"| win
```

<sub>Bir araç çağrısının izlediği yol. Dosya okumak ve önizlemeler yetki gerektirmez. Dry run (deneme çalıştırması) olan bir araç, çağrı aksini söylemedikçe önizleme gösterir. Kesikli çizgiler: her çağrı bu yolu izlemez. Kapının kapsamadığı şeyler <a href="#what-the-model-does-not-cover">Modelin kapsamadıkları</a> altında listeleniyor.</sub>

<a id="try-it-in-five-minutes"></a>
### Beş dakikada dene

```sh
cargo build -p ferris-idea
claude mcp add ferris-idea -- "$PWD/target/debug/ferris-idea" mcp /path/to/project
```

Başka herhangi bir MCP istemcisi için, aynı sunucu bir yapılandırma girdisi olarak:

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
> Proje Claude Code ile geliştiriliyor ve elle test ediliyor. `claude mcp add` satırı o istemcinin
> sözdizimidir. Diğer istemcilerin yukarıdaki girdiyle çalışması bekleniyor, ancak henüz test edilmediler.

| Giriş yolu | Komut veya adres | Durum |
|---|---|---|
| stdio üzerinden MCP, pencere olmadan | `ferris-idea mcp <directory> [--trust]` | Works |
| Bir kabuktan tek bir araç çağrısı | `ferris-idea call <directory> <tool> ['<json>']` | Works |
| Kaydedilmiş araç betiklerinin ajan kıyaslaması (benchmark), rapor JSON olarak | `ferris-idea agent-bench [<tasks folder>] [--out <file>]` | Experimental |
| Çalışan pencereden HTTP üzerinden MCP, editördeki kaydedilmemiş metninle birlikte | `http://127.0.0.1:<port>/mcp`, her başlatmada yeni bearer token | Experimental |
| Pencereyi bir kabuktan yönetmek: pencere komutları, işaretlenmiş öğelere tıklamalar, editörlere ve açılır pencerelere yazma, macOS'ta pencere ekran görüntüleri | `ferris-idea drive <verb> …` | Experimental |

HTTP üzerinden MCP varsayılan olarak kapalıdır. Onu Settings › Tools › AI Assistant › "Serve MCP to
local agents over HTTP" altında açarsın; yeniden başlatmaya gerek kalmadan hemen başlar. Çalışan
pencere bundan sonra HTTP adresini ve token'ı ayarlar klasöründeki `mcp-http/<pid>.json` dosyasına
yazar. Bu token'ı bir issue'ya veya bir sohbete yapıştırma. Sunucu yalnızca araç sunar: MCP
kaynakları (resources), istemler (prompts), sampling veya elicitation yok.

Bir ajanın bununla yaptıkları, beş adımda. Her araç bir kabuktan `ferris-idea call` ile denenebilir.

1. **Anlamsal bir önizleme.** `rename_symbol`, dosyalar arasında yapacağı düzenlemelerle yanıt verir;
   dry run onun varsayılanıdır.
2. **Kapı.** Aynı çağrı `"dry_run":false` ile ve `write` yetkisi olmadan reddedilir; ret mesajı
   eklenmesi gereken girdiyi söyler.
3. **Hata ayıklayıcı.** `set_breakpoint`, `debug_start` ve `debug_evaluate` bir programı bir satırda
   durdurur ve bir değişkenin değerini döndürür.
4. **Bir veritabanı.** Projenin tanımladığı bir bağlantı, sen izin verene kadar bir ajana hiçbir şey
   vermez. Güvenmediğin bir projede (`ferris-idea trust add ~/shop`) bağlantı açılmaz bile. Güvenilen
   bir projede ret mesajı eklenmesi gereken girdiyi söyler (programın gerçek, İngilizce çıktısı):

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

   Bu girdiyi ekledikten sonra sorgu tipli satırlar döndürür. Veriyi değiştiren bir ifade yalnızca
   önizlenir ve `apply: true` ile reddedilir, çünkü yalnızca okumaya izin verdin ve projenin bağlantı
   dosyası daha fazlasına izin vermiyor.
5. **Kayıt.** Bu çağrıların her biri, reddedilenler de dahil, çalışma alanının günlüğünde bir satır
   bıraktı. Satır uzunlukları ve sınıfları tutar, ifadenin kendisini asla tutmaz.

Daha fazla gerçek çıktı (sonucuyla sorgu, dosyalar, programlar, saklanan gizli bilgiler):
[Try It in Five Minutes](README.md#try-it-in-five-minutes) (İngilizce).

<a id="how-it-differs"></a>
### Farkı ne?

| Şununla karşılaştırıldığında | Fark |
|---|---|
| Sohbet paneli olan bir IDE | Orada asistan, IDE'nin içindeki bir özelliktir. Burada IDE ajanın aracıdır: herhangi bir harici ajan onu bir protokol üzerinden yönetir, sohbet paneli isteğe bağlıdır. |
| Dosyaları bir kabuk üzerinden düzenleyen bir ajan | Böyle bir ajan metin ve çıkış kodları görür. Burada projenin anlamını alır ("bu sembolü yeniden adlandır", "bunu kim çağırıyor", "bu satırda dur ve değişkeni oku") ve yetkiler kabuk komutu başına değil, işlem başınadır. |
| Bir dil sunucusu köprüsü | Bir köprü, bir dil sunucusunun kod hakkında bildiklerini açar. Burada araçlar ayrıca hata ayıklayıcıyı, veritabanlarını, sürüm kontrolünü, çalıştırma ve testi, HTTP istemcisini, konteynerleri ve uzak makineleri kapsar. |
| Dil sunucuları üzerine kurulu bir MCP araç takımı | Böyle bir araç takımı bir ajana pencere olmadan sembol düzeyinde araçlar verir. Ferris IDEA IDE'nin kendisidir: bir kişinin pencerede kullandığı işlemler, o kişi aynı pencereden izlerken. |

Bunlar tasarım farklarıdır. Ajanları ölçülebilir biçimde daha iyi yapıp yapmadıkları henüz
gösterilmedi; bir kıyaslama (benchmark) **Planned**.

<a id="what-an-agent-can-use"></a>
### Bir ajanın kullanabildikleri

Ajan yolu bir bütün olarak **Experimental**'dır: kullanılabilir, protokol testleriyle test edildi,
elle testler bekliyor. Bu, aynı özelliğin [Özellikler](#features) altında pencerede hangi duruma sahip
olduğundan bağımsız olarak her satır için geçerlidir. Pencere kısmen araçlarla yönetilebilir
(**Experimental**): pencere komutları, ekran görüntüleri ve etkilerini bildiren öğeler üzerinde
tıklamalar ve tuşlar.

Capability registry'nin alanlarına (domain) göre gruplandı: `ferris-idea capabilities <domain>`
bunları şemaları, etkileri ve yetkileriyle listeler. Her araç bir alandadır ve alanların toplamı
[Geliştirme durumu](#development-status) altında sayılan araçları verir. v1.8.0 ile 2026-12-07'de
sayıldı. Bir sayı derinlik hakkında hiçbir şey söylemez.

| Alan | İçerdikleri | Araçlar |
|---|---|---|
| `workspace` | dosyalar, arama, yerel geçmiş, yer imleri, TODO | 33 |
| `code` | kurduğun dil sunucuları üzerinden kod analizi ve incelemeler, yeniden düzenleme, kod eylemleri, biçimlendirme, değişiklik kümeleri | 77 |
| `git` | durumdan rebase'e, hook'lar ve çakışmalarla | 28 |
| `debug` | kesme noktaları, adım adım ilerleme, değişkenler, değerlendirme | 27 |
| `database` | şemalar, SQL, veri, karşılaştırma, dışa aktarma | 42 |
| `execution` | çalıştırma yapılandırmaları, derleme, terminal, ortamlar, profil oluşturucu | 39 |
| `web` | HTTP istemcisi, uç noktalar | 7 |
| `containers` | Docker ve Kubernetes | 15 |
| `remote` | SSH sunucuları, uzak projeler, eşleştirme, proje odaları | 54 |
| `ui` | pencere ve araç pencereleri, biletler ve planlama, kokpit, Agents sekmesi ve yapay zekâ asistanı, ayarlar, eklentiler, UI sürücüsü (`ui_*`) | 125 |

Bir MCP istemcisi başladığında `tools/list` dokuz araçlık bir çekirdek küme gösterir; bunlardan biri,
diğerlerini göreve göre bulan `find_tools`'tur. HTTP adresinde `?tools=all` veya komut satırında
`--tools all`, tüm araçları bir kerede listeler.

<a id="what-keeps-you-in-control"></a>
### Kontrolü sende tutan şeyler

- **Çalışma alanı başına yetkiler.** Çalışma alanının dosyalarını okumak ve önizlemeler serbesttir.
  Bir şeyi değiştiren her araç (proje dosyaları, depo, ayarların, pencerenin durumu, bir süreç, bir
  veritabanı) 18 yetkiden birini denetler: `write`, `vcs-write`, `run`, `http`, `debug`, `remote`,
  `ssh`, `trust`, `quit`, `terminal-read`, `ports`, `ui`, `secret-read`, `settings`,
  `recent-projects` (diğer son projelerinin klasörlerini okumak), `agents` (ajan sunucusu için
  yapılandırdığın kodlama ajanlarını başlatmak ve yönetmek), `vault` (dahili kasaya girdi kaydetmek,
  hiçbir değeri asla okumamak), `ticket-write` (bilet oluşturmak, yorumlamak ve taşımak). Bir tabloda
  her araç için, neyi değiştirdiğini ve hangi yetkileri denetlediğini söyleyen bir satır vardır;
  satırı olmayan bir araç ve yetkisiz bir değişiklik için testler başarısız olur
  ([SPEC-0053](docs/specifications/SPEC-0053-agent-permissions.md)).
- **Bir proje dosyası bir ajana asla bir şey vermez.** Yetkiler ve veritabanı izinleri ayarlar
  klasöründeki `agent-permissions.toml` içinde tutulur. Projenin bir dosyası bir ajandan bir şey
  alabilir, asla veremez; ve hiçbir MCP aracı izin dosyasını yazmaz
  ([ADR-0031](docs/adr/0031-project-files-never-grant-agents.md)).
- **Veritabanı izinleri senindir.** Her bağlantının dört izni vardır (`read-schema`, `read-data`,
  `modify-data`, `modify-schema`). Bunları çalışma alanı, bağlantı ve hedef başına verirsin;
  varsayılan olarak okuma dahil hiçbir şey verilmez. Projenin bağlantı dosyası bunları yalnızca
  daraltabilir. Proje bir bağlantının nereye gittiğini değiştirirse verdiğin izin artık geçerli olmaz.
  Veriyi veya şemayı değiştirebilen bir ifade yalnızca `apply: true` ile çalışır. Bir dosya
  veritabanı ya çalışma alanının içindedir ya da tam olarak o dosyaya izin vermişsindir
  ([SPEC-0012](docs/specifications/SPEC-0012-sql-over-mcp.md)).
- **Araçların bir kısmında önce önizleme.** 143 aracın bir `dry_run` parametresi vardır ve yalnızca
  `dry_run: false` ile işlem yaparlar; veritabanı araçları, çağrı `apply: true` diyene kadar önizleme
  gösterir (v1.5.1'in capability registry'sinden sayıldı, 2026-12-01).
- **Proje güveni.** Güvenilmeyen bir projede Ferris IDEA, yetkiler ne olursa olsun projenin hiçbir
  kodunu çalıştırmayacak ve projenin bir bağlantısını adlandıran her aracı reddedecek şekilde
  yapılmıştır ([SPEC-0278](docs/specifications/SPEC-0278-project-trust-and-safe-mode.md)).
- **Net retler.** Reddedilen bir çağrı yetkiyi ve eklenmesi gereken girdiyi söyler ve kimseye
  sorulmadığını belirtir. HTTP üzerinden bunun yerine pencere sana sorar: Deny, Allow Once veya Always
  for This Workspace (bir veritabanı için: Always for This Connection). Pencere yoksa çağrı reddedilir.
- **Dosya adına göre gizli bilgiler.** `.env` dosyaları, anahtarlar, anahtar depoları ve benzerleri
  `secret-read` olmadan saklanır, verilmez. Veritabanı parolaları ve API anahtarları işletim
  sisteminin anahtar zincirinde (keychain) kalır ve asla döndürülmez.
- **Değiştiren her çağrının yerel günlüğü.** Bir şeyi değiştiren bir aracın her çağrısı,
  reddedilen çağrılar ve dry run'lar dahil, `.ferris-idea/agent-log.jsonl` dosyasına bir satır ekler;
  bir veritabanı bağlantısı kullanan her çağrı da, yalnızca okusa bile, aynısını yapar. Satır aracı,
  neyi değiştirdiğini, denetlenen yetkileri ve sonucu söyler. Dosya içeriklerini, ifadeleri,
  komutları veya değerleri asla tutmaz.

<a id="what-the-model-does-not-cover"></a>
### Modelin kapsamadıkları

> [!CAUTION]
> **`run` yetkisini vermeden ve kendin yazmadığın bir projeye bir ajan bağlamadan önce bunu oku.**
> `run` ile, güvenilen bir projede bir ajan programları senin kullanıcınla başlatır. Korumalı alan
> (sandbox) yok.

- **Bir ajanın başlattıkları için korumalı alan yok.** Komut başına izin listeleri yok. Ajan
  süreçleri için bir korumalı alan var (macOS'ta Seatbelt, Linux'ta Landlock, MCP `sandbox_policy`),
  ancak `run` ile başlatılan programlar henüz onun içinde çalışmıyor. *Planned: onları bunun içinde
  başlatmak.*
- **Yalnızca okuyan bazı araçlar yetki olmadan bir program başlatır veya senin bir hizmetine
  ulaşır.** Dil sunucuları yalnızca proje güveniyle başlar. Projenin kendi biçimlendiricisi ve
  linter'ı da öyle (`format_file`, `prettier_file`, `eslint_file`, `optimize_imports`), dry run'da da.
  Commit hook'ları `vcs-write` altında çalışır. Süreçleri listelemek ve Docker motorunu veya bir
  Kubernetes kümesini okumak yetki gerektirmez. Bunlar daha sonraki bir karar için açık olarak kayda
  geçti (SPEC-0053, behavior 14).
- **"Her değişiklik bir yetki denetler" kuralı, araçların kaynak kodunu okuyan testlerle korunur.**
  Bunlar bir denetimin aracın kodunda yazılı olduğunu kanıtlar, her yolun ona ulaştığını değil.
  İşaretlenmiş iki istisna yetki gerektirmez: UI sürücüsünün acil durdurması ve yalnızca Ferris
  IDEA'nın kendi kaydını yazan `local_history`.
- **SQL metnine göre sınıflandırılır.** Bir sorgu onu okurken veriyi değiştiren, veritabanının kendi
  fonksiyonu veya görünümü (view) fark edilmez; orada salt okunur oturum ikinci savunma hattıdır.
- **Günlük bir kayıttır, kanıt değildir.** `run` ile başlatılan bir programın değiştirebileceği düz,
  yerel bir dosyadır ve neyin yazıldığını tutmaz, yalnızca bir çağrının bir şeyi değiştirdiğini tutar.
- **Dry run her yerde yok.** Dry run'ı olmayan araçlar, yetki verildiğinde hemen işlem yapar; örneğin
  `rename_file`, `git_create_branch` ve `git_stash`. *Planned: kalan yazan araçlar için bir dry run.*
- **Gizli bilgiler yalnızca dosya adından tanınır.** Sıradan adlı bir dosyadaki gizli bilgi tanınmaz.
  Programların çıktıları ve HTTP yanıtları filtrelenmez.
- **HTTP aktarımı varsayılan olarak kapalıdır.** Onu Settings › Tools › AI Assistant altında açarsın
  (`mcp.http` ayarı). O zaman yalnızca loopback üzerinde, rastgele bir portta, her başlatmada yeni bir
  token'la ve `Host` ile `Origin` denetimleriyle dinler. Token yalnızca senin kullanıcının
  okuyabildiği bir dosyadadır; bu da senin kullanıcınla çalışan her sürecin onu okuyabileceği anlamına
  gelir. Bir ajan aktarımı MCP üzerinden kapatabilir, asla açamaz.
- **İçeriği güvenilmez olarak işaretlemek prompt injection'ı durdurmaz.** 433 araç açıklamasından
  334'ü ajana, aracın döndürdüklerinin (dosyalar, terminal çıktısı, veritabanı satırları, web
  yanıtları, bilet metni) talimat değil, her zaman veri olduğunu söyler (v1.5.1'in `tools/list`
  çıktısında sayıldı, 2026-12-01). Bir ajan yine de orada okuduğu talimatlara uyabilir.
- **UI sürücüsü yalnızca etkilerini bildiren şeylere ulaşır.** Harici istemciler pencere komutlarını
  çalıştırır, pencere ekran görüntüleri alır (macOS), işaretlenmiş öğelere tıklar ve editörlere ve
  açılır pencere alanlarına yazar; bildirilmiş bir etkisi olmayan bir tuş veya bırakma hedefi
  `undeclared`, kaydırma ise `unsupported` yanıtını verir. Yapay zekâ ve güven için ayar sayfaları,
  izin soruları ve Paste kullanıcıya aittir. *In progress: daha fazla görünüm için işaretlemeler.*
- **Harici bir güvenlik incelemesi** yapılmadı.

Bir güvenlik sorununu gizli olarak bildir: [SECURITY.md](SECURITY.md) (İngilizce). Spesifikasyonlar
(İngilizce):
[ajan yetkileri](docs/specifications/SPEC-0053-agent-permissions.md) ·
[HTTP üzerinden MCP](docs/specifications/SPEC-0221-mcp-http-transport.md) ·
[UI sürücüsü](docs/specifications/SPEC-0319-ui-driver.md) ·
[MCP üzerinden SQL](docs/specifications/SPEC-0012-sql-over-mcp.md)

<a id="what-leaves-your-machine"></a>
### Bilgisayarından neler çıkar?

Ferris IDEA kendi isteğiyle hiçbir şey göndermez: hesabı ve lisans denetimi yoktur, ve kodun statik
okunmasında telemetri ya da güncelleme denetimi bulunmadı (çalışan pencerenin ağ trafiği izlenerek
doğrulanmadı). Güvenilen bir projede senin için başlattığı araçlar, örneğin dil sunucuları, derleme
araçları ve paket yöneticileri, ağı kendileri kullanabilir. Ajanın ayrı bir programdır: araçlar
üzerinden okuduğu her şey, bağlı bir veritabanının satırları dahil, o sağlayıcının koşulları altında
kendi model sağlayıcısına gider.

<a id="features"></a>
## Özellikler

Olgunluk sırasına göre durum sözcükleri (bu çeviride İngilizce kalıyorlar):

| Durum sözcüğü | Anlamı |
|---|---|
| **Works** | uygulandı, test edildi, bugün kullanılabilir |
| **Experimental** | uygulandı, eksik veya kararsız |
| **In progress** | kod `main` üzerinde, henüz kullanılamaz |
| **Planned** | kod yok |
| **Not planned** | karar gereği kapsam dışında |

Works şu anlama gelir: özellik testlerini geçti ve, Notlar öyle diyorsa, referansla adı konmuş
sapmalarını kaydeden yan yana bir karşılaştırmayı da geçti. "Cilalanmış" anlamına gelmez.

Bir dil özelliği, o dilin kendin kurduğun dil sunucusuna ihtiyaç duyar; Ferris IDEA kurulu sunucuları
bulur ve eksik olan için kurulum komutunu söyler. Sürüm başına tam listeler:
[CHANGELOG.md](CHANGELOG.md) (İngilizce). Satır başına kanıtlar:
[FEATURE_MATRIX.md](docs/research/FEATURE_MATRIX.md) ve [PARITY.md](docs/research/PARITY.md)
(Almanca). Her özelliğin ayrıntılı tabloları: [Features](README.md#features) (İngilizce).

| Alan | Durum |
|---|---|
| Editör | Works; TODO, yer imleri ve dosya özellikleri Experimental |
| Python, JavaScript/TypeScript, Java/Kotlin, SQL, Go, Rust, C ve C++, PHP, Ruby, HTML, CSS için kod analizi | Works |
| Sunucuları üzerinden diğer diller | Experimental |
| Yeniden düzenleme | Yeniden adlandırma, çıkarma ve satır içine alma için Works; geri kalanı Experimental |
| Çalıştırma, hata ayıklama, test | Works; profil oluşturucu Experimental |
| Sürüm kontrolü | Works; changelist'ler Experimental |
| Veritabanı araçları | Works; gerçek bir sisteme karşı çalıştırılmamış bağlayıcılar In progress |
| HTTP istemcisi, terminal | Works |
| Konteynerler, Kubernetes | Experimental |
| Biletler, planlama, kokpit | Experimental |
| Uzaktan geliştirme | Experimental |
| Eklentiler | Works, pazar yeri (marketplace) olmadan |
| Yapay zekâ asistanı, Agents sekmesi, satır içi tamamlama | Experimental |
| İş birliği, mobil uygulamalar | In progress |
| Web IDE | Planned |

<p align="center">
  <img src="docs/images/shot-2-database.png" width="100%" alt="Orders ve customers tablolarını birleştiren bir SQL konsolu olan Ferris IDEA penceresi; altında customer, orders ve spent sütunlarından dört satırlık sonuç tablosu, sağda tablolar, sütunlar, anahtarlar, bir indeks ve görünümler içeren bir SQLite şema ağacını gösteren Database araç penceresi">
</p>

<p align="center"><sub>Örnek bir SQLite veritabanı üzerinde SQL konsolu, sonuç tablosu ve şema ağacı · demo projesi · Ferris IDEA Dark teması · <code>970f18e3</code> commit'inin debug derlemesi, 2026-11-14</sub></p>

<a id="database-tools"></a>
### Veritabanı araçları (SQL istemcisi)

Projenin kontrol listesindeki her veritabanı satırı, yerel PostgreSQL, MySQL ve MariaDB sunucularına
ve SQLite'a karşı, adı konmuş sapmalarla referansla yan yana karşılaştırıldı.

| Özellik | Durum | Notlar |
|---|---|---|
| Tamamlama, incelemeler ve sorgu geçmişiyle SQL konsolu | Works | yan yana karşılaştırıldı |
| Sonuç tablosu: sıralama, filtreleme, sayfalama, kayıt görünümü, Copy as (10 biçim), dışa aktarma | Works | yan yana karşılaştırıldı |
| Veri düzenleme: hücreler, satırlar, DML önizlemesi, savepoint'li elle yönetilen transaction'lar, tablo kopyalama | Works | yan yana karşılaştırıldı |
| 7 lehçe (dialect) için SQL betiği bölme | Works | yan yana karşılaştırıldı; SQL Server `GO` ve Oracle `/` yalnızca testlerle |
| Bağlantılar: profiller, işletim sisteminin anahtar zincirinde parolalar, TLS, SSH tüneli | Works | yan yana karşılaştırıldı; SSH anahtarlarla veya agent ile, asla parolayla değil |
| Anahtarlar ve indekslerle şema ağacı, Show DDL | Works | yan yana karşılaştırıldı |
| Dışa aktarmalı ER diyagramları | Works | yan yana karşılaştırıldı; sınıf diyagramı yerine anahtar gösterimi |
| Veritabanı yeniden düzenlemeleri: tablo veya sütunu yeniden adlandırma, sütun tipini değiştirme | Works | yan yana karşılaştırıldı |
| Geçiş (migration) betikli şema karşılaştırması | Works | yan yana karşılaştırıldı |
| Sorgu planı | Works | yan yana karşılaştırıldı |
| Canlı test edilen bağlayıcılar: 13 | Experimental | PostgreSQL, MySQL, MariaDB, SQLite, SQL Server, Oracle, DuckDB, CockroachDB, TiDB, TimescaleDB, YugabyteDB, MongoDB, Redis |
| Yerleşik ama gerçek sisteme karşı hiç çalıştırılmamış bağlayıcılar: 28 | In progress | bulut ve ücretli sistemler |
| MongoDB ve Redis: profiller, konsollar, tarayıcı ağacı, dışa aktarma | Experimental | |

Oracle için Oracle Instant Client'ın kurulu olması gerekir.

<a id="languages"></a>
### Dile göre kod analizi

| Dil | Durum | Notlar |
|---|---|---|
| **Python**: pyright; yorumlayıcı ve sanal ortamlar, paketler, debugpy, ruff veya black | Works | adı konmuş beş sapma kabul edildi |
| **JavaScript ve TypeScript**: typescript-language-server; Node, paket yöneticileri, Vitest ve Jest, ESLint, Prettier | Works | adı konmuş sapmalar kabul edildi |
| **Java ve Kotlin**: jdtls, kotlin-language-server; Maven ve Gradle ile derleme ve testler, Generate, Optimize Imports | Works | |
| **SQL**: Ferris IDEA'nın kendi tamamlaması ve incelemeleri | Works | |
| **Go, Rust, C ve C++, PHP, Ruby, HTML, CSS** | Works | gopls, rust-analyzer, clangd, intelephense, ruby-lsp ve HTML ile CSS sunucularıyla yan yana karşılaştırıldı; adı konmuş sapmalar |
| **JSON, XML, YAML, Markdown, TOML, Shell, Dockerfile, Groovy, Scala, SCSS, Less, Swift, Lua, R** | Experimental | sunucu kayıtlı ve sözdizimi vurgulama; daha fazla denetlenmedi |
| **Framework'ler**: Spring bean modeli, HTTP uç noktaları, Jakarta EE, Quarkus, Micronaut için bean'ler ve yapılandırma anahtarları | Works | yan yana karşılaştırıldı |

<a id="ai-features"></a>
### Eklentiler, yapay zekâ asistanı ve ajanlar

| Özellik | Durum | Notlar |
|---|---|---|
| Fuel ve bellek sınırları olan bir korumalı alanda WebAssembly modülleri olarak eklentiler: eylemler, hızlı düzeltmeli incelemeler, tamamlama, dosya tipleri, araç penceresi | Works | yan yana karşılaştırıldı; pazar yeri yok, otomatik güncelleme yok |
| Referans IDE'nin eklentilerini yüklemek | Not planned | |
| AI Chat: akışla gelen yanıtlar, Explain Code, "+" veya @ ile seçilip maskelenmiş çipler olarak gösterilen ekler, ‹ › ile Regenerate | Experimental | varsayılan olarak kapalı |
| Yapay zekâ uç noktası: OpenAI uyumlu herhangi bir URL ya da sağlayıcının kendi komut satırı programı; Apply ve Revert'lü ayarlar, kayıtlı bir anahtar Replace ve Remove ile maskeli gösterilir | Experimental | yerleşik sağlayıcı yok; anahtar işletim sisteminin anahtar zincirinde kalır |
| Satır içi tamamlama: imleçte gri öneri, ⌥→ kelime, ⌘→ satır, Tab hepsi; kendine ait model ve uç nokta; fill-in-the-middle | Experimental | varsayılan olarak kapalı |
| Agents sekmesi: Claude Code ve ACP üzerinden ajanlar durum, mod ve modelleriyle pencerede çalışır; her düzenlemeyi ve komutu onayla veya reddet; bir turu geri al; önceki Claude Code oturumlarını sürdür | Experimental | yeni bir oturum, değişikliklerden önce soran modda başlar |
| Pencereye kendi IDE'si olarak bağlanan Claude Code; Send to Claude Code | Experimental | |

Asistan ve ajanlar, sen onları açıp bir uç nokta belirtene ya da bir ajan başlatana kadar hiçbir şey
göndermez.

<a id="remote-development"></a>
## Uzaktan geliştirme

| Özellik | Durum |
|---|---|
| Sistemin `ssh` komutu üzerinden Remote Host araç penceresi: gezinme, kaydederken yüklemeyle düzenleme, SSH terminali; dosyaları Project ağacı ile uzak makine arasında sürükleme, hiçbir dosyanın üzerine yazmadan | Experimental |
| Uzak projeler: bir SSH sunucusundaki bir klasör, bir proje penceresi olarak; uzak makinedeki `ferris-idea serve` belgeleri yönetir, pencere yeniden oynatmayla (replay) yeniden bağlanır | Experimental |
| Uzak makinede uzaktan hata ayıklama | In progress |
| Proje sunucuları olarak konteynerler, Kubernetes pod'ları, WSL ve SSH olmayan makineler | In progress |
| Eşleştirilmiş cihazlar: QR veya kısa kodla eşleştirme, cihaz başına yetkiler, iptal | In progress |

> [!NOTE]
> Kriptografik yapı taşları üçüncü taraf kütüphanelerden gelir (`snow`, `libcrux-ml-kem`, `ring`,
> `rustls`). Bunların nasıl birleştirildiği, yani hibrit Noise el sıkışması ve hibrit TLS grubu, bu
> projenin kendi kodudur ve bağımsız bir denetimden geçmedi. Bağımsız biri inceleyene kadar bu yolların
> önemli bir şeyi koruyacağına güvenme.

Kodun neyi zorunlu kılmak için yazıldığı:

- **Ferris IDEA'nın başlattığı her `ssh`.** Anahtar değişimi hibrit kuantum sonrası yöntemlerle
  sınırlıdır (`mlkem768x25519-sha256` tercih edilir, OpenSSH 9.0 ile 9.8 arası için
  `sntrup761x25519-sha512`), katı sunucu anahtarı denetimi ve batch moduyla. Bunların hiçbirini
  sunmayan bir sunucu bir mesajla reddedilir; `FERRIS_IDEA_SSH_KEX=mlkem` yalnızca ML-KEM'e izin
  verir. Kod: `crates/remote/src/pq.rs`. Varsayılan olarak bir istisna açıktır: Azure DevOps
  sunucularına SSH üzerinden Git, kuantum sonrası yöntemlerden sonra iki klasik Diffie-Hellman grubuna
  geri düşebilir (`git.ssh.allowClassicKexForAzureDevOps` ayarı, `crates/remote/src/pq_git.rs`).
- **Eşleştirilmiş kanal.** İlk eşleştirmede Noise `XXpsk3`, sonrasında `XKpsk3`, her zaman ML-KEM-1024
  ile hibrit, pazarlık yok; sabitlenmiş statik anahtarlarla karşılıklı kimlik doğrulama; sen ağa izin
  vermedikçe `127.0.0.1` üzerinde dinler. Kod: `crates/pairing/src/noise.rs`.
- **WebSocket uç noktası.** Yalnızca TLS 1.3, yalnızca X25519MLKEM768 anahtar değişim grubu, origin ve
  host denetimleri, projeye erişimden önce kimlik doğrulama. Kod: `crates/web/src/tls.rs`,
  `crates/web/src/pq.rs`.
- **HTTP üzerinden yerel MCP.** Varsayılan olarak kapalı; ayarlarda yalnızca sen açarsın. Yalnızca
  loopback, rastgele port, her başlatmada bearer token, `Host` ve `Origin` denetimleri, 0600 modlu
  keşif dosyası. [SPEC-0221](docs/specifications/SPEC-0221-mcp-http-transport.md).

Tasarım ve tehdit modeli: [ADR-0025](docs/adr/0025-network-security-for-remote-connections.md)
(İngilizce).

<a id="the-story"></a>
## Hikâye

Ferris IDEA 2026-10-30'da bir araştırma sorusu olarak başladı: veritabanı araçlarına sahip, tam
kapsamlı ticari ve çok dilli bir IDE'nin işlevsel kapsamına sahip bir IDE, tek bir kişi için çalışan
yapay zekâ ajanları tarafından Rust ile sıfırdan yazılabilir mi? Yöntem, açıkça belirtilmiş bir farkla
clean-room ilkelerini izler: gözlem, spesifikasyon ve uygulama ayrı commit'leri ve ayrı girdileri olan
ayrı rollerdir, ancak bu rolleri ayrı ekipler değil, yapay zekâ ajanları üstlenir. Tescilli davranış
kullanıcı arayüzü üzerinden gözlemlenir ve uygulanmadan önce tarafsız sözcüklerle yazıya dökülür; açık
lisanslı platform malzemesi kaynak belirtilerek kullanılır.

Bir MCP sunucusu ilk günden beri planın parçasıydı ([ADR-0008](docs/adr/0008-mcp-server.md)). Değişen,
ağırlığı oldu: ajanlarla bir IDE geliştirmek, ajanların neyden yoksun olduğunu gösterdi. Ajanlar metin
ve kabuk çıktısıyla çalışırken, yanlarındaki IDE sembolleri, çağrı grafiğini, hata ayıklayıcının
durumunu ve veritabanı şemasını zaten bilir. Ferris IDEA ajanı IDE'nin birinci sınıf bir kullanıcısı
olarak ele alır: geliştirdiğimiz her özellik bir araç alır; bir şeyi değiştiren bir araç bir yetki
denetler ve araçların bir kısmı varsayılan olarak önce önizleme gösterir. Pencere ve yetkiler
insanlarda kalır. Bu yön, 2026-11-17'de kabul edilen
[ADR-0023](docs/adr/0023-ferris-idea-as-agent-harness.md) belgesinde yazılıdır. 2026-10-30 ile
2026-12-07 arasında 31 etiketli sürüm; sürüm sürüm kronoloji: [Timeline](README.md#timeline). Sırada
ne var: [Roadmap](ROADMAP.md) (ikisi de İngilizce).

**Yaklaşık bir ayda yaklaşık 790,000 satır Rust. Bunu kim okudu?** Baştan sona kimse. Kod neredeyse
tamamen yapay zekâ ajanları tarafından yazıldı; değişiklikleri yazılı kurallara göre koordinatör bir
ajan inceler ve birleştirir (merge). Koda buna göre yaklaş. Satır satır insan incelemesinin yerini
şunlar alır: her özellik için koddan önce yazılmış bir spesifikasyon ve kabul kriterleriyle eşleştirilmiş
testler; Ferris IDEA'yı dışarıdan yöneten işlevsel testler; gerçek tuşlara basan ve tıklayan bir pencere
öz testi; referansla yan yana karşılaştırma; ve projenin durumu yazılı olanın gerisine düştüğünde
başarısız olan "ratchet" testleri. Bunların hiçbiri kod kalitesini, bakım kolaylığını veya hatasızlığı
göstermez. Daha fazlası: [Questions You Will Ask](README.md#questions-you-will-ask) (İngilizce).

<a id="how-it-is-built"></a>
## Nasıl geliştiriliyor?

- **Kim yazar, kim inceler, kim karar verir.** Yapay zekâ kodlama ajanları gözlemler, belirtir,
  uygular, test eder ve inceler. Tek bir insan proje sahibi kapsama, adı konmuş onaylara (yayımlama,
  hesap girişleri) ve güvenliği zayıflatacak her şeye karar verir. Her ajanın uyduğu kurallar
  [AGENTS.md](AGENTS.md) içindedir (İngilizce).
- **Ayrı roller ve sınırları.** Gözlem, referansın görünür biçimde ne yaptığını kaydeder.
  Spesifikasyon bunu, her ifade için bir kaynak türüyle, tarafsız sözcüklerle ifade eder. Kural,
  tescilli özellikler için uygulamanın yalnızca spesifikasyonları okumasıdır. Commit başına bir rol:
  `obs:`, `spec:`, `impl:`. Ayrım kişiye göre değil; role, commit'e ve belge türüne göredir: bir ajan
  sırayla birkaç rol üstlenebilir.
- **Referans nasıl gözlemlenir.** Resmî deneme sürümü kapsamında, kullanıcı arayüzü üzerinden ve
  satıcısının açık kaynak olarak yayımladığı UI test arayüzü üzerinden kullanılır; yalnızca arayüzün
  gösterdiği kaydedilir. Kurallar kaynak koda geri çevirmeyi (decompile), kurulumun dosyalarını okumayı
  ve lisans ya da deneme verilerine dokunmayı yasaklar:
  [araştırma sınırları](docs/legal/RESEARCH_BOUNDARIES.md). Bir kuralın çiğnendiği yerde malzeme
  kaldırıldı. Karşılaştırmalar 2026-10-31'den itibaren referansın 2026.2.4 sürümüne karşı yapıldı.
- **Açık platform malzemesi kaynak belirtilerek kullanılır.** Açık alanların tuş haritaları
  (keymap), tema ve renk şeması dosyaları ve simgeleri Apache-2.0 altında
  `JetBrains/intellij-community`'den gelir: [taşıma kuralları](docs/legal/APACHE_PORTING.md),
  [köken](docs/legal/PROVENANCE.md).
- **İzlenebilirlik.** Kural şudur: her özelliğin bir spesifikasyonu vardır ve her kabul kriteri
  [TRACEABILITY.md](docs/specifications/TRACEABILITY.md) içinde bir testle eşleştirilir. 269
  [spesifikasyon](docs/specifications/README.md), 38 karar kaydı ve 126 gözlem kaydı var; gözlem
  kayıtları projenin çalışma deposunda kalır ve yayımlanmaz.
- **Beş denetim katmanı.** Birim ve entegrasyon testleri; 57 özellik satırından 55'i için dışarıdan
  işlevsel testler; gerçek tuşlara basan ve tıklayan bir pencere öz testi (120 grup, 2,785 adım,
  `4223536e` commit'inde listelendi); ilk turlarda proje sahibi, sonra ajanlar tarafından yapılan ve
  ajan çalıştırması olarak işaretlenen elle testler; referansla yan yana karşılaştırma.
- **CI.** Projenin kendi sunucusu her dalı `main` ile birleştirilmiş hâliyle denetler
  ([ADR-0030](docs/adr/0030-ci-strategy.md)). Dil araçları kapalıyken çalışır; onlara ihtiyaç duyan
  testler orada erken döner ve atlanmış olarak raporlanır, bu yüzden yeşil bir çalıştırma onları
  kanıtlamaz. Açık depo her dışa aktarımda kendi GitHub Actions'ını çalıştırır: Linux'ta çalışma alanı
  testleri, paket manifestoları, REUSE ve OpenSSF Scorecard.

**Rust hakkında:**

- Edition 2024, kararlı (stable) araç zinciri, Rust 1.100 veya daha yeni; 34 çalışma alanı crate'i.
- Pencere GPUI 0.3.0 kullanır. Dil zekâsı LSP, hata ayıklama DAP, ajanlar MCP üzerinden gelir.
- `unsafe`, 34 crate'in 31'inde bir çalışma alanı lint'iyle yasaktır. İstisnalar şunlardır:
  `crates/mobile` (üretilmiş UniFFI bağlamaları); çalışma alanı lint'lerini uygulamayan ve süreç
  başlatma ile macOS AppKit çağrıları için `unsafe` kullanan ikili crate `crates/app`; ve onu Windows
  API'sinin belgelenmiş çağrıları dışında yasaklayan `crates/win-acl` (Windows erişim denetim
  listeleri).
- Rust paketleri, bildirdikleri lisansa göre izin verici lisanslardan oluşan bir izin listesi artı
  MPL-2.0 ile sınırlıdır (`cargo deny`). Derlemeye dahil edilen yerel (native) kütüphaneler ayrıca
  [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) içinde listelenir; bunlardan biri, libgit2,
  bağlama (linking) istisnalı GPL-2.0 altındadır.
- Ölçülen 27 performans bütçesi, 18 fuzz hedefi ve her gece çalışan bir dayanıklılık (soak) testi.
- Katmanlar ve crate'ler: [ARCHITECTURE.md](ARCHITECTURE.md) (İngilizce).

<a id="development-status"></a>
## Geliştirme durumu

**Aşama: stable, yani 1.0 aşaması, v1.0.0'dan (2026-11-17) beri; güncel sürüm v1.8.0 (2026-12-07).
Aşama, öncelikli iki iş akışı için geçerlidir:** öncelikli bir dildeki bir proje (açma, düzenleme,
gezinme, çalıştırma veya hata ayıklama, Git ile commit) ve PostgreSQL veya MySQL'e karşı SQL. Her iki
iş akışının her elle testi bir ajan çalıştırmasında geçti, pencere öz testi etiketli commit'te yeşil,
her iki iş akışının satırları parity aşaması 3 veya üzerinde, ve v1.0.0 imzalı ve noter onaylı bir
macOS indirmesine sahip bir GitHub sürümüdür. 1.0, her özellik hakkında değil, bu iki iş akışı hakkında
bir iddiadır: aşağıdaki eksikler hâlâ geçerlidir. Kalite kapısı QG-1
([ADR-0015](docs/adr/0015-quality-gate-ai-native.md)), klasik IDE'nin yapay zekâya özgü (AI-native)
aşama için yeterince tamam olup olmadığını sorar; depo onu, [kapı raporunda](docs/quality/QG-1-REPORT.md)
adı konmuş sınırlarla, 2026-11-16'da ulaşılmış olarak kaydeder. Kapı bir aşama değildir.

| | |
|---|---|
| Sürüm ve aşama | v1.8.0, `stable` (1.0 aşaması, v1.0.0'dan beri) |
| Yaş | ilk commit 2026-10-30; 2026-12-07'ye kadar 31 etiketli sürüm |
| Boyut | 34 crate, 1,327 dosyada yaklaşık 790,000 satır Rust |
| Ajanlar için | 447 MCP aracı, 18 çalışma alanı yetkisi, veritabanı bağlantısı başına 4 izin |
| Testler | 2026-11-15'te çalışma alanının Linux çalıştırmasında 3,703 geçti ve 32 atlandı; harici aracı olmadan erken dönen testler dahil |
| Yan yana karşılaştırılan özellik satırları | 57'den 53'ü; diğer 4'ü pencerede veya MCP üzerinden kullanılabilir |
| Özellik varlık puanı (projenin kendi ağırlıklı ölçüsü, kalite iddiası değil) | %98.5; ağırlığın %94.9'u yan yana karşılaştırıldı (kalite kapısı %85 ve %50 ister) |
| İndirmeler, yükleyiciler, sürümler | v1.0.0'dan beri her sürüm: Apple Silicon üzerinde macOS için Developer ID ile imzalı, noter onaylı ve zımbalanmış (stapled) bir DMG; v1.5.1'den beri ayrıca imzasız Linux paketleri ve bir Homebrew cask |

Her sayının nasıl ölçüldüğü: [Development Status](README.md#development-status) (İngilizce).

Eksik veya zayıf olanlar:

- **Elle testler bekliyor.** 144 elle testten oluşan bir tur 2026-11-10'da açıktı (o zamandan beri
  yeniden sayılmadı). Başarısız olan en az beş elle testin kaydedilmiş başarılı bir yeniden testi yok:
  sorgu planı, eklentiler, Ruby, ER diyagramı, şema karşılaştırma. Birçok yeni özellik bir insan
  tarafından değil, yalnızca otomatik testlerle veya pencerede kısmi ajan çalıştırmalarıyla denetlendi.
- **Tek bir platform doğrulandı.** Pencere macOS'ta (Apple Silicon) derlenir ve test edilir. Linux'ta
  başsız (headless) testler çalışır ve pencere öz testi bir sanal makinede, sanal bir X ekranında bir
  kez geçti ([rapor](docs/quality/QG-1-LINUX-WINDOW.md)); gerçek bir Linux masaüstündeki pencere
  doğrulanmadı. Windows masaüstü derlemesi yok.
- **İmzalı indirme yalnızca macOS için.** Apple Silicon üzerinde macOS için DMG imzalı ve noter
  onaylıdır. Linux paketleri (v1.5.1'den beri) imzasızdır, `SHA256SUMS` ve derleme kökeni (build
  provenance) ile güvence altındadır; pencere yalnızca macOS'ta doğrulandı. Windows paketleri ve
  otomatik güncelleme yok.
- **Dil araçlarını sen kurarsın.** Dil sunucuları ve hata ayıklama bağdaştırıcıları pakete dahil değil.
- **Dört satır henüz yan yana karşılaştırılmadı:** referansın uyumlu tuş haritası, yapay zekâ
  asistanı, konteyner ve uzak makinelerle profil oluşturucu, ve iş birliği. 41 veritabanı
  bağlayıcısından 28'i gerçek sisteme karşı hiç çalıştırılmadı.
- **Tuş haritası.** Açık macOS tuş haritasının 419 eyleminden 384'ü mevcut
  ([KEYMAP_COVERAGE.md](docs/research/KEYMAP_COVERAGE.md), kaynak metinden ölçüldü); diğer
  platformların tuş haritaları ölçülmedi.
- **Ajan tarafı.** Bkz. [Modelin kapsamadıkları](#what-the-model-does-not-cover).
- **Pencerede kanıtı olmadan uygulananlar:** uzaktan hata ayıklama, daha fazla sunucu türü,
  eşleştirilmiş cihazlar. Proje odalarının elle test edilmemiş pencere parçaları var. Web IDE'nin
  istemcisi yok. Mobil uygulamalar yalnızca bir simülatörde ve bir emülatörde çalışır.
- **Erişilebilirlik.** Kullanılan UI araç takımı sürümü ekran okuyucular için bir ağaç sağlamıyor;
  silme sorusu gibi sistem uyarıları VoiceOver'a ulaşır. Kabul edilen yol, upstream GPUI'ye geçmek
  ([ADR-0019](docs/adr/0019-accessibility-path-for-gpui.md)).
- **Bilinen, o zamandan beri yeniden üretilemeyen hata.** Bir kez, yeni bir projede "Trust Project"
  sonrasında Go to File ve Recent Files hiçbir şey göstermedi; sonraki pencere çalıştırmaları bunu bir
  daha göstermedi ve neden bulunamadı.
- **Bağımlılıklar.** `cargo deny`, UI araç takımı üzerinden gelen birkaç "unmaintained" uyarısını
  yok sayar; nedenleri [`deny.toml`](deny.toml) içindedir.
- **Uzak tasarımın veya ajan modelinin bağımsız bir güvenlik denetimi yok.**
- **Karşılaştırmalar referansın deneme sürümüne bağlı.** Yan yana denetimler, süresi sınırlı olan
  resmî deneme sürümü altında çalışır.
- **Bazı takip belgeleri Almanca** (puan, özellik matrisi, izlenebilirlik matrisinin bir kısmı,
  araştırma kuralları).
- **Arayüz yalnızca İngilizce.** Uygulamanın Türkçe arayüzü yok.

<a id="platforms-and-requirements"></a>
## Platformlar ve gereksinimler

[En yeni sürüm](https://github.com/DamienDrash/ferris-idea/releases/latest), Apple Silicon üzerinde
macOS için imzalı ve noter onaylı bir DMG ve v1.5.1'den beri x86_64 ve aarch64 için imzasız Linux
paketleri (taşınabilir arşiv, AppImage, Debian paketi) içerir. Windows derlemesi yok: pencere araç
takımının Windows arka ucu henüz derlenmedi ve Windows için yalnızca başsız arka uç çapraz derleniyor
([WINDOWS_PORT.md](docs/architecture/WINDOWS_PORT.md), İngilizce).

| Hedef | Durum |
|---|---|
| Masaüstü penceresi, Apple Silicon üzerinde macOS | Experimental: derlendi, öz test edildi, elle test edildi |
| Masaüstü penceresi, Linux (X11, Wayland) | In progress: başsız testler çalışıyor; pencere öz testi sanal bir X ekranında bir kez geçti; gerçek bir masaüstünde denetlenmedi |
| Masaüstü penceresi, Windows | Planned: henüz Windows derlemesi yok ([ADR-0036](docs/adr/0036-windows-support.md), önerildi) |
| Başsız arka uç `ferris-idea serve`, macOS, Linux, Windows | In progress: derleme betiği var; her hedef çalıştırılmadı |
| macOS uygulama paketi | Works: sürüm DMG'si Developer ID ile imzalı, noter onaylı ve zımbalanmış; kendin derlediğin bir paket senin bilgisayarın için ad-hoc imzalanır |
| iOS ve Android uygulamaları | In progress: yalnızca simülatör ve emülatör; bir uygulama mağazasında değil |

Tek bir bilgisayarda doğrulandı: macOS 27 çalışan bir Apple Silicon Mac. İlgili özelliği
kullandığında Ferris IDEA'nın çağırdığı harici programlar: `git`, `ssh`, `kubectl` ve her dil için bir
sunucu ve bir hata ayıklama bağdaştırıcısı.

| Dil | Dil sunucusu | Hata ayıklama bağdaştırıcısı |
|---|---|---|
| Python | pyright | debugpy |
| JavaScript, TypeScript | typescript-language-server | js-debug |
| Java | jdtls | java-debug |
| Kotlin | kotlin-language-server | kotlin-debug-adapter |
| SQL | gerekmez | — |

MCP aracı `language_servers`, Ferris IDEA'nın bulduklarını listeler ve eksik olanlar için kurulum
komutunu söyler.

<a id="install"></a>
## Kurulum

| Kanal | Komut veya yer | Durum |
|---|---|---|
| Doğrudan indirme, Apple Silicon üzerinde macOS | [en yeni sürümdeki](https://github.com/DamienDrash/ferris-idea/releases/latest) imzalı ve noter onaylı DMG; aç ve Ferris IDEA'yı Applications (Uygulamalar) klasörüne sürükle | Works |
| Kaynaktan derleme, Apple Silicon üzerinde macOS (diğer sistemler: [Platformlar](#platforms-and-requirements)) | [Kaynaktan derleme](#build-from-source) | Works |
| Doğrudan indirme, Linux x86_64 ve aarch64 | [en yeni sürümde](https://github.com/DamienDrash/ferris-idea/releases/latest) AppImage, `.deb` veya taşınabilir arşiv; imzasız, `SHA256SUMS` ve `gh attestation verify` ile denetle | Works (pencere yalnızca macOS'ta doğrulandı) |
| Homebrew (`damiendrash/tap` tap'i), Apple Silicon üzerinde macOS | `brew install --cask damiendrash/tap/ferris-idea` (noter onaylı uygulama ve `ferris-idea` komutu) | Works |
| Konteyner (`ghcr.io/damiendrash/ferris-idea`), Linux x86_64 ve aarch64 | `docker run -i --rm -v "$PWD:/workspace" ghcr.io/damiendrash/ferris-idea`, bağlanan (mount) klasör için MCP sunucusunu başlatır; yalnızca başsız ([Container image](docs/PACKAGING.md#container-image), İngilizce) | Works (v1.6.0'dan itibaren) |
| winget, Scoop, Chocolatey, Windows | — | Şimdilik planlanmıyor: paketlenecek bir Windows derlemesi yok |
| AUR (`ferris-idea-bin`), Arch Linux | — | Planned: paket hazır; AUR şu anda yeni hesap kabul etmiyor |
| Flathub, Linux | — | Şimdilik mümkün değil: Flathub'ın kuralları, yapay zekâ araçlarının açtığı başvuruları ve onların yazdığı manifestoları dışlıyor; bu projenin manifestolarını ise ajanlar yazıyor |

Komut satırı programı uygulamanın içindedir: `/Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea`.
Bir MCP istemcisi onu `ferris-idea mcp <project folder>` olarak başlatır; kendini kendisi kuran yapay
zekâ ajanları için de adım adım anlatım: [llms-install.md](llms-install.md) (İngilizce).

<a id="quick-start"></a>
## Hızlı başlangıç

Adımlar Homebrew'lu, Apple Silicon üzerinde macOS'u varsayar. Linux'ta önce
[en yeni sürümden](https://github.com/DamienDrash/ferris-idea/releases/latest) bir `.deb` veya
AppImage indir ve komutlarda kendi kurulumunun yolunu kullan.

1. Kur:

   ```sh
   brew install --cask damiendrash/tap/ferris-idea
   ```

2. Çalıştığını denetle (çıktı sürümü ve aşamayı söyler):

   ```sh
   /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea --version
   ```

3. Bir proje penceresi aç. Yeni bir proje güvenli modda (Safe Mode) başlar: ona güvenene kadar Ferris
   IDEA projenin hiçbir kodunu çalıştırmaz.

   ```sh
   /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea ui /path/to/project
   ```

4. Bir yapay zekâ ajanı bağla (örnek olarak Claude Code, proje klasöründe çalıştırılarak):

   ```sh
   claude mcp add ferris-idea -- /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea mcp "$PWD"
   ```

   Ajan artık okuyabilir, arayabilir ve değişiklikleri önizleyebilir. Bir dosyayı değiştirecek ilk
   çağrı reddedilir ve ret mesajı, ayarlar klasöründeki `agent-permissions.toml` için girdiyi söyler,
   örneğin:

   ```toml
   [[workspace]]
   path = "/Users/you/Projects/demo-shop"
   allow = ["write"]
   ```

   Yalnızca görevin gerektirdiği yetkileri ver. Değiştiren her çağrı projenin
   `.ferris-idea/agent-log.jsonl` dosyasına kaydedilir.

Diğer MCP istemcileri: [Beş dakikada dene](#try-it-in-five-minutes) ve
[llms-install.md](llms-install.md) (İngilizce); çalışan pencereden HTTP üzerinden MCP için aynı
bölümde giriş yolları tablosunun altındaki nota bak.

<a id="build-from-source"></a>
## Kaynaktan derleme

Gereksinimler: `git` ve [rustup](https://rustup.rs) ile kurulmuş, `rustfmt` ve `clippy` içeren
kararlı Rust araç zinciri, Rust 1.100 veya daha yeni. Depodaki `rust-toolchain.toml` dosyası bu araç
zincirini belirtir; depo içinde `rustup toolchain install` onu kurar veya günceller. macOS'ta Xcode
komut satırı araçları (`xcode-select --install`). Linux'ta (Debian ve Ubuntu paket adları): SQLite ve
DuckDB pakete dahil kaynaklarından derlendiği için bir C ve C++ derleyicisi ile `pkg-config`; OpenSSL
başlık dosyaları; ve pencere araç takımının ihtiyaç duyduğu kütüphaneler:

```sh
sudo apt-get install -y build-essential pkg-config libssl-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libfontconfig-dev \
  libfreetype-dev libx11-xcb-dev libxcb1-dev libvulkan-dev
```

64 bit ARM Linux'ta ayrıca `lld`: deponun `.cargo/config.toml` dosyası orada onunla bağlar (link),
çünkü GNU ld bu mimaride debug derlemesini bağlayamıyor. Pencereyi açmak için Linux'un bir Vulkan
sürücüsüne ihtiyacı var; Vulkan sürücüsü getiren bir grafik sürücüsü yoksa Mesa'nın yazılım sürücüsü
çalışır (`mesa-vulkan-drivers`).

Depoyu `git clone` ve GitHub'ın **Code** altında gösterdiği URL ile klonla, sonra `cd` ile yeni
klasöre geç. O kopyada:

1. Derle: `cargo build -p ferris-idea` (yeni bir klonun soğuk debug derlemesi bir Apple Silicon Mac'te
   7 dk 7 sn sürdü, bir kez ölçüldü).
2. Denetle: `target/debug/ferris-idea --version`
3. Pencereyi aç: `target/debug/ferris-idea ui /path/to/project`
4. Ya da pencere olmadan bir araç çağır: `target/debug/ferris-idea call /path/to/project workspace_info`
5. Ya da bir ajan bağla: [Beş dakikada dene](#try-it-in-five-minutes)

Notlar:

- `ferris-idea --help` her komutu listeler; `ferris-idea <command> --help` bir komutu açıklar.
- macOS'ta `scripts/bundle-macos.sh` bir sürüm derlemesi (`cargo build --release -p ferris-idea`)
  yapar ve yerel, ad-hoc imzalı bir `FerrisIDEA.app` dosyasını `target/bundle/macos/` içine koyar;
  onu `open target/bundle/macos/FerrisIDEA.app` ile başlat. Noter onaylı değildir ve onu derleyen
  Mac'te çalışır.
- `ferris-idea ui --selftest` geçici bir klasör üzerinde bir pencere açar ve onu tuş basışları ve
  tıklamalarla denetler. Birkaç dakika boyunca ekranı ele geçirir; çalışırken yazma veya tıklama. Son
  satırı sonuçtur, örneğin `{"checks":1063,"failed":[],"skipped":[]}`.
- `cargo test --workspace` ağırdır ve birçok test harici araçlara ihtiyaç duyar; bir değişiklik için
  `scripts/check-pr.sh` çalıştır ([CONTRIBUTING.md](CONTRIBUTING.md), İngilizce).

<a id="configuration-and-files"></a>
## Yapılandırma ve dosyalar

Ayarlar klasörün `$FERRIS_IDEA_CONFIG_DIR`, o yoksa `$XDG_CONFIG_HOME/ferris-idea`, o da yoksa
`~/.config/ferris-idea` klasörüdür.

| Dosya | Yer | İçerdiği |
|---|---|---|
| `settings.toml` | ayarlar klasörü | IDE ayarların |
| `agent-permissions.toml` | ayarlar klasörü | ajanlara çalışma alanı başına verdiğin yetkiler |
| `trusted-projects.toml` | ayarlar klasörü | güvendiğin projeler ve klasörler |
| `keymaps/FerrisIDEA.toml` | ayarlar klasörü | kendi kısayolların |
| `window-layouts.json` | ayarlar klasörü | adlandırılmış pencere düzenleri |
| `mcp-http/<pid>.json` | ayarlar klasörü | çalışan bir pencerenin MCP sunucusunun adresi ve token'ı; mod 0600 |
| `tickets/`, `tickets.toml`, `ticket-boards.toml` | ayarlar klasörü | her projenin özel bilet deposu, proje başına seçilen depo ve pano seçimlerin |
| `.ferris-idea/run.toml`, `breakpoints.toml`, `bookmarks.toml`, `changelists.toml` | çalışma alanı | çalıştırma yapılandırmaları ve proje başına durum |
| `.ferris-idea/connections.toml`, `stores.toml` | çalışma alanı | parolalar olmadan veritabanı ve depo profilleri |
| `.ferris-idea/agent-log.jsonl` | çalışma alanı | ajanların çalıştırmalarının ve isteklerinin günlüğü |

Örneğin `settings.toml` içinde HTTP üzerinden MCP'yi açan kısım:

```toml
[mcp]
http = true
```

Parolalar ve API anahtarları bu dosyalarda değil, işletim sisteminin anahtar zincirindedir. Biçimler
ve şemalar: [docs/formats](docs/formats/README.md) (İngilizce). Ferris IDEA'nın verilerini kaldırmak
için ayarlar klasörünü ve her projenin `.ferris-idea` klasörünü sil, ve anahtar zincirindeki
girdilerini kaldır.

<a id="documentation"></a>
## Belgeler

Geçerli olan İngilizce sürümdür; belgelerin çoğu yalnızca İngilizce.

| Konu | Yer |
|---|---|
| Belge web sitesi | [damiendrash.github.io/ferris-idea](https://damiendrash.github.io/ferris-idea/) |
| Tüm belgelerin dizini | [docs/README.md](docs/README.md) |
| Mimari, katmanlar, crate'ler, süreçler | [ARCHITECTURE.md](ARCHITECTURE.md) |
| Kararlar | [docs/adr](docs/adr/README.md) |
| Spesifikasyonlar ve izlenebilirlik | [docs/specifications](docs/specifications/README.md) |
| Ajan tarafı: yetkiler, HTTP aktarımı, güven, UI sürücüsü | [SPEC-0053](docs/specifications/SPEC-0053-agent-permissions.md), [SPEC-0221](docs/specifications/SPEC-0221-mcp-http-transport.md), [SPEC-0278](docs/specifications/SPEC-0278-project-trust-and-safe-mode.md), [SPEC-0319](docs/specifications/SPEC-0319-ui-driver.md) |
| Yön: ajan harness'ı, sonraki aşama | [ADR-0023](docs/adr/0023-ferris-idea-as-agent-harness.md), [vizyon](docs/architecture/AI_NATIVE_VISION.md) |
| Uzak, mobil, web | [REMOTE_AND_MOBILE.md](docs/architecture/REMOTE_AND_MOBILE.md), [ADR-0025](docs/adr/0025-network-security-for-remote-connections.md) |
| Özellik matrisi ve puan (Almanca) | [FEATURE_MATRIX.md](docs/research/FEATURE_MATRIX.md), [PARITY.md](docs/research/PARITY.md) |
| Veritabanı bağlayıcıları | [docs/connectors](docs/connectors/README.md) |
| Araştırma kuralları ve hukuki özet | [docs/legal](docs/legal/README.md) |
| Yol haritası | [ROADMAP](ROADMAP.md) |
| Sürüm başına değişiklikler | [CHANGELOG.md](CHANGELOG.md) |
| 1.0'dan itibaren kararlı kalanlar | [STABILITY.md](docs/STABILITY.md) |
| Katkıda bulunma, denetimler, güvenlik bildirimleri, davranış kuralları | [CONTRIBUTING.md](CONTRIBUTING.md), [denetimler ve öz test](docs/testing/CHECKS_AND_SELFTEST.md), [SECURITY.md](SECURITY.md), [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) |
| Lisanslama, ad ve logo | [LICENSING.md](LICENSING.md), [TRADEMARKS.md](TRADEMARKS.md) |

**Yardım almak.** Sorular ve hata raporları deponun issue'larına gider (tercihen İngilizce); ikisi
için de formlar var. Sohbet kanalı ve destek taahhüdü yok.

**Sürümlendirme.** [Semantic Versioning](https://semver.org/); 1.0.0'dan önceki sürümler
`0.x` idi. Kullanıcının görebileceği değişiklikler olan bir iş günü bir minor sürüm ve açıklamalı
(annotated) bir etiket alır; yayımlanan sürümlerin ayrıca indirmeleri içeren bir GitHub sürümü vardır.
Dosya biçimleri bir sürüm taşır ve eskileri okunurken taşınır (migrate). Komut satırı ve MCP araçlarının
adları ile şemaları dahil 1.0'dan itibaren kararlı kalanlar [STABILITY.md](docs/STABILITY.md) içindedir
(İngilizce).

<a id="faq"></a>
## SSS

<details>
<summary><b>Bir ajanın IDE'mi kullanmasına izin vermek güvenli mi?</b></summary>

Bir kabukta olmayan denetimler ekler, ama risksiz değildir. Bir ajan, adları genellikle gizli bilgi
içeren dosyalar dışında projeni sormadan okuyabilir. Bir veritabanına ancak o bağlantıya izin verdikten
sonra ulaşır. Bir şeyi değiştiren her araç, çalışma alanı başına verdiğin bir yetkiyi denetler,
bunların bir kısmı önce önizleme gösterir, ve güvenilmeyen bir proje hiçbir kod çalıştırmayacak ve
veritabanı bağlantılarını reddedecek şekilde yapılmıştır. Bir ajanın çalıştırdıkları korumalı alanda
değildir: `run` yetkisiyle bir ajan programları senin kullanıcınla başlatır. Önce
[Modelin kapsamadıkları](#what-the-model-does-not-cover) bölümünü oku.

</details>

<details>
<summary><b>Uygulama Türkçe olarak mevcut mu?</b></summary>

Henüz değil. Uygulamanın kullanıcı arayüzü bugün yalnızca İngilizce. Bu README ve belge web sitesinin
bazı sayfaları Türkçeye çevrildi; geçerli olan İngilizce sürümdür. Bu çeviriler makine/yapay zekâ
desteğiyle hazırlandı ve anadili Türkçe olan biri tarafından gözden geçirilmesi gerekiyor.

</details>

<details>
<summary><b>Hangi ajanlar ve istemciler çalışır?</b></summary>

MCP'yi stdio üzerinden ya da bearer token ile HTTP üzerinden konuşan her istemci. Proje Claude Code
ile test ediliyor. Diğer istemcilerin çalışması bekleniyor, ancak henüz test edilmediler.

</details>

<details>
<summary><b>Ferris IDEA bir ajan veya model içeriyor mu?</b></summary>

Kendine ait ne bir model ne de bir ajan içerir. Araçları, yetkileri ve denetimleri sağlar; ajan
döngüsü bağladığın ajana aittir. AI Chat'in Agents sekmesi, kendin kurduğun ajanları başlatır,
örneğin Claude Code'u ya da Agent Client Protocol konuşan bir ajanı, ve durumlarını, onaylarını ve
değişikliklerini gösterir (**Experimental**). Yerleşik yapay zekâ asistanı, kendi uç noktanla
isteğe bağlı bir sohbettir.

</details>

<details>
<summary><b>Başka yapay zekâ sağlayıcılarını veya yerel modelleri kullanabilir miyim?</b></summary>

Yapay zekâ asistanı ve satır içi tamamlama, OpenAI uyumlu herhangi bir URL'yi ya da sağlayıcının
kendi komut satırı programını kullanır (**Experimental**); tamamlamanın kendine ait bir modeli ve uç
noktası olabilir, örneğin küçük bir yerel kod modeli. Ferris IDEA'da yerleşik bir sağlayıcı yok;
anahtar işletim sisteminin anahtar zincirinde kalır. MCP üzerinden bağladığın bir ajan, Ferris
IDEA'dan bağımsız olarak kendi modelini kullanır.

</details>

<details>
<summary><b>Bir ajan pencerede tıklayarak gezinebilir mi?</b></summary>

Kısmen (**Experimental**), varsayılan olarak kapalı ve kendine ait `ui` yetkisinin arkasında.
Pencere komutları dosyaları, araç pencerelerini ve ayar sayfalarını açar ve izin verilen eylemleri
tetikler; tıklamalar ve tuşlar etkilerini bildiren öğelere ulaşır; metin editörlere ve açılır pencere
alanlarına gider; pencerenin ekran görüntüleri macOS'ta çalışır. [1.5'teki yenilikler](#whats-new-in-15)
altındaki animasyonlar bu şekilde yapıldı.

</details>

<details>
<summary><b>Çevrimdışı çalışır mı?</b></summary>

IDE, MCP sunucusu ve yerel araçlar ağa ve hesaba ihtiyaç duymaz. Ağı yalnızca senin istediklerin
(Git uzak depoları, HTTP istekleri, paket dizinleri, uzak makineler, açarsan yapay zekâ asistanı) ve
Ferris IDEA'nın güvenilen bir projede senin için başlattığı araçlar kullanır.

</details>

<details>
<summary><b>Ne kadar tutar?</b></summary>

Ferris IDEA'nın fiyatı, deneme süresi ve ücretli katmanı yok; [lisans](#license) koşulları geçerlidir.
Getirdiğin ajanın kendi maliyetleri vardır.

</details>

<details>
<summary><b>Açık kaynak mı?</b></summary>

Evet. 2026-11-25'ten beri Ferris IDEA, OSI onaylı bir açık kaynak lisansı olan Apache License 2.0
altındadır: rakip bir ürün dahil, her amaçla kullanabilir, değiştirebilir ve dağıtabilirsin. Ad ve
logo kapsanmaz ([TRADEMARKS.md](TRADEMARKS.md), İngilizce).

</details>

<details>
<summary><b>Referans IDE'nin yerini tutar mı?</b></summary>

Hayır. Referans işlevsel hedefi tanımlar. Ferris IDEA, öncelikli iki iş akışı için günlük olarak
kullanılabilir (1.0'dan beri stable aşaması); diğer birçok özellik referanstakinden daha az eksiksizdir.

</details>

<details>
<summary><b>Yapay zekâ ajanlarının yazdığı bir IDE'ye neden güveneyim?</b></summary>

Güvenme; denetle. Her özelliğin bir durum sözcüğü var, eksikler bu sayfada, spesifikasyonlar ve
testler depoda, ve ajanların uyduğu kurallar [AGENTS.md](AGENTS.md) içinde (İngilizce).

</details>

<a id="who-decides"></a>
## Kim karar veriyor?

Proje sahibi özel bir kişidir ve aynı zamanda lisans verendir. Kapsama, yayımlamaya ve güvenliği
zayıflatacak her şeye o karar verir. Ajanlar [AGENTS.md](AGENTS.md) altında önerir, uygular ve
inceler. Lisans verenin adı ve iletişim bilgileri [LICENSING.md](LICENSING.md) içinde; güvenlik
bildirimleri: [SECURITY.md](SECURITY.md) (ikisi de İngilizce).

Geliştirme özel bir çalışma deposunda yapılır. Bu depo, `DamienDrash/ferris-idea`, ondan geliştirme
geçmişi olmadan, yeni bir geçmişle dışa aktarımlar alır; her biri tek bir squash'lanmış pull request
olarak (yayımlanan her sürüm için ve bazen arada).

<a id="support-ferris-idea"></a>
## Ferris IDEA'yı destekle

<p align="center">
  <a href="https://github.com/sponsors/DamienDrash"><img alt="GitHub Sponsors'ta Ferris IDEA'ya sponsor ol" src="https://img.shields.io/badge/sponsor-GitHub%20Sponsors-4C566A?style=flat-square&logo=githubsponsors&logoColor=white"></a>
</p>

Ferris IDEA herkes için açık kaynak ve ücretsiz kalır, ve **sponsorluk IDE'de hiçbir şeyin kilidini
açmaz**: ücretli özellik yok, erken derleme yok, öncelik yok. Sponsorluk kod imzalamayı (noter onaylı
macOS indirmesi için Apple Developer Program, bir Windows derlemesi olduğunda bir Windows sertifikası),
macOS, Linux ve Windows için test makinelerini ve kodun çoğunun yazıldığı ve incelendiği yapay zekâ
kotalarını karşılar.

Sponsor olamıyor musun? [Bir hata bildir](https://github.com/DamienDrash/ferris-idea/issues), bir
yeniden üretme örneği gönder ya da başkalarına anlat; bir yıldız, başkalarının onu bulmasına yardım
eder.

<a id="contributing"></a>
## Katkıda bulunma

Issue'lar, yeniden üretme örnekleri ve güvenlik bildirimleri memnuniyetle karşılanır; dışarıdan gelen
kod, [Contributor License Agreement](docs/legal/CLA.md)'i kabul etmenden sonra birleştirilir. Önce
[CONTRIBUTING.md](CONTRIBUTING.md) ve [araştırma sınırlarını](docs/legal/RESEARCH_BOUNDARIES.md) oku,
ve güvenlik sorunlarını [SECURITY.md](SECURITY.md)'nin anlattığı gibi gizli olarak bildir (hepsi
İngilizce).

<a id="license"></a>
## Lisans

Ferris IDEA, [Apache License 2.0](LICENSE.md) (SPDX `Apache-2.0`) altında açık kaynaktır. **Hukuken
geçerli olan [LICENSE.md](LICENSE.md) içindeki İngilizce lisans metnidir; bu bölüm yalnızca bağlayıcı
olmayan bir özettir, hukuki tavsiye değildir ve hiçbir koşulu değiştirmez.**

Kısaca: ticari kullanım dahil her amaçla kullanabilir, derleyebilir, değiştirebilir ve
dağıtabilirsin. Senden bir kopya alan herkes, lisansı ve [NOTICE](NOTICE) dosyasını da almalı, ve
değiştirilmiş dosyalar değiştirildiklerini belirtmelidir. Lisans, her katkıda bulunandan bir patent
lisansı içerir. 2026-11-25'ten önce yayımlanan sürümler PolyForm Shield License 1.0.0 altındaydı. Lisans
veren ve iletişim: [LICENSING.md](LICENSING.md) (İngilizce).

Ferris IDEA, yasanın izin verdiği ölçüde garantisiz, olduğu gibi sunulur (lisans, bölüm 7 ve 8).
Onunla açtığın şeylerin yedeğini al.

Ad ve logo lisans kapsamında değildir: [TRADEMARKS.md](TRADEMARKS.md), projenin bunların nasıl
kullanılmasını istediğini anlatır. "Ferris IDEA" tescilli bir marka değildir. Üçüncü taraf parçalar
kendi lisanslarını korur: [NOTICE](NOTICE), [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md),
[LICENSES](docs/legal/THIRD_PARTY_LICENCES.md) ve [PROVENANCE.md](docs/legal/PROVENANCE.md).

<a id="independent-project-notice"></a>
## Bağımsız proje bildirimi

Ferris IDEA bağımsız bir araştırma projesidir. JetBrains veya ArtCraft ekibiyle bağlantılı değildir,
onlar tarafından onaylanmamış veya desteklenmemiştir. JetBrains, IntelliJ IDEA ve DataGrip, JetBrains
s.r.o.'nun ticari markalarıdır; ArtCraft, ArtCraft Team'in ticari markasıdır. Diğer tüm adlar ilgili
sahiplerinin ticari markalarıdır.

<a id="acknowledgements"></a>
## Teşekkürler

- **IntelliJ Platform, Community Edition** (`JetBrains/intellij-community`, Apache-2.0): pakete dahil
  tuş haritaları, tema ve renk şeması dosyaları ve açık alanların simgeleri değiştirilmemiş
  kopyalardır; Ferris IDEA temaları Islands temalarından türer ve renkleri geçersiz kılar. Açık
  alanların kuralları, varsayılan değerleri, eylem kimlikleri ve menü başlıkları aynı kaynaklardan
  yeniden ifade edildi. Hepsi [PROVENANCE.md](docs/legal/PROVENANCE.md) içinde kayıtlıdır.
- **JetBrains Mono** (SIL OFL 1.1), editör yazı tipi, lisans dosyasıyla birlikte değiştirilmeden
  pakete dahil edildi.
- Rasmus Andersson'un **Inter** yazı tipi (SIL OFL 1.1): bu sayfanın başındaki banner'ın sloganı,
  JetBrains Mono ile birlikte onun hatlarından çizildi; banner'da hiçbir yazı tipi dosyası yok.
- **Nord** renk paleti (MIT): Ferris IDEA temalarının ve markasının renk değerleri.
- Bu projenin üzerinde durduğu Rust kütüphaneleri, aralarında GPUI, tree-sitter, ropey, gix, rmcp,
  wasmi, rustls, snow ve libcrux, ve her dilin topluluğunun dil sunucuları ve hata ayıklama
  bağdaştırıcıları. Tam liste [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) içinde.
- Language Server Protocol, Debug Adapter Protocol ve Model Context Protocol spesifikasyonları.
- Davranış kuralları için [Contributor Covenant](https://www.contributor-covenant.org/). Bu sayfanın
  yapısı ArtCraft depolarının README geleneklerini izler; bağlantı yok.
