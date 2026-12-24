#!/usr/bin/env node
/* Confere a UI webOS: chaves dos tres idiomas, chaves usadas no codigo
   e regras ES5 conservadoras (sem fetch, arrow, template literal, let, const).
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
var dynamicPrefixes = ["language_", "theme_"];
Object.keys(used).forEach(function (key) {
  var dynamic = dynamicPrefixes.some(function (p) { return key.indexOf(p) === 0; });
  if (!dynamic && !(key in allKeys)) {
    failures.push("chave usada e nao definida: " + key);
  }
});
["language_pt", "language_en", "language_es",
 "theme_dark", "theme_light", "theme_oled"].forEach(function (key) {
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

if (failures.length) {
  console.error("FALHOU (" + failures.length + "):");
  failures.forEach(function (f) { console.error(" - " + f); });
  process.exit(1);
}
console.log("OK: " + Object.keys(allKeys).length +
  " chaves em pt, en e es; " + Object.keys(used).length +
  " chaves usadas conferidas; ES5 conservador sem violacoes.");
