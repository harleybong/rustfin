#!/usr/bin/env node
/* Confere a UI webOS: chaves dos tres idiomas, chaves usadas no codigo,
   regras ES5 conservadoras (sem fetch, arrow, template literal, let, const)
   e comportamento da pilha do voltar e da troca de legenda no player.
   Uso: node tools/check-ui.js [caminho/app.js] */
"use strict";
var fs = require("fs");
var path = require("path");
var file = process.argv[2] ||
  path.join(__dirname, "..", "ui", "app.js");
var source = fs.readFileSync(file, "utf8");
var failures = [];

/* Extrai o objeto STRINGS e avalia somente ele. */
var start = source.indexOf("var STRINGS = {");
var end = source.indexOf("\n};", start);
if (start < 0 || end < 0) {
  console.error("STRINGS nao encontrado em " + file);
  process.exit(1);
}
var stringsSource = source.substring(start, end + 3);
var STRINGS = new Function(stringsSource + "\nreturn STRINGS;")();
var langs = ["pt", "en", "es"];
var allKeys = {};
langs.forEach(function (lang) {
  Object.keys(STRINGS[lang]).forEach(function (key) { allKeys[key] = true; });
});
langs.forEach(function (lang) {
  Object.keys(allKeys).forEach(function (key) {
    if (!(key in STRINGS[lang])) {
      failures.push("chave " + key + " falta em " + lang);
    } else if (!String(STRINGS[lang][key]).trim()) {
      failures.push("chave " + key + " vazia em " + lang);
    }
  });
});

/* Toda chave chamada com t("...") precisa existir nos tres idiomas. */
var used = {};
var match;
var re = /\bt\(\s*"([a-z0-9_]+)"/g;
while ((match = re.exec(source)) !== null) { used[match[1]] = true; }
var dynamicPrefixes = ["language_", "theme_", "subtitle_color_"];
Object.keys(used).forEach(function (key) {
  var dynamic = dynamicPrefixes.some(function (p) { return key.indexOf(p) === 0; });
  if (!dynamic && !(key in allKeys)) {
    failures.push("chave usada e nao definida: " + key);
  }
});
["language_pt", "language_en", "language_es",
 "theme_dark", "theme_light", "theme_oled",
 "subtitle_color_white", "subtitle_color_yellow",
 "subtitle_color_cyan", "subtitle_color_green"].forEach(function (key) {
  if (!(key in allKeys)) { failures.push("chave dinamica ausente: " + key); }
});

/* ES5 conservador, fora de comentarios e textos. */
var codeOnly = source
  .replace(/\/\*[\s\S]*?\*\//g, " ")
  .replace(/\/\/[^\n]*/g, " ")
  .replace(/"(?:[^"\\]|\\.)*"/g, '""')
  .replace(/'(?:[^'\\]|\\.)*'/g, "''");
