// Run with: node --test tests
const test = require("node:test");
const assert = require("node:assert");
const { parse } = require("../src/smart.js");

/** Steps in short form, for readable tests. */
function short(text) {
  const { steps, unknown, repeat } = parse(text);
  const out = steps.map((s) => {
    const many = s.times > 1 ? ` x${s.times}/${s.gap}` : "";
    if (s.do === "open") return `open ${s.target}`;
    if (s.do === "key") return `key ${s.keys.join("+")}${s.hold ? ` ${s.hold}ms` : ""}${many}`;
    if (s.do === "type") return `type ${s.text}`;
    if (s.do === "click") return `click ${s.button}${s.at ? ` ${s.x},${s.y}` : ""}${s.hold ? ` ${s.hold}ms` : ""}${many}`;
    if (s.do === "swipe") return `swipe ${s.dir}`;
    return `wait ${s.ms}`;
  });
  return [...out, ...unknown.map((u) => `? ${u}`), ...(repeat === null ? [] : [`repeat ${repeat}`])];
}
const YT = "open https://youtube.com", WASD = ["key KeyW", "key KeyA", "key KeyS", "key KeyD"];

const CASES = {
  // Turkish
  "YouTube'u aç, WASD bas, sonra 3 saniye bekle": [YT, "wait 3000", ...WASD, "wait 3000"],
  "youtubeu aç sonra wasd bas ardından sol tıkla": [YT, "wait 3000", ...WASD, "click left"],
  "W'ye 2 saniye basılı tut ve sonra boşluğa bas": ["key KeyW 2000ms", "key Space"],
  "W, A ve D'ye bas": ["key KeyW", "key KeyA", "key KeyD"],
  "E tuşuna 5 kere bas": ["key KeyE x5/100"],
  "ctrl+c bas, 1,5 saniye bekle, ctrl + v bas": ["key ControlLeft+KeyC", "wait 1500", "key ControlLeft+KeyV"],
  "W ve boşluk tuşuna aynı anda bas": ["key KeyW+Space"],
  "200, 300'e tıkla ve sağ tıkla": ["click left 200,300", "click right"],
  "10 saniye boyunca saniyede 20 kere tıkla": ["click left x200/50"],
  "çift tıkla, 50 ms'de bir 10 kere tıkla": ["click left x2/80", "click left x10/50"],
  "Not Defteri'ni aç, merhaba nasılsın yaz ve enter'a bas": ["open Not Defteri", "wait 3000", "type merhaba nasılsın", "key Enter"],
  '"Selam, ben AnyKey" yaz': ["type Selam, ben AnyKey"],
  "youtube'u aç ve kedi videoları ara": ["open https://www.youtube.com/results?search_query=kedi%20videolar%C4%B1"],
  "yukarı oka bas, iki saniye sonra F5'e bas": ["key ArrowUp", "wait 2000", "key F5"],
  "Spotify'ı aç. Bunu 10 kere tekrarla": ["open Spotify", "repeat 10"],
  "e bas ve sürekli tekrarla": ["key KeyE", "repeat 0"],
  "yukarı kaydır": ["swipe up"],
  // English
  "Open YouTube, press WASD, then wait 3 seconds": [YT, "wait 3000", ...WASD, "wait 3000"],
  "hold W for 2 seconds and then press space twice": ["key KeyW 2000ms", "key Space x2/100"],
  "press W, A and D": ["key KeyW", "key KeyA", "key KeyD"],
  "press W and space together": ["key KeyW+Space"],
  "go to example.com/play and click 200, 300 five times": ["open https://example.com/play", "wait 3000", "click left 200,300 x5/100"],
  "click 10 times per second for 5 seconds": ["click left x50/100"],
  "type hello world and press enter": ["type hello world", "key Enter"],
  "double click, right click, press Ctrl+Shift+T": ["click left x2/80", "click right", "key ControlLeft+ShiftLeft+KeyT"],
  "after 2 seconds press the up arrow": ["wait 2000", "key ArrowUp"],
  "search for cat videos on youtube": ["open https://www.youtube.com/results?search_query=cat%20videos"],
  "open Notepad and repeat forever": ["open Notepad", "repeat 0"],
  "make me a sandwich": ["? make me a sandwich"],
  "press w a s d": WASD,
  "hold e for 3 seconds": ["key KeyE 3000ms"],
  "write cats and dogs and press y": ["type cats and dogs", "key KeyY"],
  "repeat 10 times: press W": ["key KeyW", "repeat 10"],
  "keep clicking forever": ["click left", "repeat 0"],
  'press "E", wait a second, press 1, 2 and 3': ["key KeyE", "wait 1000", "key Digit1", "key Digit2", "key Digit3"],
  "hold left click for 3 seconds, long press at 40, 50": ["click left 3000ms", "click left 40,50 600ms"],
  "tap twice, tap at 30, 40, tap W": ["click left x2/100", "click left 30,40", "key KeyW"],
  "Appuie sur la touche W, touchez 40, 50": ["key KeyW", "click left 40,50"],
  "go back": ["? go back"],
  "YouTube'u aç 5 saniye sonra W bas 3 saniye sonra A bas": [YT, "wait 5000", "key KeyW", "wait 3000", "key KeyA"],
  "sürekli sol tıkla": ["click left", "repeat 0"],
  "W ve A tuşlarına 5 saniye boyunca aynı anda bas": ["key KeyW+KeyA 5000ms"],
  "Minecraft'ı aç, 10 saniye bekle, w basılı tut": ["open Minecraft", "wait 10000", "key KeyW 1000ms"],
  "github.com/puzapup adresine git": ["open https://github.com/puzapup"],
  // Without commas
  "youtube ac wasd bas 5 saniye bekle sol tıkla": [YT, "wait 3000", ...WASD, "wait 5000", "click left"],
  "roblox aç 10 saniye bekle w basılı tut 5 saniye sonra e bas": ["open roblox", "wait 10000", "key KeyW 5000ms", "key KeyE"],
  "Discordu aç ve selam yaz enter bas": ["open Discord", "wait 3000", "type selam", "key Enter"],
  "yutub aç boşluğa bas sol tıkla 3 kere": [YT, "wait 3000", "key Space", "click left x3/100"],
  "Open Chrome go to youtube.com wait 2 seconds right click press and hold W": ["open Chrome", "wait 3000", "open https://youtube.com", "wait 2000", "click right", "key KeyW 1000ms"],
  "Öffne YouTube warte 3 Sekunden drücke W": [YT, "wait 3000", "key KeyW"],
  "type please press enter": ["type please press enter"],
  // Rates
  "her 5 saniyede bir e bas": ["key KeyE", "wait 5000", "repeat 0"],
  "press E every 5 seconds forever": ["key KeyE", "wait 5000", "repeat 0"],
  "saniyede 10 kere sol tıkla": ["click left x10/100", "repeat 0"],
  // Missing accents, typing mistakes, common shortcuts
  "youtubeu ac, 3 saniye bekle, sag tikla, asagi kaydir": [YT, "wait 3000", "click right", "swipe down"],
  "wasd bas sonra 2 sanye bekke ve sol tkla": [...WASD, "wait 2000", "click left"],
  "bosluga bas, yukari oka 2 saniye basili tut": ["key Space", "key ArrowUp 2000ms"],
  "Opne YouTube, wiat 2 secnods, clcik twice, scrol down": [YT, "wait 2000", "click left x2/100", "swipe down"],
  "type I like wasps and soft light": ["type I like wasps and soft light"],
  "yukari cik yaz ve entera bas": ["type yukari cik", "key Enter"],
  "tümünü seç, kopyala, yeni sekme aç, yapıştır ve enter'a bas": ["key ControlLeft+KeyA", "key ControlLeft+KeyC", "key ControlLeft+KeyT", "key ControlLeft+KeyV", "key Enter"],
  "select all, copy, open a new tab and paste, then refresh the page": ["key ControlLeft+KeyA", "key ControlLeft+KeyC", "key ControlLeft+KeyT", "key ControlLeft+KeyV", "key ControlLeft+KeyR"],
  "sayfayı yenile ve kaydet": ["key ControlLeft+KeyR", "key ControlLeft+KeyS"],
  "全选，复制，粘贴": ["key ControlLeft+KeyA", "key ControlLeft+KeyC", "key ControlLeft+KeyV"],
  "Alles auswählen, kopieren und einfügen": ["key ControlLeft+KeyA", "key ControlLeft+KeyC", "key ControlLeft+KeyV"],
  // The other languages: the basics
  "Halte W 2 Sekunden gedrückt und dann drücke die Leertaste": ["key KeyW 2000ms", "key Space"],
  "Maintiens W pendant 2 secondes, puis écris bonjour": ["key KeyW 2000ms", "type bonjour"],
  "Premi W e A e poi scrivi ciao a tutti": ["key KeyW", "key KeyA", "type ciao a tutti"],
  "Mantén W 2 segundos y haz clic": ["key KeyW 2000ms", "click left"],
  "Pressione a tecla W, segure o espaço por 2 segundos": ["key KeyW", "key Space 2000ms"],
  "Удерживай W 2 секунды, затем напиши привет": ["key KeyW 2000ms", "type привет"],
  "スペースキーを押して、2秒後にEnterを押す": ["key Space", "wait 2000", "key Enter"],
  "按住W2秒，然后按空格": ["key KeyW 2000ms", "key Space"],
  "Öffne YouTube, drücke W, warte 3 Sekunden, klicke 5 mal": [YT, "wait 3000", "key KeyW", "wait 3000", "click left x5/100"],
  "Ouvre YouTube, appuie sur W, attends 3 secondes, clic droit": [YT, "wait 3000", "key KeyW", "wait 3000", "click right"],
  "Abre YouTube, pulsa W, espera 3 segundos, clic derecho": [YT, "wait 3000", "key KeyW", "wait 3000", "click right"],
  "Apri YouTube, premi W, aspetta 3 secondi, clicca 5 volte": [YT, "wait 3000", "key KeyW", "wait 3000", "click left x5/100"],
  "Abra o YouTube, pressione W, espere 3 segundos, clique 5 vezes": [YT, "wait 3000", "key KeyW", "wait 3000", "click left x5/100"],
  "Открой YouTube, нажми W, подожди 3 секунды, кликни 5 раз": [YT, "wait 3000", "key KeyW", "wait 3000", "click left x5/100"],
  "YouTubeを開いて、Wを押して、3秒待って、5回クリック": [YT, "wait 3000", "key KeyW", "wait 3000", "click left x5/100"],
  "打开YouTube，按W，等待3秒，点击5次": [YT, "wait 3000", "key KeyW", "wait 3000", "click left x5/100"],
};
for (const [text, expected] of Object.entries(CASES)) {
  test(text, () => assert.deepStrictEqual(short(text), expected));
}
