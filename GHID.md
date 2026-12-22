# BubbleSift pentru Mac

Găsește clipurile, pozele și fișierele mari din Mesaje, inclusiv ce ai trimis tu. Poți verifica fiecare rezultat în conversația originală înainte să decizi ce ștergi.

[Descarcă versiunea pentru Apple Silicon](https://github.com/s1lviu/BubbleSift/releases/tag/v0.2.0) · [Compilare din surse](README.md#build-from-source) · [English](README.md)

Aplicația vizează macOS 14 sau mai nou. Versiunea de test are o semnătură locală și nu este notarizată de Apple. Dacă [macOS blochează deschiderea](https://support.apple.com/en-us/102445), poți verifica sursele și compila aplicația local.

## Prima deschidere

1. Dezarhivează fișierul ZIP, mută **BubbleSift.app** în **Applications** și deschide-o din Finder. Dacă vezi direct lista, poți trece la filtre.
2. Dacă apare **Connect Messages**, apasă **Choose Messages Folder...**. Fereastra ar trebui să se deschidă în `~/Library/Messages`. Lasă fișierele neselectate și apasă **Choose Messages**. Dacă se deschide alt dosar, apasă **Cancel**, apoi **Copy path**, redeschide selectorul, apasă ⇧⌘G și lipește calea.
3. Dacă accesul rămâne blocat, apasă **Open Files & Folders**. Pe macOS 27.3 sau mai nou, caută **BubbleSift** în listă. Dacă lipsește, apasă **+** și adaugă aplicația din **Applications**. O poți localiza cu **Show in Finder**. Când apare **Choose Folder**, alege [doar dosarul Messages](https://support.apple.com/en-us/149699).
4. Revino în BubbleSift. Aplicația verifică automat dacă poate citi indexul. Poți repeta verificarea cu **Check again**. Redeschide aplicația dacă macOS îți cere acest lucru.

Accesul poate diferi între lansarea din Terminal și cea din Finder. După o recompilare cu semnătură locală, [macOS poate cere din nou permisiunea](https://developer.apple.com/forums/thread/678819). Scanarea și filtrele funcționează fără UI Assist.

## Cum găsești mesajele mari

1. La **Direction**, alege **Sent by me** pentru ce ai trimis, **Received** pentru ce ai primit sau **Both** pentru ambele. Pe fiecare rând vezi direcția.
2. Alege **Attachments** și scrie, de exemplu, **50** la **Min MB**. Pragul se aplică atașamentelor care corespund filtrelor, însumate pe fiecare mesaj. Un album poate trece pragul chiar dacă fiecare poză e mică. **Largest** pune mesajele mari la început.
3. Pentru mesaje mai vechi de 1 ianuarie 2023, apasă **Any date** lângă **Before**. Apasă anul din calendar, alege **2023**, apoi **Jan** și **1**. **Before** exclude ziua aleasă, iar **Since** o include. **Clear date** elimină o singură limită.
4. Apasă pe un **Chat** pentru a păstra doar conversația respectivă. **Reveal names** afișează etichete și nume de fișiere care pot include numere de telefon. Pentru a vedea și mesajele fără atașamente, alege **All types**, golește **Min MB** și debifează **Has iCloud record**.

**Has iCloud record** păstrează în calcul doar atașamentele cărora Mac-ul le-a asociat un identificator de înregistrare iCloud. Acesta nu este adresa contului tău Apple. Dimensiunile provin din indexul local. Mesajele pot fi încă în curs de sincronizare, iar spațiul recuperat efectiv poate diferi de totalul afișat.

## Mai multe mesaje cu o singură confirmare

1. Apasă pe eticheta **Chat** înainte să bifezi rândurile. Sortează după **Newest** sau **Oldest**. Cu **Both** și **All types** vezi și ce se află între mesajele dorite.
2. Bifează cel puțin două mesaje apropiate din conversație, activează **UI Assist** și apasă **Select in Messages**. Lasă fereastra Mesaje nemișcată.
3. Dacă scrie **Auto ready**, BubbleSift încearcă să selecteze grupul și verifică fiecare clic. Dacă scrie **Ready** sau selecția automată se oprește, urmează contururile. Pentru un interval continuu, fă clic pe primul balon și ține apăsat **Shift** când faci clic pe ultimul. Pentru mesaje separate, fă clic pe primul și folosește **⌘-clic** pe fiecare dintre celelalte.
4. Verifică numărul de mesaje, conversația, datele, albumele întregi și baloanele selectate. Contururile verzi confirmă că selecția vizibilă corespunde baloanelor găsite. Dacă totul este corect, [apasă Delete și confirmă o singură dată în Mesaje](https://support.apple.com/guide/messages/delete-messages-and-conversations-icht1035/mac). Ștergerea se propagă pe dispozitivele sincronizate.

Dacă selecția e greșită, fă clic în spațiul gol din conversație ca să o anulezi. **Close guide** închide doar ghidul. **Clear** elimină bifele din BubbleSift. Aplicația nu apasă Delete pentru un grup.

Baloanele trebuie să fie vizibile împreună în aceeași conversație. BubbleSift compară ora, direcția și ordinea. Acestea nu garantează identitatea mesajului. Dacă apar potriviri ambigue, linkuri, albume sau mesaje ascunse din același minut, încearcă un grup mai mic sau folosește **Open next selected**.

**Request Auto** este opțional. macOS poate cere [controlul întregului Mac și al tuturor aplicațiilor](https://support.apple.com/en-us/149699). Acordă acest acces doar unei versiuni în care ai încredere. Revino în BubbleSift și apasă **Recheck**. Pentru modul ghidat poți limita accesul la Mesaje atunci când macOS îți oferă opțiunea.

## Cum ștergi un mesaj

- Apasă **Open** sau bifează mai multe rânduri și folosește **Open next selected**. Se deschide câte un rezultat. Bifarea pregătește lista de verificat. Schimbarea filtrelor golește selecția.
- În Mesaje verifică discuția, ziua, ora și conținutul. Deschiderea conversației o poate marca drept citită. Verifică tot albumul, inclusiv fișierele care nu corespund filtrului. Selectează mesajul dorit și apasă **Delete** doar dacă ești sigur. Cu Mesaje în iCloud activat, [ștergerea se propagă pe dispozitivele sincronizate](https://support.apple.com/ro-ro/guide/messages/icht1035/26.0/mac/27).
- Revino în BubbleSift. Apasă **Refresh** dacă indexul încă se actualizează. Aplicația citește baza de date în regim doar pentru citire și nu golește „Șterse recent”.

## Automatizare opțională

1. Bifează **UI Assist**. Dacă lipsește accesul, apasă butonul verde **Open Settings** de lângă avertisment. Pe macOS 27.3 se deschide **Privacy & Security → System & App Protection Override**. Pe versiunile anterioare, caută **Accessibility**. Dacă BubbleSift lipsește, apasă **+** și adaugă **BubbleSift.app**. Butonul **Show in Finder** îți arată unde este aplicația. Când apare **Choose Apps**, selectează doar **Messages**. Vezi [cum limitezi accesul pe Mac](https://support.apple.com/en-us/149699). Revino și apasă **Recheck**. Pentru a continua manual, debifează **UI Assist**.
2. Când vezi **Ready**, apasă **Open** sau **Open next selected**. Dacă un singur balon vizibil corespunde orei și direcției, BubbleSift îl marchează cu un contur verde și afișează automat previzualizarea. Panoul expiră după 90 de secunde.
3. Verifică discuția, ziua, balonul marcat și tot albumul, dacă există. Dacă mesajul este corect, apasă **Request Delete…** și verifică apoi confirmarea din Mesaje. Cu **Cancel** închizi previzualizarea.

Dacă sunt mai multe baloane la aceeași oră, apasă **Preview** lângă cel dorit pentru a vedea previzualizarea. Dacă vezi **Try Again**, adu tot balonul în zona vizibilă și apasă butonul pentru a relua căutarea. Ora și poziția nu identifică în mod unic un mesaj. Dacă ai dubii, anulează și verifică manual în Mesaje.

Pentru comenzile din Terminal și compilarea proiectului, vezi [README](README.md).
