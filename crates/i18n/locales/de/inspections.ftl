### Names and descriptions of the inspections (SPEC-0315)
### needs native review

inspection-language-java = Java
inspection-language-kotlin = Kotlin
inspection-language-javascript = JavaScript und TypeScript
inspection-language-python = Python
inspection-language-properties = Properties
inspection-language-prose = Natürliche Sprache
inspection-language-general = Allgemein
inspection-disable-rule = Regel '{ $name }' abschalten
inspection-reported = Gemeldet:
inspection-fixed = Nach der Schnellkorrektur:
inspection-line-removed = Nach der Schnellkorrektur ist die Zeile entfernt.
inspection-declaration-removed = Nach der Schnellkorrektur ist die Deklaration entfernt.
inspection-statement-deleted = Nach der Schnellkorrektur ist die Anweisung gelöscht.

inspection-name-java-empty-catch = Leerer 'catch'-Block
inspection-about-java-empty-catch = Meldet einen 'catch'-Block ohne Inhalt, auch ohne Kommentar. Eine Ausnahme, die gefangen und verworfen wird, verbirgt Fehler und erschwert die Fehlersuche. Behandeln Sie sie, protokollieren Sie sie oder erklären Sie in einem Kommentar, warum man sie ignorieren kann.

inspection-name-kotlin-empty-catch = Leerer 'catch'-Block
inspection-about-kotlin-empty-catch = Meldet einen 'catch'-Block ohne Inhalt, auch ohne Kommentar. Eine stillschweigend verschluckte Ausnahme verbirgt Fehler. Behandeln Sie sie, protokollieren Sie sie oder erklären Sie in einem Kommentar, warum man sie ignorieren kann.

inspection-name-python-bare-except = Zu breite Ausnahmeklausel
inspection-about-python-bare-except = Meldet eine 'except:'-Klausel ohne Ausnahmetyp. Eine solche Klausel fängt auch SystemExit und KeyboardInterrupt, deshalb lässt sich ein Programm eventuell nicht beenden. Nennen Sie die erwarteten Ausnahmen oder mindestens 'Exception'.

inspection-name-python-shadows-name = Name verdeckt einen Namen eines äußeren Gültigkeitsbereichs
inspection-about-python-shadows-name = Meldet einen Parameter oder eine lokale Variable einer Funktion mit dem Namen einer Variable, Funktion, Klasse oder eines Imports des Moduls oder einer umschließenden Funktion. In der Funktion ist der äußere Name nicht mehr lesbar, und man kann beide verwechseln. Wird der lokale Name später entfernt, wird unbemerkt der äußere verwendet. Benennen Sie einen der beiden um. Namen mit führendem Unterstrich, 'self', 'cls' sowie als 'global' oder 'nonlocal' deklarierte Namen werden nicht gemeldet.

inspection-name-python-method-could-be-static = Methode verwendet 'self' nicht
inspection-about-python-method-could-be-static = Meldet eine Methode einer Klasse, die 'self' nie verwendet. Eine solche Methode hängt nicht von der Instanz ab: Sie kann eine '@staticmethod' oder eine Funktion des Moduls sein, und man sieht dann sofort, dass sie keinen Zustand berührt. Nicht gemeldet werden Methoden mit Dekorator, spezielle Methoden wie '__len__', Platzhalterrümpfe ('pass', '...', ein Docstring, 'raise NotImplementedError') sowie Methoden von Klassen mit Basisklasse oder Metaklasse und von Testklassen ('Test...'), weil sie die Instanz eventuell annehmen müssen. Die Schnellkorrektur 'Make method static' fügt '@staticmethod' hinzu und entfernt 'self'. Aufrufe über eine Instanz funktionieren weiterhin.

inspection-name-python-unused-import = Nicht verwendeter Import
inspection-about-python-unused-import = Findet den Import eines Python-Moduls, dessen Namen nichts in der Datei liest, auch nicht '__all__', eine Zeichenketten-Annotation oder ein '# type:'-Kommentar. pyright markiert den Import als nicht verwendet. Diese Prüfung gibt der Stelle ihre Schnellkorrekturen: 'Remove unused import' entfernt den Namen, oder die Anweisung, wenn keiner übrig bleibt, nach den Regeln von Importe optimieren ohne ruff (Importe in einem Block oder mit Kommentar bleiben). 'Optimize imports' führt Importe optimieren aus. Standardmäßig zeigt die Prüfung nichts an und bietet nur die Korrekturen. Die '__init__.py' eines Pakets und Dateien mit 'import *', 'globals()' oder 'exec' bleiben außen vor.

