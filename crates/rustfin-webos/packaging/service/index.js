/* Servico JS minimo do RustFin no webOS, padrao webosbrew.
   Unico trabalho: lancar e vigiar o binario Rust que mora ao lado
   deste arquivo no pacote. A logica toda fica no Rust.
   Metodos Luna: luna://app.rustfin.webos.service/start, /stop, /status. */
"use strict";

var Service = require("webos-service");
var childProcess = require("child_process");
var fs = require("fs");
var path = require("path");

var service = new Service("app.rustfin.webos.service");
var child = null;
var startedAt = null;
var lastExit = null;

function binaryCandidates() {
  return [
    path.join(__dirname, "rustfin-webos"),
    "/media/developer/apps/usr/palm/services/app.rustfin.webos.service/rustfin-webos",
    "/usr/palm/services/app.rustfin.webos.service/rustfin-webos"
  ];
}
function findBinary() {
  var candidates = binaryCandidates();
  var i;
  for (i = 0; i < candidates.length; i++) {
    try {
      if (fs.existsSync(candidates[i])) { return candidates[i]; }
    } catch (e) { }
  }
  return null;
}
function isRunning() {
  if (!(child && !child.killed && child.exitCode === null)) { return false; }
  /* Binario apagado por atualizacao: processo velho segurando a
     porta nao conta como rodando, mata para subir o novo. */
  try {
    var exe = fs.readlinkSync("/proc/" + child.pid + "/exe");
    if (exe.indexOf("(deleted)") >= 0) {
      try { child.kill("SIGTERM"); } catch (e) { }
      child = null;
      return false;
    }
  } catch (e) { }
  return true;
}
function killStaleBinaries() {
  var killed = [];
  var entries = [];
  try { entries = fs.readdirSync("/proc"); } catch (e) { return killed; }
  entries.forEach(function (entry) {
    if (!/^\d+$/.test(entry)) { return; }
    var pid = parseInt(entry, 10);
    if (child && pid === child.pid) { return; }
    var exe = "";
    try { exe = fs.readlinkSync("/proc/" + entry + "/exe"); } catch (e) { return; }
    if (exe.indexOf("rustfin-webos") < 0) { return; }
    /* Processo de pacote anterior, apagado ou nao, segurando a
       porta: o servico JS novo nao e pai dele e child e nulo.
       Sem matar pelo /proc, health segue na versao velha. */
    try { process.kill(pid, "SIGTERM"); killed.push(pid); } catch (e) { }
  });
  return killed;
}
function startBinary() {
  if (isRunning()) { return { ok: true, alreadyRunning: true, pid: child.pid }; }
  killStaleBinaries();
  var binary = findBinary();
  if (!binary) {
    return { ok: false, error: "binario rustfin-webos nao encontrado no pacote" };
  }
  try { fs.chmodSync(binary, 493); } catch (e) { }
  /* Diretorio de dados gravavel dentro da jaula do servico.
     /media/developer/temp nao e visivel na jaula e a pasta do
     servico e somente leitura para o usuario do servico, entao a
     sessao vivia so na memoria e sumia a cada atualizacao,
     provado na TV em 2026-12-24. Testa escrita de verdade em
     cada candidato, na ordem. */
  var candidates = [
    "/media/internal/rustfin-webos",
    "/media/developer/temp/rustfin-webos",
    path.dirname(binary)
  ];
  var dataDir = candidates[candidates.length - 1];
  var i;
  for (i = 0; i < candidates.length; i++) {
    try {
      if (!fs.existsSync(candidates[i])) { fs.mkdirSync(candidates[i]); }
      var probe = path.join(candidates[i], ".probe");
      fs.writeFileSync(probe, "ok");
      fs.unlinkSync(probe);
      dataDir = candidates[i];
      break;
    } catch (e) { }
  }
  var logFd = "ignore";
  try {
    logFd = fs.openSync(path.join(dataDir, "service.log"), "a");
  } catch (e) { }
  child = childProcess.spawn(binary, ["--data-dir", dataDir], {
    cwd: path.dirname(binary),
    env: process.env,
    stdio: ["ignore", logFd, logFd],
    detached: false
  });
  startedAt = Date.now();
  child.on("exit", function (code, signal) {
    lastExit = { code: code, signal: signal, at: Date.now() };
    child = null;
  });
  child.on("error", function (err) {
    lastExit = { code: null, signal: null, at: Date.now(), error: String(err) };
    child = null;
  });
  return { ok: true, alreadyRunning: false, pid: child.pid };
}
function stopBinary() {
  var wasRunning = isRunning();
  if (wasRunning) {
    try { child.kill("SIGTERM"); } catch (e) { }
    child = null;
  }
  var killed = killStaleBinaries();
  return { ok: true, alreadyStopped: !wasRunning && !killed.length };
}

service.register("start", function (message) {
  var result = startBinary();
  message.respond({
    returnValue: result.ok,
    alreadyRunning: !!result.alreadyRunning,
    pid: result.pid || null,
    errorText: result.error || undefined
  });
});
service.register("stop", function (message) {
  var result = stopBinary();
  message.respond({ returnValue: result.ok, alreadyStopped: !!result.alreadyStopped });
});
service.register("status", function (message) {
  message.respond({
    returnValue: true,
    running: isRunning(),
    pid: isRunning() ? child.pid : null,
    startedAt: startedAt,
    lastExit: lastExit,
    binary: findBinary()
  });
});

/* Sobe junto com o servico, para a interface responder rapido ao abrir. */
startBinary();