var banned = [
  { re: /=>/, label: "arrow function" },
  { re: /`/, label: "template literal" },
  { re: /\bfetch\s*\(/, label: "fetch" },
  { re: /\blet\s+/, label: "let" },
  { re: /\bconst\s+/, label: "const" },
  { re: /\bclass\s+/, label: "class" },
  { re: /\.\.\./, label: "spread" },
  { re: /—/, label: "travessao" }
];
banned.forEach(function (rule) {
  var target = rule.label === "travessao" ? source : codeOnly;
  if (rule.re.test(target)) { failures.push("proibido na UI: " + rule.label); }
});


/* Testes de comportamento extraidos do app.js: pilha da tecla voltar
   no player e troca de legenda sem reiniciar quando o pipeline
   aceita. As funcoes reais rodam com dublês de tela, video e rede. */
function extractFunction(name) {
  var marker = "function " + name + "(";
  var start = source.indexOf(marker);
  if (start < 0) {
    failures.push("funcao nao encontrada para teste: " + name);
    return "";
  }
  var brace = source.indexOf("{", start);
  var depth = 0, i, ch, inString = null, escaped = false;
  for (i = brace; i < source.length; i++) {
    ch = source.charAt(i);
    if (inString) {
      if (escaped) { escaped = false; }
      else if (ch === "\\") { escaped = true; }
      else if (ch === inString) { inString = null; }
      continue;
    }
    if (ch === "\"" || ch === "'") { inString = ch; continue; }
    if (ch === "{") { depth++; }
    if (ch === "}") {
      depth--;
      if (depth === 0) { return source.substring(start, i + 1); }
    }
  }
  failures.push("funcao sem fechamento para teste: " + name);
  return "";
}
function loadUiFunctions(names, stubs) {
  var code = names.map(extractFunction).join("\n");
  var keys = Object.keys(stubs);
  var returned = names.map(function (name) {
    return name + ": " + name;
  }).join(", ");
  var factory = new Function(keys.join(", "),
    code + "\nreturn { " + returned + " };");
  return factory.apply(null, keys.map(function (key) {
    return stubs[key];
  }));
}
function checkUi(condition, label) {
  if (!condition) { failures.push(label); }
}
var fakeSetTimeout = function () { return 1; };
var fakeClearTimeout = function () { };
var fakeSetInterval = function () { return 2; };
var fakeClearInterval = function () { };

/* Pilha do voltar: painel, overlay, sair. */
var backState = { stack: [], panel: null, focusId: null };
var backCounts = {};
var backUi = loadUiFunctions(["goBack", "backKey", "hideOverlay"], {
  state: backState,
  currentScreen: function () {
    return backState.stack[backState.stack.length - 1] || null;
  },
  closePanel: function () {
    backCounts.panel++;
    backState.panel = null;
  },
  rerenderKeepingFocus: function () { backCounts.render++; },
  teardownScreen: function (screen) {
    backCounts.teardown++;
    backCounts.tornDown = screen;
  },
  render: function () { backCounts.render++; },
  showOverlay: function (screen) { screen.overlayVisible = true; },
  scheduleOverlayHide: function () { },
  restoreFocus: function (id) { backState.focusId = id; },
  exitApp: function () { backCounts.exit++; },
  clearTimeout: fakeClearTimeout
});
function resetBack(panelOpen, overlayVisible, paused) {
  backCounts = { panel: 0, render: 0, teardown: 0, exit: 0, tornDown: null };
  var player = { name: "player", overlayVisible: overlayVisible,
    paused: paused, seekPreview: null, hideTimer: 99 };
  backState.stack = [{ name: "details", savedFocusId: "play" }, player];
  backState.panel = panelOpen ? { title: "Legenda" } : null;
  backState.focusId = "player-toggle";
  return player;
}
var backPlayer = resetBack(true, true, true);
backUi.backKey();
checkUi(backState.panel === null && backPlayer.overlayVisible &&
  backState.stack.length === 2 && backPlayer.paused &&
  backCounts.teardown === 0,
  "voltar com painel aberto fecha so o painel");
backPlayer = resetBack(false, true, true);
backUi.backKey();
checkUi(!backPlayer.overlayVisible && backPlayer.seekPreview === null &&
  backPlayer.hideTimer === null && backState.stack.length === 2 &&
  backPlayer.paused && backCounts.teardown === 0,
  "voltar com overlay visivel esconde so o overlay e segue pausado");
backUi.backKey();
checkUi(backState.stack.length === 1 && backCounts.teardown === 1 &&
  backCounts.tornDown === backPlayer,
  "voltar com overlay escondido sai do player");
backPlayer = resetBack(false, true, false);
backUi.backKey();
checkUi(!backPlayer.overlayVisible && !backPlayer.paused &&
  backState.stack.length === 2,
  "voltar tocando com overlay visivel esconde so o overlay");
backPlayer = resetBack(false, true, true);
backPlayer.seekPreview = 123;
backUi.backKey();
checkUi(backPlayer.overlayVisible && backPlayer.seekPreview === null &&
  backState.stack.length === 2 && backState.focusId === "player-seek",
  "voltar com previa de busca cancela so a previa");
backPlayer = resetBack(false, true, true);
backUi.goBack();
checkUi(backState.stack.length === 1 && backCounts.teardown === 1,
  "goBack direto sai do player para botao na tela e fim do filme");
checkUi(source.indexOf("backKey();") >= 0,
  "tecla voltar chama backKey");
checkUi(source.indexOf(
  "if (action === \"player-back\") { goBack(); return; }") >= 0,
  "botao voltar na tela chama goBack direto");

/* Troca de legenda: Embed e External no lugar, Encode reinicia. */
var subCaptures = {};
var currentPlayerScreen = null;
var currentVideo = null;
function fakeTextTrack(label, language, mode) {
  return { kind: "subtitles", label: label, language: language,
    mode: mode || "disabled", cues: [] };
}
function fakeTrackElement(src, textTrack) {
  var el = { src: src || "",
    track: textTrack || fakeTextTrack("", ""),
    listeners: {},
    addEventListener: function (name, fn) {
      if (!this.listeners[name]) { this.listeners[name] = []; }
      this.listeners[name].push(fn);
    },
    fire: function (name) {
      var list = this.listeners[name] || [], i;
      for (i = 0; i < list.length; i++) { list[i](); }
    } };
  return el;
}
function fakeVideo(textTracks, trackElements) {
  return {
    textTracks: textTracks,
    _els: trackElements || [],
    src: "http://servidor/filme.mkv",
    playCount: 0, pauseCount: 0, loadCount: 0, paused: true,
    readyState: 0, currentTime: 0,
    getElementsByTagName: function () { return this._els; },
    appendChild: function (el) {
      this._els.push(el);
      if (el.track) { this.textTracks.push(el.track); }
    },
    removeChild: function (el) {
      var index = this._els.indexOf(el);
      if (index >= 0) { this._els.splice(index, 1); }
      var trackIndex = this.textTracks.indexOf(el.track);
      if (trackIndex >= 0) { this.textTracks.splice(trackIndex, 1); }
    },
    play: function () {
      this.playCount++; this.paused = false; return null;
    },
    pause: function () { this.pauseCount++; this.paused = true; },
    load: function () { this.loadCount++; }
  };
}
var subStubs = {
  playerVideo: function () { return currentVideo; },
  toast: function (message) { subCaptures.toasts.push(message); },
  t: function (key, vars) {
    return key + ":" + (vars && vars.label ? vars.label : "");
  },
  trackLabel: function (tracks, index) {
    var i;
    for (i = 0; i < tracks.length; i++) {
      if (tracks[i].index === index) { return tracks[i].label; }
    }
    return "-";
  },
  showOverlay: function (screen) { screen.overlayVisible = true; },
  scheduleOverlayHide: function () { },
  rerenderKeepingFocus: function () { subCaptures.renders++; },
  startPlayback: function (screen, position) {
    subCaptures.restarts.push({ index: screen.subtitleIndex,
      position: position });
  },
  applySubtitleDelay: function () { },
  currentScreen: function () { return currentPlayerScreen; },
  document: {
    createElement: function () { return fakeTrackElement("", null); }
  },
  setTimeout: fakeSetTimeout,
  clearTimeout: fakeClearTimeout,
  setInterval: fakeSetInterval,
  clearInterval: fakeClearInterval,
  api: function () { }
};
var subUi = loadUiFunctions([
  "isImageSubtitle", "subtitleTrackByIndex", "streamSubtitleInfo",
  "subtitleDeliveryOf", "normalizeSubtitleLang", "externalTrackElement",
  "disableAllTextTracks", "embeddedSubtitleTrack",
  "selectEmbeddedSubtitle", "externalSubtitleReady",
  "attachExternalSubtitle", "applyExternalSubtitle", "switchSubtitle",
  "seekBarFractions", "burnInReady", "isBurnInSelection",
  "isHlsUrl", "destroyHls", "attachHls",
  "bufferedAheadSeconds", "burnInAdvancedSeconds",
  "burnInAdvancing", "clearBurnInWait", "beginBurnInWait",
  "finishBurnInWait", "pollBurnInReady",
  "subtitleOptionLabel", "applySelectedSubtitle"
], subStubs);
function resetSubtitles(currentIndex) {
  subCaptures = { toasts: [], restarts: [], renders: 0 };
  var screen = {
    name: "player",
    item: { id: "filme1", type: "Movie", subtitleTracks: [
      { index: 3, label: "Portugues texto", language: "por", codec: "srt" },
      { index: 4, label: "English text", language: "eng", codec: "srt" },
      { index: 5, label: "Portugues PGSSUB", language: "por", codec: "pgssub" },
      { index: 6, label: "English PGSSUB", language: "eng", codec: "pgssub" },
      { index: 7, label: "Espanol PGSSUB", language: "spa", codec: "pgssub" }
    ] },
    subtitleIndex: currentIndex,
    stream: { playMethod: "DirectPlay", subtitles: [
      { index: 3, delivery_method: "External", is_external: true,
        url: "http://servidor/3.vtt" },
      { index: 4, delivery_method: "External", is_external: true,
        url: "http://servidor/4.vtt" },
      { index: 5, delivery_method: "Embed", is_external: false,
        url: "http://servidor/5.vtt" },
      { index: 6, delivery_method: "Embed", is_external: false,
        url: "http://servidor/6.vtt" },
      { index: 7, delivery_method: "Encode", is_external: false,
        url: "http://servidor/7.vtt" }
    ] },
    paused: true, position: 4462, overlayVisible: true,
    subtitleDelayApplied: 0
  };
  screen.stream.mediaSourceId = "src1";
  currentPlayerScreen = screen;
  return screen;
}
var subScreen = resetSubtitles(3);
var externalTt = fakeTextTrack("Portugues texto", "pt", "showing");
var embeddedPt = fakeTextTrack("", "pt");
var embeddedEn = fakeTextTrack("", "en");
currentVideo = fakeVideo([externalTt, embeddedPt, embeddedEn],
  [fakeTrackElement("http://servidor/3.vtt", externalTt)]);
subUi.switchSubtitle(subScreen, 5);
checkUi(subCaptures.restarts.length === 1 &&
  subCaptures.restarts[0].index === 5 &&
  subCaptures.restarts[0].position === 4462 &&
  embeddedPt.mode !== "showing" && subScreen.paused &&
  subCaptures.toasts[0].indexOf("subtitle_burnin_loading") === 0,
  "imagem Embed nao tenta pipeline: renegocia Encode com aviso");

subScreen = resetSubtitles(3);
externalTt = fakeTextTrack("Portugues texto", "pt", "showing");
embeddedPt = fakeTextTrack("", "pt");
currentVideo = fakeVideo([externalTt, embeddedPt],
  [fakeTrackElement("http://servidor/3.vtt", externalTt)]);
subUi.switchSubtitle(subScreen, 6);
checkUi(subCaptures.restarts.length === 1 &&
  subCaptures.restarts[0].index === 6 &&
  subCaptures.toasts[0].indexOf("subtitle_burnin_loading") === 0,
  "imagem sem faixa no pipeline tambem renegocia com aviso de queima");

subScreen = resetSubtitles(3);
var embeddedEs = fakeTextTrack("", "es");
externalTt = fakeTextTrack("Portugues texto", "pt", "showing");
currentVideo = fakeVideo([externalTt, embeddedEs],
  [fakeTrackElement("http://servidor/3.vtt", externalTt)]);
subUi.switchSubtitle(subScreen, 7);
checkUi(subCaptures.restarts.length === 1 &&
  embeddedEs.mode !== "showing" &&
  subCaptures.toasts[0].indexOf("subtitle_burnin_loading") === 0,
  "Encode declara queima no servidor e reinicia");
checkUi(subUi.subtitleOptionLabel(subScreen,
  subScreen.item.subtitleTracks[4]).indexOf("subtitle_encode_hint") > 0,
  "rotulo da opcao Encode declara a demora");
checkUi(subUi.subtitleOptionLabel(subScreen,
  subScreen.item.subtitleTracks[2]).indexOf("subtitle_encode_hint") > 0,
  "rotulo da opcao de imagem declara queima mesmo vindo Embed");

/* External recria o elemento, ouve load, confere cues e so entao
   anuncia aplicada. */
subScreen = resetSubtitles(5);
embeddedPt = fakeTextTrack("", "pt", "showing");
externalTt = fakeTextTrack("", "", "disabled");
var externalEl = fakeTrackElement("http://servidor/3.vtt", externalTt);
currentVideo = fakeVideo([embeddedPt, externalTt], [externalEl]);
subUi.switchSubtitle(subScreen, 4);
checkUi(subCaptures.restarts.length === 0 &&
  currentVideo._els.length === 1 &&
  currentVideo._els[0] !== externalEl &&
  currentVideo._els[0].src === "http://servidor/4.vtt" &&
  subCaptures.toasts[0].indexOf("subtitle_applying:") === 0 &&
  subCaptures.toasts.length === 1,
  "External recria track e nao anuncia sucesso antes do load");
currentVideo._els[0].track.cues = [{ startTime: 1, endTime: 2 }];
currentVideo._els[0].fire("load");
checkUi(currentVideo._els[0].track.mode === "showing" &&
  embeddedPt.mode === "disabled" &&
  subCaptures.toasts[1].indexOf("subtitle_applied:") === 0,
  "load com cues anuncia aplicada e mostra a faixa");

/* Erro no track retoma uma vez com elemento novo; erro de novo
   declara falha e renegocia. */
subScreen = resetSubtitles(3);
currentVideo = fakeVideo([], []);
subUi.switchSubtitle(subScreen, 4);
var firstEl = currentVideo._els[0];
firstEl.fire("error");
checkUi(currentVideo._els.length === 1 &&
  currentVideo._els[0] !== firstEl &&
  subCaptures.restarts.length === 0,
  "erro de legenda retoma uma vez com track novo");
currentVideo._els[0].fire("error");
checkUi(subCaptures.toasts.some(function (toast) {
    return toast.indexOf("subtitle_failed:") === 0;
  }) && subCaptures.restarts.length === 1 &&
  subCaptures.restarts[0].index === 4,
  "segundo erro declara falha e renegocia na posicao");

/* Load sem cues nao e sucesso. */
subScreen = resetSubtitles(3);
currentVideo = fakeVideo([], []);
subUi.switchSubtitle(subScreen, 4);
currentVideo._els[0].fire("load");
checkUi(currentVideo._els.length === 1 &&
  !subCaptures.toasts.some(function (toast) {
    return toast.indexOf("subtitle_applied:") === 0;
  }),
  "load sem cues nao anuncia aplicada e retoma");

subScreen = resetSubtitles(5);
embeddedPt = fakeTextTrack("", "pt", "showing");
currentVideo = fakeVideo([embeddedPt], []);
subUi.switchSubtitle(subScreen, -1);
checkUi(subCaptures.restarts.length === 0 &&
  embeddedPt.mode === "disabled" && subScreen.subtitleIndex === -1,
  "desligar nao reinicia quando nao ha queima");

subScreen = resetSubtitles(7);
currentVideo = fakeVideo([], []);
subUi.switchSubtitle(subScreen, -1);
checkUi(subCaptures.restarts.length === 1 &&
  subCaptures.toasts[0].indexOf("subtitle_applying:") === 0,
  "desligar Encode reinicia para tirar a queima");

subScreen = resetSubtitles(3);
externalTt = fakeTextTrack("Portugues texto", "pt", "showing");
externalTt.cues = [{ startTime: 1, endTime: 2 }];
currentVideo = fakeVideo([externalTt],
  [fakeTrackElement("http://servidor/3.vtt", externalTt)]);
subUi.switchSubtitle(subScreen, 3);
checkUi(subCaptures.restarts.length === 0 &&
  subCaptures.toasts[0].indexOf("subtitle_applied:") === 0,
  "escolher a mesma legenda pronta nao reinicia");

subScreen = resetSubtitles(5);
embeddedPt = fakeTextTrack("", "pt");
externalTt = fakeTextTrack("Portugues texto", "pt", "showing");
currentVideo = fakeVideo([externalTt, embeddedPt],
  [fakeTrackElement("http://servidor/3.vtt", externalTt)]);
subUi.applySelectedSubtitle(subScreen, currentVideo);
checkUi(embeddedPt.mode !== "showing",
  "imagem Embed nao e selecionada no pipeline apos reiniciar");


/* Atualizar arquivos de legenda rebusca sem reiniciar o filme. */
var refreshCaptures = {};
var refreshState = { panel: null };
var refreshUi = loadUiFunctions([
  "refreshSubtitleTracks", "reopenSubtitlePanel", "subtitleTrackByIndex"
], {
  api: function (method, path, body, cb) {
    refreshCaptures.method = method;
    refreshCaptures.path = path;
    refreshCaptures.body = body;
    refreshCaptures.cb = cb;
  },
  toast: function (message) { refreshCaptures.toasts.push(message); },
  t: subStubs.t,
  showOverlay: function (screen) { screen.overlayVisible = true; },
  scheduleOverlayHide: function () { },
  rerenderKeepingFocus: function () { refreshCaptures.renders++; },
  currentScreen: function () { return currentPlayerScreen; },
  state: refreshState,
  playerPick: function (screen, kind) {
    refreshCaptures.reopened.push(kind);
  }
});
function resetRefresh(currentIndex) {
  refreshCaptures = { toasts: [], renders: 0, reopened: [],
    method: null, path: null, body: null, cb: null };
  refreshState.panel = null;
  var screen = resetSubtitles(currentIndex);
  screen.refreshingSubtitles = false;
  currentPlayerScreen = screen;
  return screen;
}
subScreen = resetRefresh(5);
refreshUi.refreshSubtitleTracks(subScreen);
checkUi(refreshCaptures.method === "POST" &&
  refreshCaptures.path === "/api/items/filme1/subtitles/refresh" &&
  refreshCaptures.body.known_indices.join(",") === "3,4,5,6,7" &&
  refreshCaptures.toasts[0].indexOf("subtitle_refreshing") === 0 &&
  subScreen.position === 4462 && subScreen.paused,
  "atualizar legenda avisa na hora e nao mexe em posicao nem pausa");
refreshCaptures.cb(null, { ok: true, refresh: "queued", subtitles: [
  { index: 3, codec: "srt", language: "por", title: "Portugues texto",
    is_external: true, delivery_method: "External",
    url: "http://servidor/3.vtt" },
  { index: 5, codec: "pgssub", language: "por", title: "Portugues PGSSUB",
    is_external: false, delivery_method: null,
    url: "http://servidor/5.vtt" },
  { index: 8, codec: "srt", language: "spa", title: "Espanol",
    is_external: true, delivery_method: "External",
    url: "http://servidor/8.vtt" }
] });
checkUi(subScreen.item.subtitleTracks.length === 3 &&
  subScreen.item.subtitleTracks[2].index === 8 &&
  subScreen.stream.subtitles[1].delivery_method === "Embed" &&
  subScreen.position === 4462 && subScreen.paused &&
  subScreen.subtitleIndex === 5 && !subScreen.refreshingSubtitles &&
  refreshCaptures.toasts[1].indexOf("subtitle_refresh_found_one") === 0 &&
  refreshCaptures.reopened.join(",") === "subtitles",
  "faixa nova entra na lista, Embed atual preservado e painel reabre");

subScreen = resetRefresh(5);
refreshUi.refreshSubtitleTracks(subScreen);
refreshCaptures.cb(null, { ok: true, refresh: "forbidden", subtitles: [
  { index: 3, codec: "srt", language: "por", title: "Portugues texto",
    is_external: true, url: "http://servidor/3.vtt" },
  { index: 4, codec: "srt", language: "eng", title: "English text",
    is_external: true, url: "http://servidor/4.vtt" },
  { index: 5, codec: "pgssub", language: "por", title: "Portugues PGSSUB",
    is_external: false, url: "http://servidor/5.vtt" },
  { index: 6, codec: "pgssub", language: "eng", title: "English PGSSUB",
    is_external: false, url: "http://servidor/6.vtt" },
  { index: 7, codec: "pgssub", language: "spa", title: "Espanol PGSSUB",
    is_external: false, url: "http://servidor/7.vtt" }
] });
checkUi(refreshCaptures.toasts[1]
    .indexOf("subtitle_refresh_forbidden") === 0 &&
  subScreen.position === 4462 && subScreen.paused,
  "servidor negando refresh declara conta administradora");

subScreen = resetRefresh(5);
refreshUi.refreshSubtitleTracks(subScreen);
subScreen.overlayVisible = false;
refreshCaptures.cb({ status: 502 }, null);
checkUi(refreshCaptures.toasts[1]
    .indexOf("subtitle_refresh_failed") === 0 &&
  refreshCaptures.reopened.length === 0 &&
  subScreen.position === 4462 && subScreen.paused,
  "erro ao atualizar avisa sem reabrir painel escondido pelo voltar");

subScreen = resetRefresh(5);
refreshUi.refreshSubtitleTracks(subScreen);
refreshCaptures.cb(null, { ok: true, refresh: "queued", subtitles: [
  { index: 3, codec: "srt", language: "por", title: "Portugues texto",
    is_external: true, url: "http://servidor/3.vtt" },
  { index: 8, codec: "srt", language: "spa", title: "Espanol",
    is_external: true, url: "http://servidor/8.vtt" }
] });
checkUi(subScreen.subtitleIndex === 5 &&
  subScreen.item.subtitleTracks.some(function (track) {
    return track.index === 5;
  }) &&
  refreshCaptures.toasts[1].indexOf("subtitle_refresh_found_one") === 0,
  "faixa atual some do servidor sem trocar a legenda em uso");
checkUi(source.indexOf("\"refresh-subtitles\"") >= 0 &&
  source.indexOf("t(\"subtitle_refresh_files\")") >= 0,
  "painel de legenda tem opcao de atualizar arquivos");

/* Atraso nao duplica ao religar a mesma faixa externa, e rotulo
   desempata faixas embutidas no mesmo idioma. */
subScreen = resetSubtitles(-1);
subScreen.subtitleDelayApplied = 0.5;
externalTt = fakeTextTrack("Portugues texto", "pt", "disabled");
externalEl = fakeTrackElement("http://servidor/3.vtt", externalTt);
currentVideo = fakeVideo([externalTt], [externalEl]);
subUi.attachExternalSubtitle(subScreen, currentVideo,
  "http://servidor/3.vtt", subScreen.item.subtitleTracks[0]);
checkUi(subScreen.subtitleDelayApplied === 0 &&
  currentVideo._els.length === 1 &&
  currentVideo._els[0] !== externalEl,
  "religar legenda externa recria track e zera o atraso aplicado");
subScreen = resetSubtitles(3);
var embeddedGeneric = fakeTextTrack("Portugues", "pt");
var embeddedExact = fakeTextTrack("Portugues PGSSUB", "pt");
currentVideo = fakeVideo([embeddedGeneric, embeddedExact], []);
subScreen.subtitleIndex = 5;
checkUi(subUi.selectEmbeddedSubtitle(subScreen, currentVideo) &&
  embeddedExact.mode === "showing" &&
  embeddedGeneric.mode === "disabled",
  "rotulo exato desempata legenda embutida no mesmo idioma");

/* Reinicio necessario mantem direct play Embed e a pausa, e legenda
   External interna usa a url sem virar queima. */
var startCaptures = {};
var apiResponse = null;
var startUi = loadUiFunctions([
  "startPlayback", "isImageSubtitle", "subtitleTrackByIndex",
  "streamSubtitleInfo", "subtitleDeliveryOf", "normalizeSubtitleLang",
  "externalTrackElement", "disableAllTextTracks",
  "embeddedSubtitleTrack", "selectEmbeddedSubtitle",
  "externalSubtitleReady", "attachExternalSubtitle",
  "seekBarFractions", "burnInReady", "isBurnInSelection",
  "isHlsUrl", "destroyHls", "attachHls",
  "bufferedAheadSeconds", "burnInAdvancedSeconds",
  "burnInAdvancing", "clearBurnInWait", "beginBurnInWait",
  "finishBurnInWait", "pollBurnInReady"
], {
  toast: function () { },
  trackLabel: subStubs.trackLabel,
  api: function (method, path, body, cb) {
    startCaptures.body = body;
    cb(null, apiResponse);
  },
  detectCaps: function () { return {}; },
  currentScreen: function () { return currentPlayerScreen; },
  t: subStubs.t,
  rerenderKeepingFocus: function () { },
  playerVideo: function () { return currentVideo; },
  attachPlayerListeners: function () { startCaptures.listeners++; },
  applySelectedSubtitle: function () { },
  showOverlay: function (screen) { screen.overlayVisible = true; },
  scheduleOverlayHide: function () { },
  reportProgress: function () { },
  applySubtitleDelay: function () { },
  document: subStubs.document,
  setTimeout: fakeSetTimeout,
  clearTimeout: fakeClearTimeout,
  setInterval: fakeSetInterval,
  clearInterval: fakeClearInterval
});
subScreen = resetSubtitles(5);
currentPlayerScreen = subScreen;
startCaptures = { listeners: 0, body: null };
apiResponse = { play_session_id: "sessao1", media_sources: [{
  id: "src1", play_method: "Transcode", burn_in: true,
  stream_url: "http://servidor/transcode.m3u8",
  run_time_ticks: 6730 * 10000000,
  subtitles: subScreen.stream.subtitles
}] };
externalTt = fakeTextTrack("Portugues texto", "pt", "showing");
currentVideo = fakeVideo([externalTt],
  [fakeTrackElement("http://servidor/3.vtt", externalTt)]);
startUi.startPlayback(subScreen, 4462);
checkUi(currentVideo.src === "http://servidor/transcode.m3u8" &&
  currentVideo.playCount === 1 && !subScreen.paused &&
  subScreen.burnInLoading && currentVideo.loadCount === 1 &&
  subScreen.stream.positionOffsetSeconds === 0 &&
  subScreen.stream.seekInPlayer && subScreen.stream.isHls &&
  subScreen.seekTarget === 4462 &&
  subScreen.mediaSourceId === "src1" && !subScreen.stream.subtitleUrl &&
  subScreen.stream.subtitles[2].delivery_method === "Embed" &&
  currentVideo._els.length === 0 && startCaptures.listeners === 1 &&
  startCaptures.body.subtitle_index === 5 &&
  startCaptures.body.subtitle_codec === "pgssub" &&
  startCaptures.body.media_source_id === "src1",
  "imagem HLS timeline completa: offset zero, busca no player, queima com progresso");

subScreen = resetSubtitles(3);
subScreen.stream = null;
currentPlayerScreen = subScreen;
startCaptures = { listeners: 0, body: null };
apiResponse = { play_session_id: "sessao2", media_sources: [{
  id: "src1", play_method: "DirectPlay",
  stream_url: "http://servidor/filme.mkv",
  run_time_ticks: 6730 * 10000000,
  subtitles: [{ index: 3, delivery_method: "External",
    is_external: false, url: "http://servidor/3.vtt" }]
}] };
currentVideo = fakeVideo([], []);
startUi.startPlayback(subScreen, 0);
checkUi(currentVideo.playCount === 1 &&
  subScreen.stream.subtitleUrl === "http://servidor/3.vtt" &&
  currentVideo._els.length === 1 &&
  currentVideo._els[0].src === "http://servidor/3.vtt" &&
  currentVideo._els[0].track.mode === "showing",
  "External interna vira track e a primeira abertura toca");

/* Ouvintes do video uma vez so, mesmo reiniciando a reproducao. */
var listenerCaptures = { applied: 0, ended: 0 };
var listenerUi = loadUiFunctions(
  ["attachPlayerListeners", "clearBurnInWait"], {
  api: function () { },
  t: subStubs.t,
  applySelectedSubtitle: function () { listenerCaptures.applied++; },
  updateSeekUi: function () { },
  activeSegment: function () { return null; },
  rerenderKeepingFocus: function () { },
  scheduleOverlayHide: function () { },
  showOverlay: function () { },
  reportProgress: function () { },
  goBack: function () { listenerCaptures.ended++; },
  playNextEpisodeOrBack: function () { listenerCaptures.ended++; },
  finishBurnInWait: function () { },
  clearInterval: fakeClearInterval
});
subScreen = resetSubtitles(5);
subScreen.listenersAttached = false;
subScreen.seekTarget = 100;
subScreen.stream.seekInPlayer = true;
var listenerVideo = {
  duration: 7000, currentTime: 0, listeners: {},
  addEventListener: function (name, fn) {
    if (!this.listeners[name]) { this.listeners[name] = []; }
    this.listeners[name].push(fn);
  }
};
listenerUi.attachPlayerListeners(subScreen, listenerVideo);
listenerUi.attachPlayerListeners(subScreen, listenerVideo);
var listenerTotal = 0;
Object.keys(listenerVideo.listeners).forEach(function (name) {
  listenerTotal += listenerVideo.listeners[name].length;
});
checkUi(listenerTotal === 10,
  "ouvintes do video nao empilham no reinicio");
listenerVideo.listeners.loadedmetadata[0]();
checkUi(listenerVideo.currentTime === 100 &&
  subScreen.duration === 7000 && listenerCaptures.applied === 1,
  "loadedmetadata busca a posicao e reafirma a legenda");
subScreen.seekTarget = 3;
listenerVideo.currentTime = 0;
listenerVideo.listeners.loadedmetadata[0]();
checkUi(listenerVideo.currentTime === 3 && subScreen.seekTarget === 0,
  "loadedmetadata aplica alvo pequeno maior que zero e limpa");
listenerVideo.listeners.ended[0]();
checkUi(listenerCaptures.ended === 1,
  "fim do filme sai do player uma vez");

/* Geometria exata dos controles centrais e do anel de foco.
   Captura real mostrou o conjunto torto com inline-block e linha
   de base de fonte. As coordenadas absolutas abaixo prendem os
   tres centros no mesmo eixo e o play no centro da tela. */
var cssFile = path.join(path.dirname(file), "app.css");
var css = fs.readFileSync(cssFile, "utf8");
[
  ".player-center {\n  position: absolute; left: 0; right: 0; top: 444px; height: 192px;",
  "position: absolute; top: 40px; width: 112px; height: 112px;",
  ".player-round.back10 { left: calc(50% - 300px); }",
  ".player-round.fwd10 { left: calc(50% + 188px); }",
  "left: calc(50% - 96px); top: 0; width: 192px; height: 192px;",
  ".player-round.main .pause-bars { position: absolute; left: 55px; top: 48px; }",
  "position: absolute; left: 54px; top: 46px; width: 0; height: 0;",
  "content: \"\"; position: absolute; left: -10px; top: -10px;\n  right: -10px; bottom: -10px; border: 5px solid #d8b4fe;\n  border-radius: 50%;",
  ".seek-knob {\n  position: absolute; top: 6px; width: 32px; height: 32px; border-radius: 16px;",
  "display: block; margin: 0 168px 0 168px; height: 44px;"
].forEach(function (needle) {
  checkUi(css.indexOf(needle) >= 0,
    "geometria do player mudou sem conferir o eixo: " + needle);
});
checkUi(source.indexOf("player-round back10 focusable") >= 0 &&
  source.indexOf("player-round fwd10 focusable") >= 0,
  "botoes -10 e +10 precisam das classes de posicao exata");

/* Grafo de foco do player e passo acelerando, espelho do nucleo. */
var focusUi = loadUiFunctions(
  ["playerFocusTarget", "seekStepSeconds", "seekFractionFromPointer"], {
    PLAYER_CENTER: ["player-back10", "player-toggle", "player-fwd10"],
    PLAYER_ACTIONS: ["player-audio", "player-subtitles",
      "player-quality", "player-speed", "player-subtitle-style",
      "player-syncplay"]
  });
["player-back10", "player-toggle", "player-fwd10"].forEach(function (id) {
  checkUi(focusUi.playerFocusTarget(id, "down") === "player-seek",
    "centro desce para a barra: " + id);
});
checkUi(focusUi.playerFocusTarget("player-seek", "up") === "player-toggle" &&
  focusUi.playerFocusTarget("player-seek", "down") === "player-audio" &&
  focusUi.playerFocusTarget("player-subtitles", "up") === "player-seek" &&
  focusUi.playerFocusTarget("player-back10", "right") === "player-toggle" &&
  focusUi.playerFocusTarget("player-fwd10", "left") === "player-toggle",
  "grafo barra, acoes e centro sem salto espacial");
checkUi(focusUi.seekStepSeconds(600, 0) === 10 &&
  focusUi.seekStepSeconds(7200, 0) === 72 &&
  focusUi.seekStepSeconds(7200, 5) === 144 &&
  focusUi.seekStepSeconds(7200, 30) === 300,
  "passo de busca acelera com repeticao e tem teto");
checkUi(focusUi.seekFractionFromPointer(
    { getBoundingClientRect: function () {
      return { left: 100, width: 400 };
    } }, { clientX: 300 }) === 0.5,
  "ponteiro na barra calcula o ponto clicado");
checkUi(source.indexOf("Primeira seta acorda a interface e já move") >= 0 &&
  source.indexOf('state.focusId !== "player-seek"') >= 0,
  "primeira seta move e barra focada nao some");

var barFractions = subUi.seekBarFractions(8, 3064, 6128, 6128);
checkUi(Math.abs(barFractions.shown - 0.5) < 0.0001 &&
  barFractions.buffered < 0.52 &&
  subUi.seekBarFractions(8, null, 6128, 6128).shown < 0.01,
  "bolinha e preenchimento seguem a previa, buffer separado");
checkUi(!subUi.burnInReady(2, 30, 3600) &&
  !subUi.burnInReady(3, 1, 3600) &&
  subUi.burnInReady(3, 2, 3600) &&
  subUi.burnInReady(4, 5, 5),
  "queima so retoma com trecho codificado a frente");
checkUi(source.indexOf("burnin-close") >= 0 &&
  source.indexOf("Aviso de queima nunca prende") >= 0 &&
  source.indexOf('video.addEventListener("playing"') >= 0,
  "queima tem X, voltar sai na hora e play nao e pausado");
checkUi(source.indexOf(
    "attachHls(screen, video, data.url, data.startSeconds, doPlay)") >= 0 &&
  source.indexOf("destroyHls(screen)") >= 0 &&
  source.indexOf('".m3u8"') >= 0,
  "transcode HLS toca pelo hls.js embutido e destroi ao sair");
checkUi(source.indexOf("fractions.shown * 100") >= 0 &&
  source.indexOf("positionOffsetSeconds: fullTimeline ? 0") >= 0 &&
  source.indexOf("startPlayback(screen, screen.position);") >= 0 &&
  css.indexOf("rgba(216,180,254,0.22)") >= 0,
  "barra usa fracao da previa, offset do transcode e buffer discreto");

/* HLS e timeline completa: retomada em 21:09 com DVDSUB ja escolhido
   antes do play pede o segmento da retomada, nao o segmento 0.
   Hls falso captura config, handlers e instancia. */
var hlsInstances = [];
function FakeHls(config) {
  this.config = config;
  this.handlers = {};
  this.destroyed = false;
  this.loadedUrl = null;
  this.attachedVideo = null;
  hlsInstances.push(this);
}
FakeHls.isSupported = function () { return true; };
FakeHls.Events = { MANIFEST_PARSED: "manifest", ERROR: "error" };
FakeHls.ErrorTypes = { NETWORK_ERROR: "network", MEDIA_ERROR: "media" };
FakeHls.prototype.on = function (name, fn) { this.handlers[name] = fn; };
FakeHls.prototype.loadSource = function (url) { this.loadedUrl = url; };
FakeHls.prototype.attachMedia = function (video) {
  this.attachedVideo = video;
};
FakeHls.prototype.destroy = function () { this.destroyed = true; };
FakeHls.prototype.startLoad = function () { };
FakeHls.prototype.recoverMediaError = function () { };
var hlsWindow = { Hls: FakeHls };

var playCaptures = {};
var playUi = loadUiFunctions([
  "startPlayback", "playerSeek", "isImageSubtitle",
  "subtitleTrackByIndex", "streamSubtitleInfo", "subtitleDeliveryOf",
  "normalizeSubtitleLang", "externalTrackElement",
  "disableAllTextTracks", "embeddedSubtitleTrack",
  "selectEmbeddedSubtitle", "externalSubtitleReady",
  "attachExternalSubtitle", "seekBarFractions", "burnInReady",
  "isBurnInSelection", "isHlsUrl", "destroyHls", "attachHls",
  "bufferedAheadSeconds", "burnInAdvancedSeconds", "burnInAdvancing",
  "clearBurnInWait", "beginBurnInWait", "finishBurnInWait",
  "updateBurnInProgress", "pollBurnInReady"
], {
  toast: function () { },
  trackLabel: subStubs.trackLabel,
  api: function (method, path, body, cb) {
    playCaptures.calls.push({ method: method, path: path, body: body,
      cb: cb });
  },
  detectCaps: function () { return {}; },
  currentScreen: function () { return currentPlayerScreen; },
  t: subStubs.t,
  rerenderKeepingFocus: function () { playCaptures.renders++; },
  playerVideo: function () { return currentVideo; },
  attachPlayerListeners: function () { playCaptures.listeners++; },
  applySelectedSubtitle: function () { },
  showOverlay: function (screen) { screen.overlayVisible = true; },
  scheduleOverlayHide: function () { },
  reportProgress: function () { },
  applySubtitleDelay: function () { },
  updateSeekUi: function () { },
  syncNotify: function () { },
  document: { createElement: subStubs.document.createElement,
    getElementById: function () { return null; } },
  window: hlsWindow,
  setTimeout: fakeSetTimeout,
  clearTimeout: fakeClearTimeout,
  setInterval: fakeSetInterval,
  clearInterval: fakeClearInterval
});
function resetPlay(subtitleIndex) {
  playCaptures = { calls: [], renders: 0, listeners: 0 };
  hlsInstances = [];
  var screen = {
    name: "player",
    item: { id: "filme1", type: "Movie", mediaSourceId: "src-item",
      subtitleTracks: [
        { index: 3, label: "Portugues texto", language: "por",
          codec: "srt" },
        { index: 5, label: "Portugues DVDSUB", language: "por",
          codec: "dvdsub" }
      ] },
    subtitleIndex: subtitleIndex, audioIndex: 1, quality: 0,
    stream: null, mediaSourceId: "src-item", error: null,
    paused: true, position: 1269, duration: 6730,
    overlayVisible: true, seekTarget: 0, bufferedEnd: 0,
    burnInLoading: false, burnInWasPlaying: false, burnInTimer: null,
    burnInStartedAt: 0, burnInBasePosition: null,
    burnInLastPosition: null, burnInAdvanced: 0,
    hls: null, hlsRecoveries: 0, playbackSeq: 0,
    playbackLoading: false, reportTimer: null, speed: 1
  };
  currentPlayerScreen = screen;
  currentVideo = fakeVideo([], []);
  currentVideo.readyState = 4;
  return screen;
}
function hlsResponse(url) {
  return { play_session_id: "sessao-hls", media_sources: [{
    id: "src1", play_method: "Transcode", burn_in: true,
    stream_url: url || "http://servidor/master.m3u8",
    run_time_ticks: 6730 * 10000000,
    subtitles: [{ index: 5, delivery_method: "Encode",
      is_external: false, url: "" }]
  }] };
}

/* DVDSUB antes do play, retomada 1269: mesmo caminho da troca
   durante, startPosition da retomada, offset zero. */
var playScreen = resetPlay(5);
playUi.startPlayback(playScreen, 1269);
checkUi(playCaptures.calls.length === 1 &&
  playCaptures.calls[0].body.media_source_id === "src-item" &&
  playCaptures.calls[0].body.subtitle_index === 5 &&
  playCaptures.calls[0].body.subtitle_codec === "dvdsub" &&
  playCaptures.calls[0].body.start_ticks === 1269 * 10000000,
  "primeira reproducao manda media_source_id do item e DVDSUB");
playCaptures.calls[0].cb(null, hlsResponse());
checkUi(hlsInstances.length === 1 &&
  hlsInstances[0].config.startPosition === 1269 &&
  playScreen.stream.positionOffsetSeconds === 0 &&
  playScreen.stream.seekInPlayer && playScreen.stream.isHls &&
  playScreen.mediaSourceId === "src1" &&
  playScreen.seekTarget === 1269 && playScreen.position === 1269 &&
  playScreen.burnInLoading,
  "HLS retomada: startPosition 1269, offset zero, busca no player");
hlsInstances[0].handlers.manifest();
checkUi(currentVideo.playCount === 1 && !playScreen.paused,
  "manifest da instancia atual toca");

/* Seek em HLS muda currentTime direto, sem novo playback-info. */
currentVideo.currentTime = 1269;
playUi.playerSeek(playScreen, 600);
checkUi(currentVideo.currentTime === 1869 &&
  playScreen.position === 1869 && playCaptures.calls.length === 1,
  "seek HLS direto no currentTime, sem renegociar playback-info");
playUi.playerSeek(playScreen, -1869);
checkUi(currentVideo.currentTime === 0 && playScreen.position === 0 &&
  playCaptures.calls.length === 1,
  "seek HLS para o comeco tambem nao renegocia");

/* Callback antigo ignorado: renegociacao nova vence, manifest e
   erro da instancia velha nao tocam nem declaram erro. */
playScreen = resetPlay(5);
playUi.startPlayback(playScreen, 1269);
playUi.startPlayback(playScreen, 1269);
checkUi(playCaptures.calls.length === 2, "duas renegociacoes em voo");
playCaptures.calls[1].cb(null, hlsResponse("http://servidor/novo.m3u8"));
checkUi(hlsInstances.length === 1 &&
  hlsInstances[0].loadedUrl === "http://servidor/novo.m3u8",
  "resposta nova monta o stream novo");
playCaptures.calls[0].cb(null, hlsResponse("http://servidor/velho.m3u8"));
checkUi(hlsInstances.length === 1 &&
  playScreen.stream.url === "http://servidor/novo.m3u8" &&
  !playScreen.error,
  "resposta antiga ignorada, nao sobrescreve a nova");
var oldHls = hlsInstances[0];
playUi.attachHls(playScreen, currentVideo,
  "http://servidor/outro.m3u8", 300, function () {
    playCaptures.renders += 100;
  });
checkUi(oldHls.destroyed && hlsInstances.length === 2 &&
  hlsInstances[1].config.startPosition === 300,
  "attachHls novo destroi o velho e usa o startSeconds dado");
var rendersBefore = playCaptures.renders;
oldHls.handlers.manifest();
oldHls.handlers.error(null, { fatal: true, type: "network",
  details: "fragLoadError" });
checkUi(playCaptures.renders === rendersBefore && !playScreen.error,
  "callback de hls antigo ignorado por instancia");
hlsInstances[1].handlers.manifest();
checkUi(playCaptures.renders === rendersBefore + 100,
  "callback da instancia atual vale");

/* Inicio em zero: startPosition seguro, sem pedir segmento errado. */
playScreen = resetPlay(3);
playUi.attachHls(playScreen, currentVideo, "http://servidor/m.m3u8", 0,
  function () { });
checkUi(hlsInstances[0].config.startPosition === -1,
  "startSeconds zero vira startPosition seguro");

/* URL nula e falha de renegociacao: pausa, destroi stream antigo,
   erro declarado. */
playScreen = resetPlay(5);
playUi.startPlayback(playScreen, 1269);
playCaptures.calls[0].cb(null, hlsResponse());
hlsInstances[0].handlers.manifest();
var liveHls = hlsInstances[0];
playUi.startPlayback(playScreen, 1269);
playCaptures.calls[1].cb(null, { play_session_id: "x",
  media_sources: [{ id: "src1", play_method: "Transcode",
    stream_url: null, subtitles: [] }] });
checkUi(playScreen.stream === null && playScreen.paused &&
  !!playScreen.error && liveHls.destroyed &&
  currentVideo.pauseCount >= 1 && !playScreen.playbackLoading,
  "URL nula declara erro, pausa e destroi stream antigo");
playUi.startPlayback(playScreen, 1269);
checkUi(playCaptures.calls.length === 3 &&
  playCaptures.calls[2].body.media_source_id === "src1",
  "play sem stream tenta de novo com o id guardado");
playCaptures.calls[2].cb({ status: 502 }, null);
checkUi(playScreen.stream === null && !!playScreen.error &&
  playScreen.paused,
  "falha de renegociacao mantem erro e estado coerente");

/* Buffer continuo: intervalo descontiguo nao conta. */
var bufferedVideo = { currentTime: 1269, buffered: {
  length: 2,
  start: function (i) { return i === 0 ? 1260 : 3000; },
  end: function (i) { return i === 0 ? 1275 : 4000; }
} };
checkUi(playUi.bufferedAheadSeconds(bufferedVideo) === 6,
  "bufferedAhead so o intervalo continuo do currentTime");
bufferedVideo.currentTime = 2000;
checkUi(playUi.bufferedAheadSeconds(bufferedVideo) === 0,
  "sem intervalo contendo o ponto, buffer a frente e zero");

/* Queima na retomada: currentTime alto parado nao prova avanco,
   avanco real pequeno prova, erro de 45s so sem avanco e sem
   buffer continuo. */
playScreen = resetPlay(5);
playScreen.burnInLoading = true;
playScreen.burnInStartedAt = Date.now() - 60000;
currentVideo.currentTime = 1269;
currentVideo.paused = false;
currentVideo.readyState = 4;
currentVideo.buffered = { length: 0,
  start: function () { return 0; }, end: function () { return 0; } };
playUi.updateBurnInProgress(playScreen, currentVideo);
checkUi(!playScreen.burnInLoading && !!playScreen.error &&
  playScreen.paused,
  "retomada parada sem buffer: 45s declara falha, nao avanco falso");
playScreen = resetPlay(5);
playScreen.burnInLoading = true;
playScreen.burnInStartedAt = Date.now() - 60000;
currentVideo.currentTime = 1269;
currentVideo.paused = false;
currentVideo.readyState = 4;
currentVideo.buffered = { length: 1,
  start: function () { return 1260; },
  end: function () { return 1280; } };
playUi.updateBurnInProgress(playScreen, currentVideo);
checkUi(!playScreen.error,
  "buffer continuo a frente segura o erro de 45s");
playScreen = resetPlay(5);
playScreen.burnInLoading = true;
playScreen.burnInStartedAt = Date.now();
currentVideo.currentTime = 1269;
currentVideo.paused = false;
currentVideo.readyState = 4;
currentVideo.buffered = { length: 0,
  start: function () { return 0; }, end: function () { return 0; } };
playUi.finishBurnInWait(playScreen, currentVideo);
checkUi(playScreen.burnInLoading,
  "currentTime de retomada sozinho nao encerra a espera");
currentVideo.currentTime = 1269.4;
playUi.finishBurnInWait(playScreen, currentVideo);
checkUi(!playScreen.burnInLoading && !playScreen.error,
  "avanco real a partir do ponto inicial encerra a espera");


/* Biblioteca ordenar e filtrar e proximo episodio: espelho das
   regras do nucleo, funcoes puras extraidas do app.js. */
var libraryUi = loadUiFunctions(
  ["libraryViewItems", "nextEpisodeInList", "carryTrackIndex"], {});
var libraryItems = [
  { id: "a", title: "Beta", type: "Movie", year: 2020, rating: 7,
    dateCreated: "2026-01-01", durationSeconds: 3600,
    isWatched: false, isFavorite: false },
  { id: "b", title: "alfa", type: "Series", year: 2024, rating: 9,
    dateCreated: "2026-03-01", durationSeconds: 7200,
    isWatched: false, isFavorite: true },
  { id: "c", title: "Gama", type: "Movie", year: 2024, rating: 8,
    dateCreated: "2026-02-01", durationSeconds: 1800,
    isWatched: true, isFavorite: false }
];
function libraryIds(sort, filter) {
  return libraryUi.libraryViewItems(libraryItems, sort, filter)
    .map(function (item) { return item.id; }).join(",");
}
checkUi(libraryIds(0, 0) === "b,a,c", "biblioteca ordena por nome");
checkUi(libraryIds(1, 0) === "b,c,a", "biblioteca ordena por ano");
checkUi(libraryIds(2, 1) === "c,a", "biblioteca nota e filtro filmes");
checkUi(libraryIds(3, 0) === "b,c,a", "biblioteca ordena por adicionados");
checkUi(libraryIds(4, 0) === "b,a,c", "biblioteca ordena por duracao");
checkUi(libraryIds(0, 2) === "b", "biblioteca filtro series");
checkUi(libraryIds(0, 3) === "b,a", "biblioteca filtro nao assistidos");
checkUi(libraryIds(0, 4) === "b", "biblioteca filtro favoritos");
var episodeList = [
  { id: "s2e1", type: "Episode", seasonNumber: 2, episodeNumber: 1 },
  { id: "s1e2", type: "Episode", seasonNumber: 1, episodeNumber: 2 },
  { id: "s1e1", type: "Episode", seasonNumber: 1, episodeNumber: 1 }
];
checkUi(libraryUi.nextEpisodeInList(episodeList[1], episodeList).id === "s2e1",
  "proximo episodio cruza a temporada");
checkUi(libraryUi.nextEpisodeInList(episodeList[0], episodeList) === null,
  "ultimo episodio nao volta ao primeiro");
checkUi(libraryUi.nextEpisodeInList(
    { id: "m", type: "Movie" }, episodeList) === null,
  "filme nao tem proximo episodio");
checkUi(libraryUi.carryTrackIndex(
    [{ index: 5, language: "por", codec: "dvdsub" }], 5,
    [{ index: 3, language: "por", codec: "srt" },
     { index: 6, language: "por", codec: "dvdsub" }], 3) === 6,
  "legenda seguinte mantem idioma e formato");
checkUi(libraryUi.carryTrackIndex([], -1, [], 3) === -1,
  "legenda desligada segue desligada no seguinte");
checkUi(source.indexOf("library-sort") >= 0 &&
  source.indexOf("library-filter") >= 0 &&
  source.indexOf("/similar") >= 0 &&
  source.indexOf("/api/prefs/export") >= 0 &&
  source.indexOf("player-diagnostic") >= 0 &&
  source.indexOf("autoplay-next") >= 0,
  "ordem, filtro, parecidos, exportar, diagnostico e autoplay na UI");

if (failures.length) {
  console.error("FALHOU (" + failures.length + "):");
  failures.forEach(function (f) { console.error(" - " + f); });
  process.exit(1);
}
console.log("OK: " + Object.keys(allKeys).length +
  " chaves em pt, en e es; " + Object.keys(used).length +
  " chaves usadas conferidas; ES5 conservador sem violacoes; " +
  "voltar e legenda do player conferidos.");