inspection-name-python-unused-variable = Lokale Variable wird nie gelesen
inspection-about-python-unused-variable = Findet in einer Funktion 'name = expression', wenn die Funktion den Namen nie liest, auch nicht in einer verschachtelten Funktion oder über '+='. 'Remove assignment target' behält den Ausdruck als Anweisung, ein Aufruf darin läuft also weiter. 'Remove statement' wird nur für Werte angeboten, die nichts bewirken können (Literale, Container daraus, ein Lambda), und entfernt die Zeile oder lässt in einem sonst leeren Block 'pass' stehen. Namen mit führendem '_', Parameter, 'global'- und 'nonlocal'-Namen und Funktionen mit 'locals()' bleiben außen vor. Standardmäßig zeigt die Prüfung nichts an und bietet nur die Korrekturen.

inspection-name-python-unresolved-name = Name ist nicht definiert
inspection-about-python-unresolved-name = Findet einen Namen, den eine Funktion liest und den kein Gültigkeitsbereich definiert: weder die Funktion, noch eine umschließende Funktion oder Klasse, noch das Modul (auch weiter unten) oder die eingebauten Namen von Python. 'Import' fügt ein 'from module import name' für jedes Modul des Projekts hinzu, das den Namen auf oberster Ebene definiert, und für jedes Modul der Standardbibliothek, das ihn anbietet, oder 'import name' für ein Modul der Standardbibliothek. 'Create parameter' hängt ihn an die Parameter der Funktion an, wenn diese nur einfache Namen sind. Aufrufer werden nicht geändert, ein Aufruf ohne den Parameter schlägt also fehl. Bei Standardwerten, '*', '/', '*args' oder '**kwargs' wird kein Parameter angelegt, weil sich die Argumente der Aufrufer verschieben würden. Standardmäßig zeigt die Prüfung nichts an und bietet nur die Korrektur. pyright meldet den Namen.

inspection-name-js-coercing-equality = Gleichheitsoperator kann Typumwandlung auslösen
inspection-about-js-coercing-equality = Meldet '==' und '!=' in JavaScript und TypeScript, außer bei Vergleichen mit null oder undefined. Diese Operatoren wandeln die Operanden vor dem Vergleich um, deshalb ist '0 == ""' wahr. Die strikten Operatoren '===' und '!==' vergleichen ohne Umwandlung.

inspection-name-any-conflict-marker = Merge-Konfliktmarkierung
inspection-about-any-conflict-marker = Meldet die Markierungszeilen, die Git in einer Datei hinterlässt, wenn ein Merge nicht abgeschlossen werden konnte. Eine Datei mit Markierungen lässt sich meist nicht kompilieren und enthält noch beide Versionen der geänderten Zeilen. Lösen Sie den Konflikt und entfernen Sie die Markierungen. Geprüft werden nur Dateien mit einer öffnenden Markierungszeile, eine unterstrichene Markdown-Überschrift wird also nicht gemeldet.

inspection-name-java-unused-import = Nicht verwendeter Import
inspection-about-java-unused-import = Meldet einen Einzeltyp- oder statischen Import, dessen Name nirgends in der Datei verwendet wird, auch nicht in einem Javadoc-Link. Nicht verwendete Importe überladen die Datei und können verbergen, von welchen Typen eine Klasse wirklich abhängt. Importe mit Platzhalter bleiben unberührt.

inspection-name-java-unused-local = Nicht verwendete lokale Variable
inspection-about-java-unused-local = Meldet eine lokale Variable, deren Wert später in ihrem Block nie gelesen wird. Sie ist ein Überbleibsel oder ein Zeichen, dass der Code sie eigentlich verwenden sollte. Die Schnellkorrektur entfernt die Deklaration nur, wenn dabei nichts mit Seiteneffekt verschwindet.

