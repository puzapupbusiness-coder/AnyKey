"use strict";
// Turns a description such as "open YouTube, wait 3 seconds, hold W for 2 seconds" into steps.
// Works offline with word lists, in all languages of the app, so it understands commands and
// not free conversation. What it does not understand is returned, never guessed.
//
// Steps: { do: "open", target } | { do: "key", keys, hold, times, gap } | { do: "type", text }
//      | { do: "click", button, at, x, y, hold, times, gap } | { do: "swipe", dir } | { do: "wait", ms }
// All times are in milliseconds; gap is the time from one press to the next. A key step presses
// its keys together. A swipe is a turn of the mouse wheel on a computer.
const Smart = (() => {
  const CJK = /[\u3040-\u30ff\u4e00-\u9fff]/;
  // Words match from their beginning, so "bas" also finds "basın"; "=" asks for the whole word.
  const WORDS = {
    open: "=open launch =visit goto =go =aç =açın =açıp =git =gir =girin =başlat çalıştır öffne =starte =gehe ouvre ouvrir =lance =va =abre abrir =entra =apri avvia =vai =abra acess откр запус зайд 開く 開いて 開け 起動 打开 启动 访问",
    wait: "wait =pause =sleep =bekle bekleyin =dur wart attend espera espere aguard aspett attesa подожд ждать жди 待つ 待って 待機 等待 等",
    hold: "hold =keep =down tut =basılı =tutun =halte halten gedrückt mainten =maintiens mantén manten tieni segur mantenha удерж зажм 長押し 押し続け 按住 长按",
    press: "press push =hit =bas =basın =basıp =tuşla drück =taste appuie appuy press puls presion premi =aperte =tecle нажм нажат 押す 押して 押し 按",
    type: "=type =write =tape =yaz =yazın =yazıp schreib =tippe écri escrib scriv digit напис напиш введ напечат 入力 书写 输入 写",
    click: "click =tap =taps =tapping =tipp tıkla =tık dokun klick clic cliqu clique cliq clicca toca toque tocca =toucher =touchez клик щёлк щелк косни クリック タップ 点击 单击 双击 点按",
    right: "=right sağ rechts =droit =droite derech destr direit прав 右",
    left: "=left sol links gauche izquierd sinistr esquerd лев 左",
    double: "double çift doppel doble doppio dupl двойн дважды ダブル 双击",
    long: "=long uzun =lang longue larg lungo longo долг 長押し 长按",
    swipe: "swipe scroll kaydır wisch gliss desliz scorr arrast свайп пролист スワイプ 滑动",
    up: "=up yukarı oben haut arriba =su =cima вверх 上",
    down: "=down aşağı unten abajo giù baixo вниз 下",
    search: "search =ara =arat =aratın =suche =such cherch busca =cerca pesquis найди поиск 検索 搜索",
    repeat: "repeat loop tekrarla =tekrar wiederhol répèt répét repit repet ripet повтор 繰り返 重复",
    forever: "forever endless infinite sürekli sonsuz durmadan endlos =ewig infini siempre infinit sempre бесконеч постоянно ずっと 無限 一直 无限",
    together: "together simultan same aynı birlikte gleichzeitig =zusammen ensemble =junto =juntos insieme одноврем вместе 同時 同时",
    every: "=every =her jede =alle chaque =cada ogni кажд ごと 毎 每",
    back: "=back =geri zurück retour atrás indietro voltar назад 戻る 返回",
    home: "=home anasayfa =ana startbildschirm accueil =inicio =início домой ホーム 主屏幕 主页",
  };
  const UNITS = [
    ["ms", 1, "ms|msec|milisaniye\\p{L}*|millise[ck]\\p{L}*|milisegundo\\p{L}*|milissegundo\\p{L}*|millisecond\\p{L}*|мс|миллисек\\p{L}*|ミリ秒|毫秒"],
    ["s", 1000, "sn|s|sec|secs|saniye\\p{L}*|second\\p{L}*|sekund\\p{L}*|segundo\\p{L}*|с|сек\\p{L}*|秒間|秒钟|秒"],
    ["m", 60000, "dk|min|mins|dakika\\p{L}*|minut\\p{L}*|мин\\p{L}*|分間|分钟|分"],
    ["h", 3600000, "saat\\p{L}*|hour\\p{L}*|stunde\\p{L}*|heure\\p{L}*|hora\\p{L}*|ore|ora|час\\p{L}*|時間|小时"],
  ];
  const TIMES = "kere|kez|defa|times|time|x|mal|fois|veces|vez|volte|volta|vezes|раза?|回|次";
  const NUMBERS = {
    yarım: 0.5, half: 0.5, bir: 1, one: 1, a: 1, an: 1, ein: 1, eine: 1, einer: 1, einem: 1, un: 1, une: 1, una: 1, uno: 1, um: 1, uma: 1, один: 1, одну: 1,
    iki: 2, two: 2, zwei: 2, deux: 2, dos: 2, due: 2, dois: 2, duas: 2, два: 2, две: 2, üç: 3, three: 3, drei: 3, trois: 3, tres: 3, tre: 3, três: 3, три: 3,
    dört: 4, four: 4, vier: 4, quatre: 4, cuatro: 4, quattro: 4, quatro: 4, четыре: 4, beş: 5, five: 5, fünf: 5, cinq: 5, cinco: 5, cinque: 5, пять: 5,
    altı: 6, six: 6, sechs: 6, seis: 6, sei: 6, шесть: 6, yedi: 7, seven: 7, sieben: 7, sept: 7, siete: 7, sette: 7, sete: 7, семь: 7,
    sekiz: 8, eight: 8, acht: 8, huit: 8, ocho: 8, otto: 8, oito: 8, восемь: 8, dokuz: 9, nine: 9, neun: 9, neuf: 9, nueve: 9, nove: 9, девять: 9,
    on: 10, ten: 10, zehn: 10, dix: 10, diez: 10, dieci: 10, dez: 10, десять: 10, yirmi: 20, twenty: 20, otuz: 30, thirty: 30,
    一: 1, 二: 2, 两: 2, 三: 3, 四: 4, 五: 5, 六: 6, 七: 7, 八: 8, 九: 9, 十: 10,
  };
  const KEYS = {
    Space: "space spacebar boşluk boşluğa boşluğu leertaste espace espacio spazio espaço пробел スペース 空格",
    Enter: "enter return entrée intro invio eingabetaste ввод エンター 回车",
    Escape: "esc escape kaçış échap エスケープ", Tab: "tab sekme табуляция",
    Backspace: "backspace geri silme", Delete: "delete del entf supprimer suprimir canc", CapsLock: "",
    ShiftLeft: "shift umschalt maj mayús maiusc シフト", ControlLeft: "ctrl control kontrol strg контрол コントロール",
    AltLeft: "alt option seçenek", MetaLeft: "cmd command komut win windows super",
    Home: "homekey", End: "endkey", PageUp: "pageup pgup", PageDown: "pagedown pgdn",
  };
  const KEY_OF = {};
  for (const [code, names] of Object.entries(KEYS)) for (const n of names.split(" ")) if (n) KEY_OF[n] = code;
  const MODIFIERS = ["ShiftLeft", "ControlLeft", "AltLeft", "MetaLeft"];
  const ARROW_WORD = /(^|\s)(arrows?|ok|oku|oka|okuna|oklar\p{L}*|pfeil\p{L}*|flèches?|flechas?|frecc\p{L}*|setas?|стрелк\p{L}*)(?=\s|$)|矢印|箭头|方向键/u;

  // Common shortcuts by what they do. "Mod" is Cmd on a Mac and Ctrl elsewhere.
  const ACTIONS = [
    ["Mod KeyC", "copy|kopyala\\p{L}*|kopier\\p{L}*|copie[rz]?|copiar?|copia(?:re)?|копир\\p{L}*|скопир\\p{L}*|コピー|复制"],
    ["Mod KeyV", "paste|yapıştır\\p{L}*|einfüg\\p{L}*|coller?|pegar?|incolla\\p{L}*|colar?|встав\\p{L}*|貼り付け|ペースト|粘贴"],
    ["Mod KeyX", "cut|kes(?:in)?|ausschneid\\p{L}*|coupe[rz]?|cortar?|taglia\\p{L}*|recort\\p{L}*|вырез\\p{L}*|切り取り|剪切"],
    ["Mod KeyZ", "undo|geri\\s+al\\p{L}*|rückgängig|annule[rz]?|deshacer?|annulla\\p{L}*|desfazer?|desfaça|отмен\\p{L}*|元に戻す|撤销"],
    ["Mod KeyA", "select\\s+(?:all|everything)|(?:tümünü|hepsini|her\\s?şeyi)\\s+seç\\p{L}*|alles\\s+(?:aus)?wähl\\p{L}*|(?:tout\\s+)?sélectionne\\p{L}*\\s+tout|selecciona\\p{L}*\\s+todo|seleziona\\p{L}*\\s+tutto|seleciona\\p{L}*\\s+tudo|выдели\\p{L}*\\s+вс[её]|すべて選択|全选"],
    ["Mod KeyS", "save|kaydet(?:in)?|speicher\\p{L}*|enregistre\\p{L}*|guardar?|guarda|salva\\p{L}*|сохран\\p{L}*|保存"],
    ["Mod KeyT", "(?:open\\s+(?:a\\s+)?)?new\\s+tab|yeni\\s+(?:bir\\s+)?sekme(?:\\s+aç\\p{L}*)?|neue[rn]?\\s+tab(?:\\s+öffnen)?|(?:ouvre\\s+(?:un\\s+)?)?nouvel\\s+onglet|(?:abre\\s+(?:una\\s+)?)?nueva\\s+pestaña|(?:apri\\s+(?:una\\s+)?)?nuova\\s+scheda|(?:abra\\s+(?:uma\\s+)?)?nova\\s+(?:aba|guia)|(?:откр\\p{L}*\\s+)?нов\\p{L}*\\s+вкладк\\p{L}*|新しいタブ(?:を開\\p{L}*)?|(?:打开)?新标签页?"],
    ["Mod KeyW", "close\\s+(?:the\\s+)?tab|sekmeyi\\s+kapat\\p{L}*|(?:schließe?\\s+(?:den\\s+)?tab|tab\\s+schließen)|ferme[rz]?\\s+l['’]onglet|cierra\\s+la\\s+pestaña|chiudi\\s+la\\s+scheda|feche\\s+a\\s+(?:aba|guia)|закр\\p{L}*\\s+вкладк\\p{L}*|タブを閉じ\\p{L}*|关闭标签页?"],
    ["Mod KeyR", "(?:refresh|reload)(?:\\s+(?:the\\s+)?page)?|(?:sayfayı\\s+)?yenile\\p{L}*|(?:seite\\s+)?neu\\s+laden|actualise\\p{L}*(?:\\s+la\\s+page)?|actualizar?(?:\\s+la\\s+página)?|aggiorna\\p{L}*(?:\\s+la\\s+pagina)?|atualiz\\p{L}*(?:\\s+a\\s+página)?|обнови\\p{L}*(?:\\s+страниц\\p{L}*)?|(?:ページを)?更新|刷新(?:页面)?"],
  ];
  const isMac = typeof navigator === "object" && /Mac/.test(navigator.userAgent);
  const action = (text) => {
    const found = ACTIONS.find(([, words]) => new RegExp(`^(?:please\\s+|lütfen\\s+)?(?:${words})(?:\\s+(?:it|et|yap|bunu|onu|them))?$`, "iu").test(text.trim()));
    return found && found[0].replace("Mod", isMac ? "MetaLeft" : "ControlLeft").split(" ");
  };

  const SITES = {
    youtube: "youtube.com", google: "google.com", gmail: "mail.google.com", instagram: "instagram.com", twitter: "x.com", tiktok: "tiktok.com",
    netflix: "netflix.com", twitch: "twitch.tv", facebook: "facebook.com", reddit: "reddit.com", github: "github.com", wikipedia: "wikipedia.org",
    whatsapp: "web.whatsapp.com", chatgpt: "chatgpt.com", claude: "claude.ai", amazon: "amazon.com", linkedin: "linkedin.com", pinterest: "pinterest.com",
  };
  const SEARCH = { youtube: "https://www.youtube.com/results?search_query=", google: "https://www.google.com/search?q=" };

  const lower = (s) => s.replace(/İ/g, "i").toLowerCase();
  const strip = (word) => word.replace(/['’´`].*$/u, "");
  const lists = Object.fromEntries(Object.entries(WORDS).map(([name, words]) => [name, words.split(" ").filter((w) => !w.includes(":"))]));

  // Forgives missing accents ("tikla") and small typing mistakes ("bekke", "clcik") in
  // command words. Names of apps, keys and texts are never changed.
  const plain = (s) => lower(s).replace(/ı/g, "i").replace(/ß/g, "ss").normalize("NFD").replace(/[\u0300-\u036f]/g, "");
  const COMMANDS = {
    tr: "tıkla bekle bekleyin tekrarla kaydır yukarı aşağı basılı saniye saniyede dakika birlikte sürekli başlat çalıştır boşluk boşluğa sonra ardından boyunca aynı anda sağ çift kere yaz aç uzun üç dört beş altı yapıştır kopyala sekme",
    en: "click press wait repeat scroll swipe search second seconds minute minutes double right left forever together launch space enter then times hold open type",
    other: "drücke öffne gedrückt klicke warte schreibe sekunden appuie maintiens attends écris répète pulsa mantén espera escribe premi aspetta scrivi pressione segure escreva clique",
  };
  // Words that are close to a command but mean something else.
  const LEAVE = new Set("time tame sight light night fight weight wright write white wit lift loft soft open pen opera speed press dress words word world hello halo hole home hope sound pace place wasp heart beklet yazı yaza yazar yazı taklit baskı basket sone sonar sana mine tape types typed clock clicks clicked presses pressed waiting".split(" "));
  const known = Object.values(COMMANDS).join(" ").split(" ");
  const byPlain = new Map(known.filter((w) => plain(w) !== w).map((w) => [plain(w), w]));

  /** One letter wrong, missing, too many, or two swapped. */
  function near(a, b) {
    if (Math.abs(a.length - b.length) > 1) return false;
    let i = 0;
    while (i < a.length && a[i] === b[i]) i++;
    let x = a.slice(i), y = b.slice(i);
    while (x && y && x.at(-1) === y.at(-1)) { x = x.slice(0, -1); y = y.slice(0, -1); }
    return (x.length <= 1 && y.length <= 1) || (x.length === 2 && y.length === 2 && x[0] === y[1] && x[1] === y[0]);
  }

  let repaired = new Map(); // what the user wrote for a corrected word
  const original = (text) => text.replace(/\p{L}+/gu, (w) => repaired.get(w) ?? w);

  function repair(text) {
    repaired = new Map();
    const fix = (word, to) => { repaired.set(to, word); return to; };
    const isKnown = (w) => Object.keys(lists).some((name) => matches(w, name)) || known.includes(w) || KEY_OF[w] || NUMBERS[w] || Object.keys(SITES).some((s) => w.startsWith(s));
    return text.replace(/(["“”„«»「」][^"“”„«»「」]*["“”„«»「」])|[\p{L}]+/gu, (word, quote, at) => {
      const l = lower(word);
      if (quote || CJK.test(word) || /[\uE000-\uF8FF]/.test(word) || l.length < 2 || /[.\/@\d]/.test(text[at - 1] || "") || /^[.\/@]\p{L}/u.test(text.slice(at + word.length))) return word;
      if (isKnown(l)) return word;
      if (byPlain.has(plain(l))) return fix(word, byPlain.get(plain(l)));
      if (l.length < 4 || LEAVE.has(l) || (word[0] !== l[0] && at > 0)) return word; // capital letters are names
      const close = known.filter((w) => w.length > 3 && plain(w)[0] === plain(l)[0] && near(plain(w), plain(l)));
      return close.length && new Set(close.map((w) => w.slice(0, 4))).size === 1 ? fix(word, close[0]) : word;
    });
  }

  function matches(word, name) {
    return lists[name].some((w) => (CJK.test(w) ? word.includes(w) : w[0] === "=" ? word === w.slice(1) : word.startsWith(w)));
  }
  const has = (clause, name) => clause.words.some((w) => matches(w, name));

  /** Number words count only before a unit or "times", so that "bir" or "a" elsewhere stay words. */
  function digits(text) {
    const unit = `(?:${UNITS.map((u) => u[2]).join("|")}|${TIMES})`;
    return text.replace(new RegExp(`(^|[^\\p{L}])(${Object.keys(NUMBERS).join("|")})(\\s*)(?=(?:\\p{L}{2}|[秒分回次]))(?=${unit}(?:[^\\p{L}]|$))`, "giu"), (_, before, word, space) => `${before}${NUMBERS[word.toLowerCase()]}${space || " "}`)
      .replace(/(^|\s)(twice|zweimal|дважды)(?=[\s,.;]|$)/giu, "$12 x").replace(/(^|\s)(once|einmal)(?=[\s,.;]|$)/giu, "$11 x")
      .replace(/(\d+)\s*(saniye|dakika)\s+(buçuk)/giu, "$1.5 $2").replace(/(\d+)\s+buçuk\s*(?=saniye|dakika)/giu, "$1.5 ");
  }

  const OPENING = 3000;
  const VERBS = ["open", "wait", "hold", "press", "type", "click", "swipe", "search", "repeat"];
  function clause(raw, quotes, joined = raw) {
    const text = raw.trim(), words = lower(text).split(/\s+/).map((w) => w.replace(/^[("]+|[)"!?:]+$/g, "")).filter(Boolean).map(strip);
    return { text, words, quotes, joined }; // joined: "W and A" as "W + A"
  }
  const hasVerb = (c) => VERBS.some((v) => has(c, v)) || !!action(c.text);

  // People often leave out the commas. Turkish commands end with their verb, the others begin with it.
  const LAST = new Set("aç açın açıp git gidin gir girin girip başlat çalıştır bekle bekleyin bekleyip bas basın basıp tuşla tut tutun tutup yaz yazın yazıp tıkla tıklayın tıklayıp kaydır ara arat tekrarla kopyala yapıştır kaydet yenile seç kapat".split(" "));
  const FIRST = new Set(("open launch visit go press hit hold wait type write click tap swipe scroll search repeat copy paste " +
    "öffne drücke halte warte schreibe klicke scrolle suche ouvre appuie maintiens attends écris clique cherche abre pulsa presiona mantén espera escribe busca " +
    "apri premi tieni aspetta scrivi clicca cerca abra aperte pressione segure espere escreva открой нажми удерживай подожди напиши кликни найди").split(" "));
  const SIDE = /^(right|left|double|long|then|please)$/;

  function sentences([text, joined]) {
    if (text !== joined) return [[text, joined]]; // "W and A"
    const words = text.trim().split(/\s+/), plainWords = words.map((w) => strip(lower(w)));
    const cuts = [];
    if (plainWords.filter((w) => LAST.has(w)).length > 1) {
      plainWords.forEach((w, i) => { if (LAST.has(w)) cuts.push(i + 1); });
      // What follows the last verb belongs to it: "sol tıkla sürekli".
      if (cuts.at(-1) !== words.length) cuts.pop();
    } else {
      let verb = null;
      plainWords.forEach((w, i) => {
        if (!FIRST.has(w)) return;
        let from = i;
        while (from > 0 && SIDE.test(plainWords[from - 1])) from--;
        // "hold left click" is one command, and text to type or search may contain anything.
        const free = verb !== null && !/^(type|write|search|schreibe|suche|écris|cherche|escribe|busca|scrivi|cerca|escreva|напиши|найди)$/.test(plainWords[verb]);
        const next = free && (from > verb + 1 || !/^(press|hold|go)$/.test(plainWords[verb]));
        if (next) cuts.push(from);
        if (verb === null || next) verb = i;
      });
    }
    const out = [];
    let start = 0;
    for (const cut of [...cuts, words.length]) {
      if (cut > start) out.push(words.slice(start, cut).join(" "));
      start = cut;
    }
    return out.map((part) => [part, part]);
  }

  /** Splits at commas and "then", and at "and" when both sides are commands. */
  function split(text) {
    const quotes = [];
    let s = text.replace(/["“”„«»「」]([^"“”„«»「」]*)["“”„«»「」]/g, (_, q) => ` \uE000${String.fromCharCode(0xe100 + quotes.push(q) - 1)} `);
    s = digits(repair(s));
    const unit = UNITS.map((u) => u[2]).join("|");
    s = s.replace(new RegExp(`(\\d),(\\d+)(?=\\s*(?:${unit})(?:[^\\p{L}]|$))`, "giu"), "$1.$2"); // 1,5 s
    s = s.replace(/(\d{2,})\s*[,;x×]\s*(\d{2,})(?!\s*\p{L}*\s*(?:kere|kez|times))/giu, "$1:$2"); // 200, 300
    s = s.replace(/(^|\s)(press|click)\s+and\s+hold(?=\s)/giu, "$1hold");
    // "W basılı tut 5 saniye sonra": held for that long.
    s = s.replace(new RegExp(`(\\stut\\s+\\d+(?:\\.\\d+)?\\s*(?:${unit}))\\s+sonra(?=\\s|$)`, "giu"), "$1 , ");
    // "3 seconds later" is a pause of its own.
    s = s.replace(new RegExp(`(\\d+(?:\\.\\d+)?\\s*(?:${unit}))\\s*(?:sonra|later|später|plus\\s+tard|después|más\\s+tarde|dopo|depois|спустя|後に?|后|之后)(?=[^\\p{L}]|$|[\\u3040-\\u9fff])`, "giu"), ", $1 , ");
    // "e" and "y" join two parts only in these languages; elsewhere they are keys.
    const romance = /(premi|puls|presion|pression|cli[cq]|apri|abr[ea]|esper|aspett|tieni|mant[eé]n|segur|aperte|tecle|escri|escrev|scriv)/iu.test(s);
    const then = "(?:ve\\s+|and\\s+|und\\s+|et\\s+|y\\s+|e\\s+|и\\s+)?(?:daha\\s+sonra|ondan\\s+sonra|bundan\\s+sonra|sonrasında|sonra|ardından|and\\s+then|then|after\\s+that|afterwards|danach|dann|anschließend|puis|ensuite|luego|después|entonces|poi|dopo|depois|então|затем|потом)";
    const parts = s.split(new RegExp(`\\.(?=\\s|$)|[,;\\n、。，；]|(?<=^|\\s)${then}(?=\\s|$)|それから|その後|次に|そして|然后|接着|之后|再(?=\\p{L})`, "iu"));
    const out = [];
    for (const part of parts) {
      if (!part || !part.trim()) continue;
      const pieces = part.split(/\s+(ve|and|und|et|y|e|и)\s+/iu);
      let current = [pieces[0], pieces[0]];
      for (let i = 1; i < pieces.length; i += 2) {
        const word = pieces[i], piece = pieces[i + 1];
        const before = clause(current[0], quotes);
        const joins = !/^[ey]$/i.test(word) || (romance && !["press", "hold"].some((v) => before.words.length && matches(before.words.at(-1), v)));
        if (joins && hasVerb(before) && hasVerb(clause(piece, quotes))) {
          out.push(current);
          current = [piece, piece];
        } else current = [`${current[0]} ${word} ${piece}`, `${current[1]} ${joins ? "+" : word} ${piece}`];
      }
      out.push(current);
    }
    return out.flatMap(sentences).map(([text, joined]) => clause(text, quotes, joined)).filter((c) => c.words.length);
  }

  /** Takes times, counts and rates out of the clause; what is left are names. */
  function numbers(text) {
    let rest = ` ${lower(text)} `;
    const found = { duration: 0, times: 0, rate: 0, every: 0, point: null };
    const take = (pattern, use) => {
      rest = rest.replace(new RegExp(pattern, "iu"), (...m) => { use(...m); return " "; });
    };
    take("(\\d+):(\\d+)['’]?\\p{L}*", (_, x, y) => { found.point = [Number(x), Number(y)]; });
    const seconds = "(?:saniyede|saniyede\\s+bir)";
    take(`(?:^|\\s)${seconds}\\s+(\\d+(?:\\.\\d+)?)\\s*(?:${TIMES})?(?=\\s|$)`, (_, n) => { found.rate = Number(n); });
    take(`(\\d+(?:\\.\\d+)?)\\s*(?:${TIMES}|clicks?|taps?|klicks)?\\s*(?:\\/|per|a|pro|par|por|al|в)\\s*(?:s|sec|second|sekunde|seconde|segundo|secondo|секунду)(?=\\s|$)`, (_, n) => { found.rate = Number(n); });
    for (const [, factor, names] of UNITS) {
      take(`(\\d+(?:\\.\\d+)?)\\s*(?:${names})(?:['’]?d[ae])\\s+bir(?=\\s|$)`, (_, n) => { found.every = n * factor; });
      take(`(?:^|\\s)(?:every|her|alle|jede|chaque|toutes\\s+les|cada|ogni|кажды\\p{L}*)\\s+(\\d+(?:\\.\\d+)?)\\s*(?:${names})(?=[^\\p{L}]|$)`, (_, n) => { found.every = n * factor; });
      const suffix = "(?:['’]\\p{L}+)?";
      take(`(\\d+(?:\\.\\d+)?)\\s*(?:${names})${suffix}(?=[^\\p{L}]|$)`, (_, n) => { found.duration += n * factor; });
      if (/ミ|秒|分|時/.test(names)) take(`(\\d+(?:\\.\\d+)?)\\s*(?:${names.split("|").filter((n) => CJK.test(n)).join("|")})`, (_, n) => { found.duration += n * factor; });
    }
    take(`(\\d+)\\s*(?:${TIMES})(?=[^\\p{L}]|$)`, (_, n) => { found.times = Number(n); });
    take(`(\\d+)\\s*(?:回|次)`, (_, n) => { found.times = Number(n); });
    found.rest = rest.trim();
    if (found.every) found.rate = 1000 / found.every;
    return found;
  }

  const letter = (c) => {
    const l = c === "ı" ? "I" : c.toUpperCase();
    return /^[A-Z]$/.test(l) ? `Key${l}` : /^\d$/.test(c) ? `Digit${c}` : null;
  };

  /** The keys in a clause: a list of combinations. */
  function keysIn(rest, original) {
    const combos = [];
    const arrows = ARROW_WORD.test(rest);
    const add = (code, joined) => (joined && combos.length ? combos.at(-1).push(code) : combos.push([code]));
    let joined = false;
    // "ctrl+c", "ctrl + c"; "W and A" was joined with a spaced plus, too, but has no modifier.
    const cjk = Object.keys(KEY_OF).filter((k) => CJK.test(k)).join("|");
    const tokens = rest.replace(new RegExp(`(${cjk})`, "g"), " $1 ").replace(/([a-z0-9]+)(?=[\u3040-\u30ff\u4e00-\u9fff])/g, "$1 ").replace(/([\u3040-\u30ff\u4e00-\u9fff])(?=[a-z0-9])/g, "$1 ").replace(/\+/g, " + ").split(/\s+/).map((w) => strip(w.replace(/[()"!?:]/g, ""))).filter(Boolean);
    tokens.forEach((w, i) => {
      if (w === "+") { joined = combos.length > 0; return; }
      const last = combos.at(-1)?.at(-1);
      const chain = MODIFIERS.includes(last) && (joined || i > 0);
      let code = KEY_OF[w] || (/^f([1-9]|1[0-2])$/.test(w) && w.toUpperCase());
      if (!code && arrows) {
        for (const [name, dir] of [["up", "Up"], ["down", "Down"], ["left", "Left"], ["right", "Right"]]) if (matches(w, name)) code = `Arrow${dir}`;
      }
      if (!code && [...w].length === 1) {
        // "pressione a tecla W", "pressione o W": articles, not keys.
        const next = tokens[i + 1];
        const article = next && next !== "+" && ((/^[aeo]$/.test(w) && /^(tecla|tasto|key$|button$)/.test(next)) || (w === "o" && /pression|aperte|segure/.test(rest)));
        if (!article) code = letter(w);
      }
      if (code) {
        add(code, chain);
      } else if (/^(wasd|qwer|qwe|zqsd|wsad|asdf)$/.test(w) || (/^\p{Lu}{2,8}$/u.test(w.toUpperCase()) && new RegExp(`(^|[^\\p{L}])${w.toUpperCase()}([^\\p{L}]|$)`, "u").test(original) && original !== original.toUpperCase())) {
        const codes = [...w].map(letter);
        if (codes.every(Boolean)) codes.forEach((c) => add(c, false));
      }
      joined = false;
    });
    return combos;
  }

  const FILLER = /^(the|a|an|to|my|your|please|app|application|program|website|site|page|sitesi|adresi|adresine|adresini|sitesini|sitesine|uygulaması|uygulamasını|uygulamayı|programı|programını|lütfen|bana|web|zu|die|der|das|den|webseite|seite|le|la|les|l|el|los|sur|un|una|il|lo|su|o|os|para|no|na|em|en|в|на|сайт|приложение|bitte|por|favor|per|favore)$/;
  function names(c, ...verbs) {
    const keep = verbs.includes(true); // text to type keeps its small words
    verbs = verbs.filter((v) => v !== true);
    // Keeps the original spelling and removes command words and case endings.
    const original = c.text.replace(/^\s+/, "").split(/\s+/).map((w) => w.replace(/^[("]+|[)"!?:]+$/g, "")).filter((w) => w && w !== "+");
    return original.filter((w) => {
      const l = strip(lower(w));
      return l && (keep || !FILLER.test(l)) && !verbs.some((v) => !CJK.test(l) && matches(l, v));
    }).map(strip).join(" ").replace(CJK.test(c.text) ? /(を|に|へ|で|を開いて|開いて|開く|開け|起動して|起動|打开|启动|访问|検索して|検索|搜索)/g : /$^/, " ").replace(/\s+/g, " ").trim();
  }

  // "YouTube'u", "youtubeu", "youtube a": also without the apostrophe.
  const APPS = "Discord Spotify Roblox Minecraft Steam Chrome Safari Telegram Valorant Fortnite Notepad Word Excel Finder Zoom Teams Firefox Edge Skype Photoshop Terminal".split(" ");
  const ALIASES = { yutub: "youtube", yutup: "youtube", insta: "instagram", feys: "facebook", wikipedi: "wikipedia" };
  const site = (name) => {
    let n = lower(name).replace(/\s+/g, "");
    for (const [short, long] of Object.entries(ALIASES)) if (n.startsWith(short) && !n.startsWith(long)) n = long + n.slice(short.length);
    return Object.keys(SITES).find((s) => n === s || (n.startsWith(s) && /^(['’]?(yi|yı|yu|yü|i|ı|u|ü|a|e|ya|ye|da|de|dan|den|com|\.com))$/.test(n.slice(s.length))));
  };

  /** "youtube" and "example.com" as full addresses; anything else is the name of an app. */
  function address(target) {
    if (/^[\w-]+(\.[\w-]+)+(:\d+)?(\/\S*)?$/.test(target) && !/\.(exe|app|lnk)$/i.test(target)) return `https://${target}`;
    const known = site(target);
    return known ? `https://${SITES[known]}` : target;
  }

  const quoted = (c) => {
    const i = c.text.indexOf("\uE000");
    return i < 0 ? null : c.quotes[c.text.charCodeAt(i + 1) - 0xe100];
  };

  function parse(text) {
    const steps = [], unknown = [];
    let repeat = null, waiting = []; // keys that wait for their verb: "W, A ve D'ye bas"
    const clauses = split(text);
    for (let i = 0; i < clauses.length; i++) {
      const c = clauses[i];
      // "after 2 seconds press W"
      const delayed = c.text.match(new RegExp(`^(?:after|in|nach|après|tras|dopo|após|через)\\s+(\\d+(?:\\.\\d+)?)\\s*(${UNITS.map((u) => u[2]).join("|")})\\s+(\\S.*)$`, "iu"));
      if (delayed) {
        clauses.splice(i + 1, 0, clause(delayed[3], c.quotes));
        steps.push({ do: "wait", ms: Math.round(numbers(`${delayed[1]} ${delayed[2]}`).duration) });
        continue;
      }
      const shortcut = action(c.text.replace(/\s+\d+\s*x$/, ""));
      if (shortcut) {
        steps.push({ do: "key", keys: shortcut, hold: 0, times: 1, gap: 100 });
        continue;
      }
      const n = numbers(c.joined), quote = quoted(c), is = (name) => has(c, name);
      // "every 5 seconds" without an end: once, a pause, and again.
      const endless = n.rate && !n.duration && !n.times;
      const pause = () => {
        if (!endless) return;
        repeat ??= 0;
        if (n.every >= 1000) steps.push({ do: "wait", ms: Math.round(n.every) });
      };
      const times = () => {
        if (endless) return n.every >= 1000 ? { times: 1, gap: 100 } : { times: Math.max(1, Math.round(n.rate)), gap: Math.max(1, Math.round(1000 / n.rate)) };
        if (n.rate && n.duration) return { times: Math.max(1, Math.round((n.duration / 1000) * n.rate)), gap: Math.round(1000 / n.rate) };
        return { times: n.times || 1, gap: n.rate ? Math.round(1000 / n.rate) : 100 };
      };

      if (is("repeat")) {
        repeat = n.times || 0;
        if (!VERBS.some((v) => v !== "repeat" && is(v))) continue;
        n.times = 0; // "repeat 10 times: press W"
      } else if (is("forever") && hasVerb(c)) repeat = 0;
      if (is("search") && !is("press")) {
        const all = names(c, "search", "type", "open", "press"), words = all.split(" ");
        const at = words.findIndex((w) => site(w));
        let where = at >= 0 ? site(words[at]) : null;
        const previous = steps.at(-1);
        if (!where && previous?.do === "open" && SEARCH[site(previous.name || "")]) {
          where = site(previous.name);
          steps.pop();
        }
        const query = quote ?? words.filter((_, k) => k !== at).join(" ").replace(/^(for|nach|по)\s+|\s+(on|in|at|auf|bei|en|em|su|на|в|üzerinde)$/giu, "").trim();
        if (query) {
          steps.push({ do: "open", target: (SEARCH[where] || SEARCH.google) + encodeURIComponent(quote ?? original(query)) });
          continue;
        }
      }
      if (is("type") && (quote || !is("press") || matches(c.words[0], "type"))) {
        const words = (quote ?? names(c, "type", true)).replace(/\s+(diye|yazısını|yazısı)$/iu, "").trim();
        if (words) { steps.push({ do: "type", text: quote ?? original(words) }); continue; }
      }
      // "tap W" presses a key.
      const tapped = c.words.some((w) => w === "tap") && keysIn(n.rest, c.text).length > 0;
      if ((is("click") && !tapped) || (is("long") && !is("open"))) {
        const hold = is("long") ? n.duration || 600 : is("hold") && !n.rate ? n.duration : 0;
        steps.push({ do: "click", button: is("right") ? "right" : "left", hold: Math.round(hold), at: !!n.point, x: n.point?.[0] || 0, y: n.point?.[1] || 0,
          ...(is("double") && !n.times ? { times: 2, gap: 80 } : times()) });
        pause();
        continue;
      }
      if (is("swipe")) {
        const dir = ["up", "down", "left", "right"].find((d) => is(d)) || "up";
        steps.push({ do: "swipe", dir });
        continue;
      }
      const combos = [...waiting, ...keysIn(quote ? n.rest.replace(/\uE000./, ` ${lower(quote)} `) : n.rest, c.text)];
      const pressing = is("press") || is("hold") || tapped;
      if (pressing && combos.length) {
        waiting = [];
        const { times: count, gap } = times();
        const hold = n.duration && !n.rate ? n.duration : is("hold") ? 1000 : 0;
        const groups = is("together") && combos.length > 1 ? [[...new Set(combos.flat())]] : combos;
        // "WASD bas 3 kere" repeats the whole row, a single key only itself.
        if (groups.length === 1) steps.push({ do: "key", keys: groups[0], hold: Math.round(hold), times: count, gap });
        else for (let k = 0; k < Math.min(count, 20); k++) for (const keys of groups) steps.push({ do: "key", keys, hold: Math.round(hold), times: 1, gap });
        pause();
        continue;
      }
      if (is("wait") || (n.duration && !n.rest && !n.times)) {
        steps.push({ do: "wait", ms: Math.round(n.duration || 1000) });
        continue;
      }
      if (is("open")) {
        const target = quote ?? names(c, "open");
        // "Discordu aç": the case ending without an apostrophe.
        const app = APPS.find((a) => lower(target).startsWith(lower(a)) && /^(['’]?[yn]?[ıiuüae])$/.test(lower(target).slice(a.length)));
        const known = site(target), full = address(target);
        if (full !== target || /^https?:/i.test(target)) steps.push({ do: "open", target: full, name: known });
        else if (app) steps.push({ do: "open", target: app });
        else if (target && !["back", "home"].some((v) => matches(lower(target), v))) steps.push({ do: "open", target });
        else unknown.push(c.text);
        continue;
      }
      if (combos.length && !hasVerb(c)) {
        // Only keys: more of the step before ("press W, A") or of the next one ("W, A bas").
        const left = n.rest.replace(/\+/g, " ").split(/\s+/).filter(Boolean);
        if (left.length <= combos.length) {
          const previous = steps.at(-1);
          if (previous?.do === "key" && i > 0) for (const keys of combos.slice(waiting.length)) steps.push({ ...previous, keys });
          else waiting = combos;
          continue;
        }
      }
      unknown.push(c.text.replace(/\uE000./g, `"${quote}"`));
    }
    if (waiting.length) for (const keys of waiting) steps.push({ do: "key", keys, hold: 0, times: 1, gap: 100 });
    for (const step of steps) delete step.name;
    // A page or program needs a moment to appear; as a step of its own it can be changed.
    for (let i = steps.length - 2; i >= 0; i--) if (steps[i].do === "open" && steps[i + 1].do !== "wait") steps.splice(i + 1, 0, { do: "wait", ms: OPENING });
    return { steps, unknown, repeat };
  }
  return { parse, address };
})();
if (typeof module === "object") module.exports = Smart;