inspection-name-java-unused-private = Nicht verwendetes privates Member
inspection-about-java-unused-private = Meldet ein privates Feld oder eine private Methode, die nichts in der Datei verwendet. Private Member sind aus anderen Dateien nicht erreichbar, ein solches Member ist also toter Code. Annotierte Member und die Serialisierungsmethoden gelten als verwendet.

inspection-name-java-unused-parameter = Nicht verwendeter Parameter
inspection-about-java-unused-parameter = Meldet einen Parameter einer privaten Methode oder eines privaten Konstruktors, den der Rumpf nie erwähnt. Die Aufrufer übergeben einen Wert, der weggeworfen wird, was oft auf eine vergessene Verwendung hinweist. Es gibt keine Schnellkorrektur, denn das Entfernen ändert jeden Aufruf.

inspection-name-java-boolean-literal-comparison = Vergleich mit einem booleschen Literal
inspection-about-java-boolean-literal-comparison = Meldet den Vergleich eines booleschen Ausdrucks mit 'true' oder 'false'. Der Vergleich bringt nichts und liest sich schlechter als der Ausdruck selbst oder seine Verneinung.

inspection-name-java-size-zero = Größe mit null verglichen
inspection-about-java-size-zero = Meldet 'size()' oder 'length()' im Vergleich mit null, wenn der Empfänger in der Datei als String, Collection- oder Map-Typ deklariert ist. 'isEmpty()' sagt dasselbe direkter und ist nie langsamer.

inspection-name-java-self-assignment = Variable wird sich selbst zugewiesen
inspection-about-java-self-assignment = Meldet eine Variable oder ein Feld, das sich selbst zugewiesen wird. Die Anweisung hat keine Wirkung und meint meist einen anderen Wert, zum Beispiel einen gleichnamigen Parameter.

inspection-name-java-empty-if = 'if'-Anweisung mit leerem Rumpf
inspection-about-java-empty-if = Meldet eine 'if'-Anweisung, deren Rumpf nur ein Semikolon ist. Das Semikolon beendet die Anweisung, der folgende Block läuft also unabhängig von der Bedingung.

inspection-name-java-constant-condition = Konstante Bedingung
inspection-about-java-constant-condition = Meldet 'if (true)', 'if (false)' und 'while (false)'. Eine Bedingung, die sich nie ändert, macht einen Zweig tot oder immer aktiv, oft nach dem Debuggen. 'while (true)' als Endlosschleife ist in Ordnung.

inspection-name-java-duplicate-condition = Doppelte Bedingung in einer 'if'-Kette
inspection-about-java-duplicate-condition = Meldet eine Bedingung, die in einer Kette aus 'if' und 'else if' zweimal vorkommt. Der zweite Zweig kann nie laufen, eine der Bedingungen ist also vermutlich falsch.

inspection-name-java-print-stack-trace = Aufruf von printStackTrace()
inspection-about-java-print-stack-trace = Meldet 'printStackTrace()' ohne Argumente. Der Trace geht auf die Standardfehlerausgabe statt ins Protokoll der Anwendung und geht dort leicht verloren. Protokollieren Sie die Ausnahme.

inspection-name-java-boxing-constructor = Veralteter Boxing-Konstruktor
inspection-about-java-boxing-constructor = Meldet 'new Integer(...)' und die Konstruktoren der anderen sieben Wrapper-Typen. Sie sind seit Java 9 veraltet und erzeugen immer ein neues Objekt, während 'valueOf' zwischengespeicherte wiederverwenden kann.

inspection-name-java-empty-block = Leerer 'finally'- oder 'synchronized'-Block
inspection-about-java-empty-block = Meldet einen leeren 'finally'-Block oder leeren 'synchronized'-Block ohne Kommentar. Ein leeres 'finally' tut nichts, und ein leerer 'synchronized'-Block ist selten beabsichtigt.

inspection-name-java-equals-hash-code = equals() und hashCode() nicht paarweise
inspection-about-java-equals-hash-code = Meldet eine Klasse, die 'equals(Object)' ohne 'hashCode()' deklariert oder umgekehrt. Gleiche Objekte müssen gleiche Hashcodes haben, sonst verlieren oder verdoppeln Hash-Maps und Hash-Sets sie.

inspection-name-java-string-equality = Stringvergleich mit '=='
inspection-about-java-string-equality = Meldet '==' oder '!=' zwischen Strings. Diese Operatoren vergleichen die Objektidentität, zwei Strings mit denselben Zeichen können also ungleich sein. Vergleichen Sie den Inhalt mit 'equals'.

inspection-name-java-boxed-equality = Boxed-Werte mit '==' verglichen
inspection-about-java-boxed-equality = Meldet '==' oder '!=' zwischen zwei Boxed-Werten desselben Typs, etwa zwei Integer-Variablen. Die Operatoren vergleichen Referenzen, was nur bei kleinen zwischengespeicherten Werten zufällig funktioniert.

inspection-name-java-ignored-result = Ergebnis eines Methodenaufrufs ignoriert
inspection-about-java-ignored-result = Meldet einen Aufruf auf einem unveränderlichen Wert, dessen Ergebnis verworfen wird, etwa 's.trim();'. Der Wert selbst ändert sich nicht, der Aufruf hat also keine Wirkung.

inspection-name-java-equals-incompatible = equals() zwischen nicht verwandten Typen
inspection-about-java-equals-incompatible = Meldet 'equals()' zwischen zwei Werttypen, die nie gleich sein können, etwa String und Integer. Das Ergebnis ist immer false, was fast sicher ein Fehler ist.

inspection-name-java-array-to-string = Array als Referenz ausgegeben
inspection-about-java-array-to-string = Meldet ein Array, das direkt ausgegeben, verkettet oder in einen String umgewandelt wird. Das ergibt Typ und Hashcode, nicht die Elemente. 'Arrays.toString' zeigt den Inhalt.

inspection-name-java-array-equals = Arrays mit equals() verglichen
inspection-about-java-array-equals = Meldet 'equals()' auf einem Array. Arrays erben den Identitätsvergleich, zwei Arrays mit denselben Elementen sind also nicht gleich. 'Arrays.equals' vergleicht den Inhalt.

inspection-name-java-integer-division = Ganzzahldivision im Gleitkommakontext
inspection-about-java-integer-division = Meldet eine Division zweier Ganzzahlen, deren Ergebnis als Gleitkommawert verwendet wird. Der Bruchteil wird vor der Umwandlung abgeschnitten, deshalb ist 'double d = 1 / 2' gleich 0.

inspection-name-java-redundant-cast = Überflüssiger Typ-Cast
inspection-about-java-redundant-cast = Meldet einen Cast einer Variable auf genau den Typ, mit dem sie in der Datei deklariert ist. Der Cast ändert nichts und erzeugt nur Rauschen.

inspection-name-java-field-may-be-final = Feld kann 'final' sein
inspection-about-java-field-may-be-final = Meldet ein privates Feld mit Initialisierung, dem in der Datei nirgends sonst etwas zugewiesen wird. Mit final wird dokumentiert, dass es sich nicht ändert, und der Compiler hält das ein.

inspection-name-java-null-dereference = Dereferenzierung eines null-Werts
inspection-about-java-null-dereference = Meldet einen Methodenaufruf oder Feldzugriff auf einer lokalen Variable, die noch null ist: Sie wurde mit null (oder einem Bedingungsausdruck, der null sein kann) initialisiert, und nichts hat sie davor zugewiesen oder geprüft. Der Aufruf wirft zur Laufzeit eine NullPointerException.

inspection-name-kotlin-ignored-result = Ergebnis eines Methodenaufrufs ignoriert
inspection-about-kotlin-ignored-result = Meldet einen Aufruf auf einem unveränderlichen Wert, dessen Ergebnis verworfen wird, etwa 's.trim()' als Anweisung. Der Wert ändert sich nicht, der Aufruf hat also keine Wirkung.

inspection-name-kotlin-identity-equality = Identitätsvergleich von Werten
inspection-about-kotlin-identity-equality = Meldet '===' oder '!==' zwischen Werten wie Strings oder Zahlen. Die Identität sagt, ob zwei Referenzen auf dasselbe Objekt zeigen, nicht ob die Werte gleich sind. Verwenden Sie '==' und '!='.

inspection-name-kotlin-array-equality = Arrays mit '==' verglichen
inspection-about-kotlin-array-equality = Meldet '==' oder 'equals()' zwischen Arrays. Arrays werden nach Identität verglichen, zwei Arrays mit denselben Elementen sind also nicht gleich. 'contentEquals' vergleicht die Elemente.

inspection-name-kotlin-array-to-string = Array als Referenz ausgegeben
inspection-about-kotlin-array-to-string = Meldet ein Array, das ausgegeben, in ein String-Template eingesetzt oder mit 'toString()' umgewandelt wird. Das zeigt Typ und Hashcode, nicht die Elemente. 'contentToString()' zeigt den Inhalt.

inspection-name-kotlin-equals-incompatible = equals() zwischen nicht verwandten Typen
inspection-about-kotlin-equals-incompatible = Meldet 'equals()' zwischen zwei Werttypen, die nie gleich sein können, etwa String und Int. Das Ergebnis ist immer false.

inspection-name-kotlin-integer-division = Ganzzahldivision in Gleitkommazahl umgewandelt
inspection-about-kotlin-integer-division = Meldet eine Ganzzahldivision, die danach in eine Gleitkommazahl umgewandelt wird. Der Bruchteil ist bei der Umwandlung schon verloren. Wandeln Sie zuerst einen Operanden um.

inspection-name-kotlin-unused-private = Nicht verwendete private Deklaration
inspection-about-kotlin-unused-private = Meldet eine private Klasse, Funktion oder Eigenschaft, deren Name sonst nirgends in der Datei vorkommt. Private Deklarationen sind aus anderen Dateien nicht erreichbar, eine solche ist also toter Code. Nicht gemeldet werden annotierte Deklarationen, Deklarationen in einer annotierten Klasse, Overrides, Operatoren und 'main'.

inspection-name-kotlin-unused-declaration = Nicht verwendete Deklaration
inspection-about-kotlin-unused-declaration = Meldet nicht private Kotlin-Klassen, -Objekte, -Funktionen und -Eigenschaften, die nichts im Projekt verwendet, gezählt über Java- und Kotlin-Dateien mit dem projektweiten Referenzindex. Eine Eigenschaft gilt auch über ihren Java-Getter und -Setter als verwendet. Einstiegspunkte wie main-Funktionen, annotierte Deklarationen, Overrides, Operatorfunktionen und die Eigenschaften von Datenklassen gelten als verwendet. Entfernen Sie nicht verwendeten Code oder behalten Sie ihn mit @Suppress("unused").

inspection-name-kotlin-unused-parameter = Nicht verwendeter Parameter
inspection-about-kotlin-unused-parameter = Meldet einen Parameter einer privaten Funktion, den der Rumpf nie erwähnt. Die Aufrufer übergeben einen Wert, der weggeworfen wird, was oft auf eine vergessene Verwendung hinweist. Funktionen, die als Referenz ('::name') übergeben werden, behalten ihre Parameter.

inspection-name-grazie-repeated-word = Wiederholtes Wort
inspection-about-grazie-repeated-word = Meldet dasselbe Wort, das in Kommentaren, Markdown- oder Textdateien zweimal hintereinander steht. Solche Dopplungen sind fast immer Tippfehler.

inspection-name-grazie-article = Artikel vor Vokal oder Konsonant
inspection-about-grazie-article = Meldet 'a' vor einem Wort, das mit einem Vokallaut beginnt, oder 'an' vor einem Konsonantenlaut. Der falsche Artikel liest sich wie ein Tippfehler.

inspection-name-grazie-typo = Tippfehler
inspection-about-grazie-typo = Meldet Wörter in Kommentaren, Markdown- und Textdateien, die nicht im Wörterbuch stehen, mit Vorschlägen. Wörter des Projektwörterbuchs und im Code verwendete Namen werden nicht gemeldet. Über die Schnellkorrekturen kann ein Wort ins Projektwörterbuch gespeichert werden.

inspection-name-grazie-other-variant = Schreibweise der anderen englischen Variante
inspection-about-grazie-other-variant = Meldet ein Wort in Kommentaren, Markdown- und Textdateien, das nach der anderen englischen Variante geschrieben ist als nach der des gewählten Wörterbuchs, zum Beispiel eine amerikanische Schreibweise bei English (United Kingdom). Die Schnellkorrektur schreibt die gewählte Schreibweise. Gilt nur, solange genau eines der beiden eingebauten englischen Wörterbücher gewählt ist.

inspection-name-grazie-mixed-spelling = Gemischte englische Schreibweise
inspection-about-grazie-mixed-spelling = Meldet die seltenere von zwei Schreibweisen eines Worts in derselben Datei, etwa 'organise', wo 'organize' häufiger steht. Die Schnellkorrektur schreibt die andere Schreibweise, damit der Text einheitlich ist.

inspection-name-properties-duplicate-key = Doppelter Property-Schlüssel
inspection-about-properties-duplicate-key = Meldet einen Schlüssel, der in einer .properties-Datei mehrfach vorkommt. Beim Laden zählt nur der letzte Wert, der frühere geht also unbemerkt verloren.

inspection-name-properties-missing-in-bundle = Property fehlt in anderen Dateien ihres Resource Bundles
inspection-about-properties-missing-in-bundle = Meldet einen Schlüssel, der in anderen Dateien desselben Resource Bundles fehlt, etwa einen Schlüssel aus Messages.properties, den Messages_de.properties nicht hat. Benutzer dieser Sprache sehen dann den Ersatztext.

inspection-name-properties-trailing-spaces = Leerzeichen am Ende des Property-Werts
inspection-about-properties-trailing-spaces = Meldet Leerzeichen am Ende eines Property-Werts. Sie gehören zum Wert, was selten beabsichtigt ist und in den meisten Editoren unsichtbar bleibt.

inspection-name-java-anonymous-to-lambda = Anonyme Klasse kann ein Lambda sein
inspection-about-java-anonymous-to-lambda = Meldet eine anonyme Klasse eines funktionalen Interfaces (Runnable, Comparator, die Interfaces von java.util.function oder ein Interface derselben Datei mit einer abstrakten Methode), deren einziges Member diese Methode ist und die weder this noch super verwendet. Ein Lambda sagt dasselbe mit weniger Code. Die Schnellkorrektur liefert gleich die kürzeste Form: ein Ausdrucks-Lambda für eine einzelne Anweisung, eine Methodenreferenz, wo die Anweisung sie zulässt.

inspection-name-java-statement-lambda = Anweisungs-Lambda kann ein Ausdrucks-Lambda sein
inspection-about-java-statement-lambda = Meldet ein Lambda, dessen Block eine einzige return- oder Ausdrucksanweisung und keinen Kommentar enthält. Der Ausdruck allein ist kürzer und liest sich als Wert. Nicht gemeldet, wo eine Runnable- und eine Callable-Überladung die beiden Formen unterscheiden könnten, etwa bei submit.

inspection-name-java-lambda-to-method-ref = Lambda kann eine Methodenreferenz sein
inspection-about-java-lambda-to-method-ref = Meldet ein Lambda, das seine Parameter nur der Reihe nach an eine Methode oder einen Konstruktor weitergibt, sodass eine Methodenreferenz an seine Stelle treten kann. Der Empfänger muss ein einfacher Name, this, super oder der erste Parameter mit deklariertem Typ sein. Ein Empfänger mit Aufruf bleibt unberührt, weil eine Methodenreferenz ihn nur einmal auswerten würde. Die Meldung nennt die Referenz.

inspection-name-java-unused-declaration = Nicht verwendete Deklaration
inspection-about-java-unused-declaration = Meldet nicht private Klassen, Methoden und Felder, die nichts im Projekt verwendet. Es ist eine globale Prüfung: Sie läuft in Code prüfen über den projektweiten Referenzindex und nicht beim Tippen. Einstiegspunkte wie main-Methoden, annotierte Member, Testklassen und Methoden, die eine Bibliotheksmethode implementieren können, gelten als verwendet. Entfernen Sie nicht verwendeten Code oder behalten Sie ihn mit @SuppressWarnings("unused").
